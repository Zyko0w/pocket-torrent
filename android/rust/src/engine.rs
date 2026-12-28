//! Moteur de téléchargement : librqbit réglé pour un téléphone (peu de connexions, aucun échange
//! quand le réseau voulu manque), avec des vues simples pour l'interface.

use std::{
    collections::{HashMap, HashSet},
    net::{Ipv6Addr, SocketAddr},
    num::NonZeroU32,
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail};
use bytes::Bytes;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ConnectionOptions, DhtSessionConfig, ListenerMode,
    ListenerOptions, Magnet, ManagedTorrent, Session, SessionOptions, SessionPersistenceConfig, TorrentStatsState,
    api::TorrentIdOrHash, dht::DhtPersistenceConfig, limits::LimitsConfig, mse::EncryptionMode,
};
use parking_lot::{Mutex, RwLock};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex as AsyncMutex;

use crate::{danger, dns};

/// Trackers publics ajoutés aux torrents non privés, comme sous Windows.
const EXTRA_TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.demonii.com:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
];
const MAGNET_SET: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');
/// Au-delà, sur un téléphone, les connexions coûtent plus de batterie qu'elles n'apportent de débit.
const PEERS: usize = 60;
const MAGNET_TIMEOUT: Duration = Duration::from_secs(180);
/// Fichiers qui s'exécutent, sur Android ou une fois copiés sur un PC.
const RUNNABLE: &[&str] = &[
    ".apk", ".apks", ".xapk", ".exe", ".scr", ".bat", ".cmd", ".com", ".msi", ".lnk", ".vbs", ".js", ".ps1", ".jar",
    ".hta", ".pif",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    /// Faux : aucune connexion (Wi-Fi ou VPN exigé, mais absent). Les torrents gardent leur état.
    pub online: bool,
    /// Refuse les pairs qui ne chiffrent pas.
    pub encrypted_only: bool,
    /// En Kio/s ; 0 : sans limite.
    pub down: u32,
    pub up: u32,
}

impl Options {
    /// Les vitesses se changent à chaud ; le reste demande un nouveau moteur.
    fn same_engine(self, other: Self) -> bool {
        self.online == other.online && self.encrypted_only == other.encrypted_only
    }

    fn limits(self) -> LimitsConfig {
        let bps = |k: u32| NonZeroU32::new(k.saturating_mul(1024));
        LimitsConfig { download_bps: bps(self.down), upload_bps: bps(self.up) }
    }
}

#[derive(Clone, Serialize)]
pub struct FileView {
    pub index: usize,
    pub path: String,
    pub size: u64,
    pub done: u64,
    pub wanted: bool,
    pub danger: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct Preview {
    pub hash: String,
    pub name: String,
    pub size: u64,
    pub files: Vec<FileView>,
}

#[derive(Serialize)]
pub struct TorrentView {
    pub hash: String,
    pub name: String,
    /// checking | live | paused | error
    pub state: &'static str,
    pub error: Option<String>,
    pub done: u64,
    pub size: u64,
    pub sent: u64,
    pub finished: bool,
    pub sequential: bool,
    pub down: u64,
    pub up: u64,
    pub peers: u32,
    pub files: usize,
}

#[derive(Serialize)]
pub struct Details {
    /// Chemin du fichier unique, ou du dossier du torrent.
    pub path: String,
    pub magnet: String,
    pub private: bool,
    pub files: Vec<FileView>,
    pub peers: Vec<PeerView>,
}

#[derive(Serialize)]
pub struct PeerView {
    pub address: String,
    pub client: Option<String>,
    pub received: u64,
}

#[derive(Clone)]
struct Resolved {
    preview: Preview,
    bytes: Bytes,
}

pub struct Engine {
    data: PathBuf,
    downloads: PathBuf,
    session: RwLock<Arc<Session>>,
    /// Pris pendant tout changement de moteur : deux moteurs ne tournent jamais ensemble.
    options: AsyncMutex<Options>,
    resolved: Mutex<HashMap<String, Resolved>>,
    /// Pairs trouvés pendant la recherche des informations d'un magnet.
    pub seen: Arc<AtomicUsize>,
}

impl Engine {
    pub async fn start(data: PathBuf, downloads: PathBuf, options: Options) -> Result<Self> {
        Ok(Self {
            session: RwLock::new(open(&data, &downloads, options).await?),
            data,
            downloads,
            options: AsyncMutex::new(options),
            resolved: Mutex::default(),
            seen: Arc::default(),
        })
    }

    fn session(&self) -> Arc<Session> {
        self.session.read().clone()
    }

    fn handle(&self, hash: &str) -> Result<Arc<ManagedTorrent>> {
        let id = TorrentIdOrHash::parse(hash).map_err(|_| anyhow!("Torrent inconnu."))?;
        self.session().get(id).ok_or_else(|| anyhow!("Ce torrent n'est plus dans la liste."))
    }

    /// `renew` : le réseau a changé, les connexions ouvertes sont à refaire.
    pub async fn configure(&self, options: Options, renew: bool) -> Result<()> {
        let mut current = self.options.lock().await;
        if !renew && current.same_engine(options) {
            let limits = options.limits();
            let session = self.session();
            session.ratelimits.set_download_bps(limits.download_bps);
            session.ratelimits.set_upload_bps(limits.upload_bps);
        } else {
            self.session().stop().await;
            let session = open(&self.data, &self.downloads, options).await?;
            *self.session.write() = session;
        }
        *current = options;
        Ok(())
    }

    /// Nom et fichiers, sans rien télécharger. `file` : contenu d'un .torrent, sinon `link`.
    pub async fn preview(&self, link: &str, file: Bytes) -> Result<Preview> {
        let link = link.trim();
        let source = if file.is_empty() { source_of(link)? } else { AddTorrent::from_bytes(file) };
        self.seen.store(0, Ordering::Relaxed);
        let session = self.session();
        let lookup = session.add_torrent(
            source,
            Some(AddTorrentOptions {
                list_only: true,
                initial_peers: magnet_peers(link),
                magnet_peers_seen: Some(self.seen.clone()),
                ..Default::default()
            }),
        );
        let answer = tokio::time::timeout(MAGNET_TIMEOUT, lookup)
            .await
            .map_err(|_| anyhow!("Aucune source n'a répondu. Ce torrent n'est peut-être plus partagé."))?;
        let list = match answer.map_err(explain)? {
            AddTorrentResponse::ListOnly(list) => list,
            AddTorrentResponse::AlreadyManaged(..) => bail!("Ce torrent est déjà dans la liste."),
            AddTorrentResponse::Added(..) => bail!("Réponse inattendue du moteur."),
        };
        let hash = list.info_hash.as_string();
        if self.handle(&hash).is_ok() {
            bail!("Ce torrent est déjà dans la liste.");
        }
        let files: Vec<FileView> = list
            .info
            .iter_file_details_ext()
            .enumerate()
            .filter(|(_, f)| !f.details.attrs().padding)
            .map(|(index, f)| {
                let path = slashes(&f.details.filename.to_pathbuf());
                FileView { index, danger: warn(&path), path, size: f.details.len, done: 0, wanted: true }
            })
            .collect();
        let preview = Preview {
            name: list.info.name().map_or_else(|| hash.clone(), |n| n.into_owned()),
            size: files.iter().map(|f| f.size).sum(),
            hash: hash.clone(),
            files,
        };
        let mut cache = self.resolved.lock();
        if cache.len() >= 8 {
            cache.clear();
        }
        cache.insert(hash, Resolved { preview: preview.clone(), bytes: list.torrent_bytes });
        Ok(preview)
    }

    /// Ajoute un torrent déjà lu par `preview`. Plusieurs fichiers : ils ont leur propre dossier.
    pub async fn add(&self, hash: &str, only: Option<Vec<usize>>, link: &str) -> Result<()> {
        if only.as_ref().is_some_and(Vec::is_empty) {
            bail!("Choisissez au moins un fichier.");
        }
        let resolved = self.resolved.lock().get(hash).cloned();
        let r = resolved.ok_or_else(|| anyhow!("Rouvrez ce torrent pour l'ajouter."))?;
        let folder = if r.preview.files.len() > 1 {
            self.downloads.join(folder_name(&r.preview.name))
        } else {
            self.downloads.clone()
        };
        let options = AddTorrentOptions {
            only_files: only,
            output_folder: Some(folder.to_string_lossy().into_owned()),
            initial_peers: magnet_peers(link.trim()),
            // reprend des fichiers déjà en partie sur le téléphone
            overwrite: true,
            ..Default::default()
        };
        let answer = self.session().add_torrent(AddTorrent::from_bytes(r.bytes), Some(options)).await;
        if !matches!(answer.map_err(explain)?, AddTorrentResponse::Added(..)) {
            bail!("Ce torrent est déjà dans la liste.");
        }
        self.resolved.lock().remove(hash);
        Ok(())
    }

    pub async fn pause(&self, hash: &str, on: bool) -> Result<()> {
        let torrent = self.handle(hash)?;
        match (on, torrent.is_paused()) {
            (true, false) => self.session().pause(&torrent).await,
            (false, true) => self.session().unpause(&torrent).await,
            _ => Ok(()),
        }
    }

    pub async fn remove(&self, hash: &str, files: bool) -> Result<()> {
        let id = TorrentIdOrHash::parse(hash).map_err(|_| anyhow!("Torrent inconnu."))?;
        self.session().delete(id, files).await
    }

    pub async fn choose(&self, hash: &str, files: Vec<usize>) -> Result<()> {
        if files.is_empty() {
            bail!("Choisissez au moins un fichier.");
        }
        let files: HashSet<usize> = files.into_iter().collect();
        self.session().update_only_files(&self.handle(hash)?, &files).await
    }

    /// Dans l'ordre : pour regarder ou écouter avant la fin.
    pub fn sequential(&self, hash: &str, on: bool) -> Result<()> {
        self.session().set_sequential(&self.handle(hash)?, on);
        Ok(())
    }

    /// Relit les fichiers du téléphone et retélécharge ce qui manque.
    pub async fn recheck(&self, hash: &str) -> Result<()> {
        let torrent = self.handle(hash)?;
        if matches!(torrent.stats().state, TorrentStatsState::Initializing { .. }) {
            bail!("La vérification est déjà en cours.");
        }
        let options = AddTorrentOptions {
            paused: torrent.is_paused(),
            only_files: torrent.only_files(),
            output_folder: Some(torrent.output_folder().to_string_lossy().into_owned()),
            overwrite: true,
            trackers: Some(torrent.shared().trackers().iter().map(|t| t.to_string()).collect()),
            ..Default::default()
        };
        let bytes = torrent.with_metadata(|m| m.torrent_bytes.clone())?;
        drop(torrent);
        self.remove(hash, false).await?;
        self.session().add_torrent(AddTorrent::from_bytes(bytes), Some(options)).await.map_err(explain)?;
        Ok(())
    }

    pub fn list(&self) -> Vec<TorrentView> {
        self.session().with_torrents(|all| all.map(|(_, t)| view(t)).collect())
    }

    pub fn details(&self, hash: &str) -> Result<Details> {
        let torrent = self.handle(hash)?;
        let base = torrent.output_folder().to_path_buf();
        let progress = torrent.stats().file_progress;
        let only = chosen(&torrent);
        let (files, private) = torrent.with_metadata(|m| {
            let real = m.file_infos.iter().enumerate().filter(|(_, f)| !f.attrs.padding);
            let files: Vec<FileView> = real
                .map(|(index, f)| {
                    let path = slashes(&f.relative_filename);
                    let done = progress.get(index).copied().unwrap_or(0);
                    let wanted = only.as_ref().is_none_or(|o| o.contains(&index));
                    FileView { index, danger: warn(&path), path, size: f.len, done, wanted }
                })
                .collect();
            (files, m.info.info().private)
        })?;
        let mut peers: Vec<PeerView> = torrent.live().map_or_else(Vec::new, |live| {
            let all = live.per_peer_stats_snapshot(Default::default()).peers.into_iter();
            all.map(|(address, s)| PeerView { address, client: s.client_name, received: s.counters.fetched_bytes })
                .collect()
        });
        peers.sort_by_key(|p| std::cmp::Reverse(p.received));
        peers.truncate(50);
        let path = match files.as_slice() {
            [one] if inside(Path::new(&one.path)) => base.join(&one.path),
            _ => base,
        };
        let path = path.to_string_lossy().into_owned();
        Ok(Details { path, magnet: magnet_of(&torrent, private), private, files, peers })
    }

    /// Chemin d'un fichier fini, pour l'ouvrir. Jamais hors du dossier du torrent.
    pub fn file(&self, hash: &str, index: usize) -> Result<String> {
        let torrent = self.handle(hash)?;
        let done = torrent.stats().file_progress.get(index).copied().unwrap_or(0);
        let found = torrent.with_metadata(|m| m.file_infos.get(index).map(|f| (f.relative_filename.clone(), f.len)))?;
        let (relative, size) = found.filter(|(p, _)| inside(p)).ok_or_else(|| anyhow!("Fichier inconnu."))?;
        if done < size {
            bail!("Ce fichier n'est pas encore complet.");
        }
        let path = torrent.output_folder().join(relative);
        if !path.is_file() {
            bail!("Ce fichier n'est plus sur le téléphone.");
        }
        Ok(path.to_string_lossy().into_owned())
    }

    pub async fn stop(&self) {
        self.session().stop().await;
    }
}

async fn open(data: &Path, downloads: &Path, o: Options) -> Result<Arc<Session>> {
    let resolver = dns::Resolver::new(if o.online { dns::Mode::Free } else { dns::Mode::Blocked });
    dns::install_global(resolver.clone());
    let client = || {
        let b = reqwest::Client::builder()
            .user_agent("PocketTorrent")
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60))
            .tls_certs_only(dns::root_certificates().iter().cloned())
            .dns_resolver(Arc::new(dns::ReqwestResolver(resolver.clone())));
        // Hors ligne : proxy injoignable, rien ne sort même par une adresse IP.
        if o.online { Ok(b) } else { reqwest::Proxy::all("socks5://127.0.0.1:9").map(|p| b.proxy(p)) }
    };
    let webseeds =
        librqbit::protect_webseed_client(client()?, Arc::new(dns::ReqwestResolver(resolver.clone())), false).build()?;
    let encryption = if o.encrypted_only || !o.online { EncryptionMode::Require } else { EncryptionMode::Prefer };
    let options = SessionOptions {
        persistence: Some(SessionPersistenceConfig::Json { folder: Some(data.join("session")) }),
        fastresume: true,
        dht: o.online.then(|| DhtSessionConfig {
            persistence: Some(DhtPersistenceConfig {
                config_filename: Some(data.join("dht.json")),
                dump_interval: None,
            }),
            ..Default::default()
        }),
        listen: o.online.then(|| ListenerOptions {
            mode: ListenerMode::TcpOnly,
            listen_addr: SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0)),
            // Le téléphone change de réseau : il ne demande pas à la box d'ouvrir un port.
            enable_upnp_port_forwarding: false,
            ..Default::default()
        }),
        connect: Some(ConnectionOptions {
            proxy_url: (!o.online).then(|| "socks5://127.0.0.1:9".into()),
            enable_tcp: o.online,
            peer_opts: None,
            encryption,
        }),
        disable_trackers: !o.online,
        disable_local_service_discovery: true,
        trackers: EXTRA_TRACKERS.iter().filter_map(|t| t.parse().ok()).collect(),
        peer_limit: Some(PEERS),
        upload_slots: Some(4),
        // Une vérification à la fois : lire deux gros fichiers ensemble est plus lent et chauffe.
        concurrent_init_limit: Some(1),
        ratelimits: o.limits(),
        client_name_and_version: Some("Pocket Torrent".into()),
        reqwest_client: Some(client()?.build()?),
        local_tracker_reqwest_client: Some(client()?.redirect(reqwest::redirect::Policy::none()).build()?),
        webseed_reqwest_client: Some(webseeds),
        ..Default::default()
    };
    std::fs::create_dir_all(data).context("dossier de l'application inaccessible")?;
    Session::new_with_opts(downloads.to_path_buf(), options).await.context("Le moteur n'a pas démarré")
}

fn source_of(link: &str) -> Result<AddTorrent<'static>> {
    if link.len() > 64 << 10 {
        bail!("Lien trop long.");
    }
    // Empreinte seule : 40 caractères hexadécimaux, ou 32 en base 32.
    let bare = (link.len() == 40 && link.bytes().all(|b| b.is_ascii_hexdigit()))
        || (link.len() == 32 && link.bytes().all(|b| b.is_ascii_alphanumeric()));
    let link = if bare { format!("magnet:?xt=urn:btih:{link}") } else { link.to_owned() };
    match url::Url::parse(&link) {
        Ok(u) if u.scheme() == "magnet" => {
            let magnet = Magnet::parse(&link).map_err(|_| anyhow!("Ce lien magnet est incomplet."))?;
            if magnet.as_id20().is_none() {
                bail!(
                    "Ce magnet est au format BitTorrent v2 seul, pas encore pris en charge. Cherchez sa version hybride ou le fichier .torrent."
                );
            }
            Ok(AddTorrent::from_url(link))
        }
        Ok(u) if u.scheme() == "https" => Ok(AddTorrent::from_url(link)),
        Ok(u) if u.scheme() == "http" => {
            bail!("Ce lien n'est pas sécurisé (http). Utilisez un lien https, un magnet ou un fichier .torrent.")
        }
        _ => bail!("Lien non reconnu. Collez un magnet, un lien https vers un .torrent, ou ouvrez un fichier."),
    }
}

/// Pairs écrits dans le magnet (`x.pe=ip:port`).
fn magnet_peers(link: &str) -> Option<Vec<SocketAddr>> {
    let url = url::Url::parse(link).ok().filter(|u| u.scheme() == "magnet")?;
    let peers = url.query_pairs().filter(|(k, _)| k == "x.pe").filter_map(|(_, v)| v.parse().ok());
    let peers: Vec<SocketAddr> = peers.take(50).collect();
    (!peers.is_empty()).then_some(peers)
}

fn magnet_of(torrent: &ManagedTorrent, private: bool) -> String {
    let mut link = format!("magnet:?xt=urn:btih:{}", torrent.info_hash().as_string());
    if let Some(name) = torrent.name() {
        link.push_str(&format!("&dn={}", utf8_percent_encode(&name, MAGNET_SET)));
    }
    // L'adresse du tracker d'un torrent privé contient souvent la clé personnelle du compte.
    if !private {
        let mut trackers: Vec<String> = torrent.shared().trackers().iter().map(|t| t.to_string()).collect();
        trackers.sort();
        for t in trackers.iter().take(8) {
            link.push_str(&format!("&tr={}", utf8_percent_encode(t, MAGNET_SET)));
        }
    }
    link
}

/// Fichiers choisis ; `None` : tous.
fn chosen(torrent: &ManagedTorrent) -> Option<HashSet<usize>> {
    torrent.only_files().map(|f| f.into_iter().collect())
}

fn view(torrent: &Arc<ManagedTorrent>) -> TorrentView {
    let stats = torrent.stats();
    let only = chosen(torrent);
    let (files, size) = torrent
        .with_metadata(|m| {
            let real = m.file_infos.iter().enumerate().filter(|(_, f)| !f.attrs.padding);
            real.fold((0, 0), |(n, size), (i, f)| {
                let wanted = only.as_ref().is_none_or(|o| o.contains(&i));
                (n + 1, if wanted { size + f.len } else { size })
            })
        })
        .unwrap_or((0, stats.total_bytes));
    let (down, up, peers) = stats
        .live
        .as_ref()
        .map_or((0, 0, 0), |l| (l.download_speed.as_bytes(), l.upload_speed.as_bytes(), l.snapshot.peer_stats.live));
    let hash = torrent.info_hash().as_string();
    TorrentView {
        name: torrent.name().unwrap_or_else(|| hash.clone()),
        hash,
        state: match stats.state {
            TorrentStatsState::Initializing { .. } => "checking",
            TorrentStatsState::Live => "live",
            TorrentStatsState::Paused => "paused",
            TorrentStatsState::Error => "error",
        },
        error: stats.error.as_deref().map(|e| explain(anyhow!("{e}")).to_string()),
        // Un morceau à cheval sur un fichier non choisi peut dépasser la taille voulue.
        done: stats.progress_bytes.min(size),
        size,
        sent: stats.uploaded_bytes,
        finished: stats.finished,
        sequential: torrent.shared().is_sequential(),
        down,
        up,
        peers,
        files,
    }
}

/// Traduit les erreurs que l'utilisateur peut corriger lui-même.
fn explain(e: anyhow::Error) -> anyhow::Error {
    let text = format!("{e:#}");
    let has = |s: &str| text.contains(s);
    if has("no known way to resolve peers") {
        anyhow!("Pas de connexion autorisée pour chercher ce torrent. Vérifiez le Wi-Fi ou le VPN.")
    } else if has("input address stream exhausted") {
        anyhow!("Aucune source n'a répondu. Réessayez plus tard.")
    } else if has("No space left") || has("os error 28") {
        anyhow!("Il n'y a plus de place sur le téléphone.")
    } else if has("Permission denied") || has("os error 13") || has("(os error 1)") {
        anyhow!(
            "Android refuse l'accès à ces fichiers. S'ils viennent d'une ancienne installation, supprimez-les puis réessayez."
        )
    } else if has("path traversal") || has("suspicious") {
        anyhow!("Torrent refusé : il essaie d'écrire hors de son dossier.")
    } else if has("bencode") || has("deserializ") || has("invalid torrent") {
        anyhow!("Ce fichier n'est pas un torrent lisible.")
    } else {
        e
    }
}

fn warn(path: &str) -> Option<String> {
    let list: Vec<String> = RUNNABLE.iter().map(|e| (*e).to_owned()).collect();
    danger::warn_reason(path, &list)
}

/// Dossier d'un torrent : un seul nom, sans caractère refusé par le stockage partagé d'Android.
fn folder_name(name: &str) -> String {
    let short: String = name.trim().chars().take(60).collect();
    let clean = librqbit_core::torrent_metainfo::safe_component(&short);
    let clean = clean.trim_start_matches('.');
    if clean.trim_matches(['_', ' ', '.']).is_empty() { "torrent".into() } else { clean.to_owned() }
}

fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn inside(path: &Path) -> bool {
    path.components().all(|c| matches!(c, Component::Normal(_)))
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
