use std::collections::HashSet;
use std::net::SocketAddr;
use std::net::SocketAddrV4;
use std::net::SocketAddrV6;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use anyhow::bail;
use backon::ExponentialBuilder;
use backon::Retryable;
use futures::FutureExt;
use futures::StreamExt;
use futures::future::Either;
use futures::stream::BoxStream;
use futures::stream::FuturesUnordered;
use tracing::Instrument;
use tracing::debug;
use tracing::debug_span;
use tracing::trace;
use tracing::trace_span;
use url::Url;

use crate::tracker_comms_http;
use crate::tracker_comms_udp;
use crate::tracker_comms_udp::UdpTrackerClient;
use librqbit_core::hash_id::Id20;

/// Pocket Torrent : n'utiliser que les trackers HTTPS (les annonces HTTP et UDP circulent en clair
/// et révèlent au fournisseur d'accès qu'il s'agit de BitTorrent).
static HTTPS_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_https_trackers_only(enabled: bool) {
    HTTPS_ONLY.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

/// Pocket Torrent : clients HTTP des annonces. Les trackers viennent du .torrent ou du magnet, donc
/// d'un inconnu : sans précaution, l'un d'eux ferait appeler n'importe quelle page de la box ou d'un
/// appareil du réseau local (« /reboot.cgi »), directement ou par redirection. Même protection que
/// libtorrent (`ssrf_mitigation`).
#[derive(Clone)]
pub struct TrackerClients {
    /// N'atteint qu'Internet : adresses locales retirées après résolution, redirections contrôlées.
    pub public: reqwest::Client,
    /// Pour un tracker du réseau local, sur « /announce » seulement. Ne suit aucune redirection.
    pub local: reqwest::Client,
}

/// Adresse écrite de ce PC ou du réseau local. Un nom public qui y mène est arrêté par
/// `TrackerClients::public`.
fn is_local(url: &Url) -> bool {
    let v4 = |ip: std::net::Ipv4Addr| {
        ip.is_loopback()
            || ip.is_private()
            || ip.is_link_local()
            || ip.is_unspecified()
            || ip.is_broadcast()
            || (ip.octets()[0] == 100 && (ip.octets()[1] & 0xC0) == 64)
    };
    match url.host() {
        Some(url::Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            // un nom sans point ne se résout que sur le réseau local
            !name.contains('.')
                || [".localhost", ".local", ".lan", ".home.arpa"]
                    .iter()
                    .any(|end| name.ends_with(end))
        }
        Some(url::Host::Ipv4(ip)) => v4(ip),
        Some(url::Host::Ipv6(ip)) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || (ip.segments()[0] & 0xFE00) == 0xFC00
                || (ip.segments()[0] & 0xFFC0) == 0xFE80
                || ip.to_ipv4_mapped().is_some_and(v4)
        }
        None => true,
    }
}

pub struct TrackerComms {
    info_hash: Id20,
    peer_id: Id20,
    stats: Box<dyn TorrentStatsProvider>,
    force_tracker_interval: Option<Duration>,
    tx: Sender,
    // This MUST be set as trackers don't work with 0 port.
    /// Relu à chaque annonce : le port externe UPnP peut arriver après le démarrage.
    announce_port: std::sync::Arc<std::sync::atomic::AtomicU16>,
    clients: TrackerClients,
    key: u32,
    /// Pocket Torrent : état de chaque tracker, retiré du registre quand ce flux s'arrête.
    status: crate::status::StatusOwner,
}

#[derive(Default)]
pub enum TrackerCommsStatsState {
    #[default]
    None,
    Initializing,
    Paused,
    Live,
}

#[derive(Default)]
pub struct TrackerCommsStats {
    pub uploaded_bytes: u64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub torrent_state: TrackerCommsStatsState,
}

impl TrackerCommsStats {
    pub fn get_left_to_download_bytes(&self) -> u64 {
        let total = self.total_bytes;
        let down = self.downloaded_bytes;
        if total >= down {
            return total - down;
        }
        0
    }

    pub fn is_completed(&self) -> bool {
        self.downloaded_bytes >= self.total_bytes
    }
}

pub trait TorrentStatsProvider: Send + Sync {
    fn get(&self) -> TrackerCommsStats;
}

impl TorrentStatsProvider for () {
    fn get(&self) -> TrackerCommsStats {
        Default::default()
    }
}

type Sender = tokio::sync::mpsc::Sender<SocketAddr>;

/// Pocket Torrent : trackers contactés au plus par torrent (les vrais torrents en ont quelques
/// dizaines). Un .torrent piégé en listant des dizaines de milliers faisait lancer autant
/// d'annonces et de résolutions DNS.
pub const MAX_TRACKERS_PER_TORRENT: usize = 100;

/// Taille maximale d'une réponse de tracker HTTP (quelques Kio en pratique, même avec des
/// centaines de pairs).
const MAX_HTTP_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

enum SupportedTracker {
    Udp(Url),
    Http(Url),
}

impl SupportedTracker {
    fn url(&self) -> &Url {
        match self {
            SupportedTracker::Udp(u) | SupportedTracker::Http(u) => u,
        }
    }
}

impl std::fmt::Debug for SupportedTracker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SupportedTracker::Udp(u) => std::fmt::Display::fmt(u, f),
            SupportedTracker::Http(u) => std::fmt::Display::fmt(u, f),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum UdpTrackerResolveResult {
    One(SocketAddr),
    Two(SocketAddrV4, SocketAddrV6),
}

async fn udp_tracker_to_socket_addrs(
    host: url::Host<&str>,
    port: u16,
) -> anyhow::Result<UdpTrackerResolveResult> {
    let res = match host {
        url::Host::Domain(name) => {
            // Use the first IPv4 and the first IPv6 addresses only.

            let mut v4: Option<SocketAddrV4> = None;
            let mut v6: Option<SocketAddrV6> = None;
            // Pocket Torrent : résolveur remplaçable (DNS chiffré par le VPN)
            for addr in librqbit_dualstack_sockets::resolve::lookup_host(name, port)
                .await
                .with_context(|| format!("error looking up hostname {name}"))?
            {
                match (v4, v6, addr) {
                    (None, _, SocketAddr::V4(addr)) => v4 = Some(addr),
                    (_, None, SocketAddr::V6(addr)) => v6 = Some(addr),
                    _ => continue,
                }
            }
            let res = match (v4, v6) {
                (Some(v4), Some(v6)) => UdpTrackerResolveResult::Two(v4, v6),
                (Some(v4), None) => UdpTrackerResolveResult::One(v4.into()),
                (None, Some(v6)) => UdpTrackerResolveResult::One(v6.into()),
                _ => anyhow::bail!("zero addresses returned looking up {name}"),
            };
            trace!(?res, "resolved");
            res
        }
        url::Host::Ipv4(addr) => UdpTrackerResolveResult::One((addr, port).into()),
        url::Host::Ipv6(addr) => UdpTrackerResolveResult::One((addr, port).into()),
    };
    Ok(res)
}

impl TrackerComms {
    /// Port annoncé aux trackers (4240 si inconnu, comme avant).
    fn announce_port(&self) -> u16 {
        match self
            .announce_port
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            0 => 4240,
            p => p,
        }
    }

    // TODO: fix too many args
    #[allow(clippy::too_many_arguments)]
    /// `trackers` dans l'ordre du .torrent. `failover` (Pocket Torrent, torrents privés, BEP 12) :
    /// un seul tracker à la fois, les suivants en secours ; sinon tous en même temps.
    pub fn start(
        info_hash: Id20,
        peer_id: Id20,
        trackers: Vec<Url>,
        failover: bool,
        // Pocket Torrent : pas de tracker UDP (proxy SOCKS5 : l'UDP ne passerait pas par lui et
        // révélerait l'adresse réelle)
        no_udp: bool,
        stats: Box<dyn TorrentStatsProvider>,
        force_interval: Option<Duration>,
        announce_port: std::sync::Arc<std::sync::atomic::AtomicU16>,
        clients: TrackerClients,
        udp_client: UdpTrackerClient,
    ) -> Option<BoxStream<'static, SocketAddr>> {
        let https_only = HTTPS_ONLY.load(std::sync::atomic::Ordering::Relaxed);
        let status = crate::status::StatusOwner::new(info_hash);
        // trackers écartés affichés « ignoré » dans l'appli, dans la même limite que les autres
        let skipped_shown = std::cell::Cell::new(0usize);
        let skip = |url: &Url, reason: &str| {
            if skipped_shown.get() < MAX_TRACKERS_PER_TORRENT {
                skipped_shown.set(skipped_shown.get() + 1);
                status.skipped(url.as_str(), reason);
            }
        };
        let mut unique = HashSet::new();
        let trackers = trackers
            .into_iter()
            .filter(|t| unique.insert(t.clone()))
            .filter(|t| {
                let keep = !https_only || t.scheme() == "https";
                if !keep {
                    skip(t, "ignoré : mode discret (trackers HTTPS seulement)");
                }
                keep
            })
            .filter(|t| {
                let keep = !no_udp || t.scheme() != "udp";
                if !keep {
                    skip(t, "ignoré : l'UDP ne passe pas par le proxy SOCKS5");
                }
                keep
            })
            .filter_map(|t| match t.scheme() {
                "http" | "https" => Some(SupportedTracker::Http(t)),
                "udp" => Some(SupportedTracker::Udp(t)),
                _ => {
                    debug!("unsupported tracker URL: {}", t);
                    skip(&t, "type de tracker non pris en charge");
                    None
                }
            })
            .take(MAX_TRACKERS_PER_TORRENT)
            .collect::<Vec<_>>();
        if trackers.is_empty() {
            debug!(?info_hash, "trackers list is empty");
            return None;
        }

        tracing::trace!(?trackers);

        let (tx, mut rx) = tokio::sync::mpsc::channel::<SocketAddr>(16);

        let s = async_stream::stream! {
            use futures::StreamExt;
            let comms = Arc::new(Self {
                info_hash,
                peer_id,
                stats,
                force_tracker_interval: force_interval,
                tx,
                announce_port,
                clients,
                key: rand::random(),
                status,
            });
            let mut futures = FuturesUnordered::new();
            if failover && trackers.len() > 1 {
                futures.push(comms.task_failover(trackers, udp_client.clone()).boxed());
            } else {
                for tracker in trackers {
                    futures.push(comms.add_tracker(tracker, &udp_client).boxed())
                }
            }
            while !(futures.is_empty()) {
                tokio::select! {
                    addr = rx.recv() => {
                        if let Some(addr) = addr {
                            yield addr;
                        }
                    }
                    e = futures.next(), if !futures.is_empty() => {
                        if let Some(Err(e)) = e {
                            debug!("error: {e}");
                        }
                    }
                }
            }
        };

        Some(s.boxed())
    }

    fn add_tracker(
        &self,
        url: SupportedTracker,
        client: &UdpTrackerClient,
    ) -> Either<
        impl std::future::Future<Output = anyhow::Result<()>> + '_ + Send,
        impl std::future::Future<Output = anyhow::Result<()>> + '_ + Send,
    > {
        let info_hash = self.info_hash;
        match url {
            SupportedTracker::Udp(url) => {
                let span = debug_span!(parent: None, "udp_tracker", tracker = %url, info_hash = ?info_hash);
                self.task_single_tracker_monitor_udp(url, client.clone())
                    .instrument(span)
                    .right_future()
            }
            SupportedTracker::Http(url) => {
                let span = debug_span!(
                    parent: None,
                    "http_tracker",
                    tracker = %url,
                    info_hash = ?info_hash
                );
                self.task_single_tracker_monitor_http(url)
                    .instrument(span)
                    .left_future()
            }
        }
    }

    /// Pocket Torrent : torrents privés (BEP 12, BEP 27). Un tracker privé liste souvent plusieurs
    /// adresses du même site ; annoncer sur toutes à la fois lui ferait compter les envois en
    /// double. Un seul tracker à la fois, dans l'ordre du .torrent ; s'il ne répond pas, le
    /// suivant prend le relais. Quand tous ont échoué d'affilée, attente croissante (1 à 10 min).
    async fn task_failover(
        &self,
        trackers: Vec<SupportedTracker>,
        udp_client: UdpTrackerClient,
    ) -> anyhow::Result<()> {
        const STANDBY: &str = "en secours : utilisé si le tracker actif ne répond plus";
        for tracker in &trackers[1..] {
            self.status.skipped(tracker.url().as_str(), STANDBY);
        }
        let mut index = 0;
        let mut failed_in_row = 0usize;
        let mut started = HashSet::<Url>::new();
        let mut prev_udp_addrs = std::collections::HashMap::<Url, UdpTrackerResolveResult>::new();
        loop {
            let tracker = &trackers[index];
            let url = tracker.url();
            let result = match tracker {
                SupportedTracker::Http(url) => {
                    let event = started
                        .insert(url.clone())
                        .then_some(tracker_comms_http::TrackerRequestEvent::Started);
                    self.tracker_one_request_http(url, event).await
                }
                SupportedTracker::Udp(url) => {
                    self.tracker_one_request_udp_url(url, &udp_client, &mut prev_udp_addrs)
                        .await
                }
            };
            match result {
                Ok(interval) => {
                    failed_in_row = 0;
                    tokio::time::sleep(self.force_tracker_interval.unwrap_or(interval)).await;
                }
                Err(err) => {
                    debug!(tracker = %url, "failover: {err:#}");
                    failed_in_row += 1;
                    let next = (index + 1) % trackers.len();
                    let full_rounds = failed_in_row / trackers.len();
                    let wait = if failed_in_row % trackers.len() == 0 {
                        Duration::from_secs((60u64 << full_rounds.min(4)).min(600))
                    } else {
                        Duration::ZERO
                    };
                    self.status.failure(url.as_str(), &format!("{err:#}"), None);
                    if next != index {
                        self.status.connecting(trackers[next].url().as_str());
                    }
                    index = next;
                    tokio::time::sleep(wait).await;
                }
            }
        }
    }

    /// Une annonce UDP (résolution comprise), pour `task_failover`.
    async fn tracker_one_request_udp_url(
        &self,
        url: &Url,
        client: &UdpTrackerClient,
        prev_addrs: &mut std::collections::HashMap<Url, UdpTrackerResolveResult>,
    ) -> anyhow::Result<Duration> {
        let (host, port) = (
            url.host().context("missing host")?,
            url.port().context("missing port")?,
        );
        let addrs = match udp_tracker_to_socket_addrs(host, port).await {
            Ok(addrs) => {
                prev_addrs.insert(url.clone(), addrs);
                addrs
            }
            Err(err) => *prev_addrs.get(url).ok_or(err)?,
        };
        let first = match addrs {
            UdpTrackerResolveResult::One(addr) => addr,
            UdpTrackerResolveResult::Two(v4, _) => v4.into(),
        };
        let result = match (self.tracker_one_request_udp(first, client).await, addrs) {
            (Err(_), UdpTrackerResolveResult::Two(_, v6)) => {
                self.tracker_one_request_udp(v6.into(), client).await
            }
            (result, _) => result,
        };
        let (sleep, peers, swarm) = result?;
        self.status.success(url.as_str(), peers, Some(swarm), sleep);
        Ok(sleep)
    }

    async fn task_single_tracker_monitor_http(&self, tracker_url: Url) -> anyhow::Result<()> {
        trace!(url=%tracker_url, "starting monitor");
        let mut event = Some(tracker_comms_http::TrackerRequestEvent::Started);
        self.status.connecting(tracker_url.as_str());

        loop {
            let interval = (|| self.tracker_one_request_http(&tracker_url, event))
                .retry(
                    ExponentialBuilder::new()
                        .without_max_times()
                        .with_jitter()
                        .with_factor(2.)
                        .with_min_delay(Duration::from_secs(10))
                        .with_max_delay(Duration::from_secs(600)),
                )
                .notify(|err, retry_in| {
                    debug!(?retry_in, "error calling tracker: {err:#}");
                    self.status
                        .failure(tracker_url.as_str(), &format!("{err:#}"), Some(retry_in));
                })
                .await
                .context("this shouldn't fail")?;

            event = None;
            let interval = self.force_tracker_interval.unwrap_or(interval);
            debug!("sleeping for {:?} after calling tracker", interval);
            tokio::time::sleep(interval).await;
        }
    }

    async fn tracker_one_request_http(
        &self,
        tracker_url: &Url,
        event: Option<tracker_comms_http::TrackerRequestEvent>,
    ) -> anyhow::Result<Duration> {
        let stats = self.stats.get();
        let request = tracker_comms_http::TrackerRequest {
            info_hash: &self.info_hash,
            peer_id: &self.peer_id,
            port: self.announce_port(),
            uploaded: stats.uploaded_bytes,
            downloaded: stats.downloaded_bytes,
            left: stats.get_left_to_download_bytes(),
            compact: true,
            no_peer_id: false,
            event,
            ip: None,
            numwant: None,
            key: Some(self.key),
            trackerid: None,
        };

        let mut url = tracker_url.clone();

        let mut queries = request.as_querystring();
        if let Some(url_query) = url.query() {
            queries.push_str(&format!("&{}", url_query));
        }
        url.set_query(Some(&queries));

        let client = if !is_local(&url) {
            &self.clients.public
        } else if matches!(url.path(), "/announce" | "/announce.php") {
            &self.clients.local
        } else {
            bail!("adresse du réseau local refusée : seul « /announce » y est permis");
        };
        let mut response: reqwest::Response = client.get(url).send().await?;
        if !response.status().is_success() {
            anyhow::bail!("tracker responded with {:?}", response.status());
        }
        // Pocket Torrent : réponse lue par morceaux et plafonnée ; `bytes()` lisait tout en
        // mémoire, un tracker hostile pouvait envoyer un flux sans fin et arrêter l'application.
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            if bytes.len() + chunk.len() > MAX_HTTP_RESPONSE_BYTES {
                bail!("tracker response too large");
            }
            bytes.extend_from_slice(&chunk);
        }
        if let Ok((error, _)) =
            bencode::from_bytes_with_rest::<tracker_comms_http::TrackerError>(&bytes)
        {
            anyhow::bail!(
                "tracker returned failure. Failure reason: {}",
                error.failure_reason
            )
        };
        let response = bencode::from_bytes_with_rest::<tracker_comms_http::TrackerResponse>(&bytes)
            .map_err(|e| {
                tracing::trace!("error deserializing TrackerResponse: {e:#}");
                e.into_kind()
            })?
            .0;

        let mut peers = 0;
        for peer in response.iter_peers() {
            self.tx.send(peer).await?;
            peers += 1;
        }
        let interval = Duration::from_secs(response.min_interval.unwrap_or(response.interval));
        let swarm = match (response.complete, response.incomplete) {
            (Some(seeders), Some(leechers)) => Some(crate::status::Swarm { seeders, leechers }),
            _ => None,
        };
        self.status.success(
            tracker_url.as_str(),
            peers,
            swarm,
            self.force_tracker_interval.unwrap_or(interval),
        );
        Ok(interval)
    }

    async fn task_single_tracker_monitor_udp(
        &self,
        url: Url,
        client: UdpTrackerClient,
    ) -> anyhow::Result<()> {
        if url.scheme() != "udp" {
            bail!("expected UDP scheme in {}", url);
        }
        let (host, port) = (
            url.host().context("missing host")?,
            url.port().context("missing port")?,
        );

        let mut sleep_interval: Option<Duration> = None;
        let mut prev_addrs: Option<UdpTrackerResolveResult> = None;
        self.status.connecting(url.as_str());
        loop {
            if let Some(i) = sleep_interval {
                trace!(interval=?sleep_interval, "sleeping");
                tokio::time::sleep(i).await;
            }

            // This should retry forever until the addrs are resolved.
            let addrs = (async || {
                udp_tracker_to_socket_addrs(host.clone(), port)
                    .instrument(trace_span!("resolve", ?host))
                    .await
                    .or_else(|err| prev_addrs.ok_or(err))
            })
            .retry(
                ExponentialBuilder::new()
                    .without_max_times()
                    .with_max_delay(Duration::from_secs(60))
                    .with_jitter(),
            )
            .notify(|err, retry| {
                debug!(retry_in=?retry, "error resolving tracker: {err:#}");
                self.status
                    .failure(url.as_str(), &format!("{err:#}"), Some(retry));
            })
            .await
            .context("this shouldn't happen: failed resolving tracker addrs")?;

            prev_addrs = Some(addrs);

            match addrs {
                UdpTrackerResolveResult::One(addr) => {
                    match self
                        .tracker_one_request_udp(addr, &client)
                        .instrument(trace_span!("udp request", ?addr))
                        .await
                    {
                        Ok((sleep, peers, swarm)) => {
                            self.status.success(url.as_str(), peers, Some(swarm), sleep);
                            sleep_interval = Some(sleep)
                        }
                        Err(err) => {
                            let retry = sleep_interval.unwrap_or(Duration::from_secs(60));
                            self.status
                                .failure(url.as_str(), &format!("{err:#}"), Some(retry));
                            sleep_interval = Some(retry)
                        }
                    }
                }
                UdpTrackerResolveResult::Two(v4, v6) => {
                    let (r4, r6) = tokio::join!(
                        self.tracker_one_request_udp(v4.into(), &client)
                            .instrument(trace_span!("udp request", addr=?v4)),
                        self.tracker_one_request_udp(v6.into(), &client)
                            .instrument(trace_span!("udp request", addr=?v6))
                    );
                    let peers = r4.as_ref().map_or(0, |r| r.1) + r6.as_ref().map_or(0, |r| r.1);
                    // même essaim vu en IPv4 et en IPv6 : le plus grand des deux comptes
                    let swarm = [&r4, &r6]
                        .into_iter()
                        .filter_map(|r| r.as_ref().ok().map(|r| r.2))
                        .reduce(|a, b| crate::status::Swarm {
                            seeders: a.seeders.max(b.seeders),
                            leechers: a.leechers.max(b.leechers),
                        });
                    let error = match (&r4, &r6) {
                        (Err(e), Err(_)) => Some(format!("{e:#}")),
                        _ => None,
                    };
                    sleep_interval = Some(
                        r4.or(r6)
                            .ok()
                            .map(|r| r.0)
                            .or(sleep_interval)
                            .unwrap_or(Duration::from_secs(60)),
                    );
                    let next = sleep_interval.unwrap_or(Duration::from_secs(60));
                    match error {
                        Some(error) => self.status.failure(url.as_str(), &error, Some(next)),
                        None => self.status.success(url.as_str(), peers, swarm, next),
                    }
                }
            }
        }
    }

    async fn tracker_one_request_udp(
        &self,
        addr: SocketAddr,
        client: &UdpTrackerClient,
    ) -> anyhow::Result<(Duration, usize, crate::status::Swarm)> {
        use tracker_comms_udp::*;

        let stats = self.stats.get();
        let request = AnnounceFields {
            info_hash: self.info_hash,
            peer_id: self.peer_id,
            downloaded: stats.downloaded_bytes,
            left: stats.get_left_to_download_bytes(),
            uploaded: stats.uploaded_bytes,
            event: match stats.torrent_state {
                TrackerCommsStatsState::None => EVENT_NONE,
                TrackerCommsStatsState::Initializing => EVENT_STARTED,
                TrackerCommsStatsState::Paused => EVENT_STOPPED,
                TrackerCommsStatsState::Live => {
                    if stats.is_completed() {
                        EVENT_COMPLETED
                    } else {
                        EVENT_STARTED
                    }
                }
            },
            key: self.key,
            port: self.announce_port(),
        };

        match client.announce(addr, request).await {
            Ok(response) => {
                trace!(len = response.addrs.len(), "received announce response");
                let peers = response.addrs.len();
                for addr in response.addrs {
                    self.tx.send(addr).await.context("rx closed")?;
                }
                let sleep = response.interval.max(5);
                let sleep = Duration::from_secs(sleep as u64);
                let swarm = crate::status::Swarm {
                    seeders: response.seeders.into(),
                    leechers: response.leechers.into(),
                };
                Ok((sleep, peers, swarm))
            }
            Err(e) => {
                debug!(?addr, "error reading announce response: {e:#}");
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Faux tracker HTTP en bac à sable (127.0.0.1) : répond `body` en boucle `repeat` fois.
    async fn fake_tracker(body: &'static [u8], repeat: usize) -> Url {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut request = [0u8; 4096];
                    let _ = socket.read(&mut request).await;
                    let _ = socket
                        .write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n")
                        .await;
                    for _ in 0..repeat {
                        if socket.write_all(body).await.is_err() {
                            return;
                        }
                    }
                });
            }
        });
        Url::parse(&format!("http://{addr}/announce")).unwrap()
    }

    fn clients() -> TrackerClients {
        let local = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        TrackerClients {
            public: reqwest::Client::new(),
            local,
        }
    }

    fn comms(info_hash: Id20) -> (TrackerComms, tokio::sync::mpsc::Receiver<SocketAddr>) {
        let (tx, rx) = tokio::sync::mpsc::channel(16);
        let comms = TrackerComms {
            info_hash,
            peer_id: Id20::new([2; 20]),
            stats: Box::new(()),
            force_tracker_interval: None,
            tx,
            announce_port: Arc::new(std::sync::atomic::AtomicU16::new(6881)),
            clients: clients(),
            key: 0,
            status: crate::status::StatusOwner::new(info_hash),
        };
        (comms, rx)
    }

    #[tokio::test]
    async fn http_announce_reports_the_swarm() {
        let url = fake_tracker(
            b"d8:completei40e10:incompletei3e8:intervali1800e5:peers6:\x7f\x00\x00\x01\x1a\xe1e",
            1,
        )
        .await;
        let hash = Id20::new([3; 20]);
        let (comms, mut rx) = comms(hash);
        comms.tracker_one_request_http(&url, None).await.unwrap();
        assert_eq!(rx.recv().await.unwrap(), "127.0.0.1:6881".parse().unwrap());
        let status = crate::status::tracker_statuses(&hash);
        assert_eq!(
            status[0].swarm,
            Some(crate::status::Swarm {
                seeders: 40,
                leechers: 3
            })
        );
    }

    /// Faux tracker HTTP qui compte ses annonces ; `ok` : réponse valide (un pair), sinon HTTP 500.
    async fn counting_tracker(ok: bool, hits: Arc<std::sync::atomic::AtomicUsize>) -> Url {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                hits.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                tokio::spawn(async move {
                    let mut request = [0u8; 4096];
                    let _ = socket.read(&mut request).await;
                    let answer: &[u8] = if ok {
                        b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nd8:intervali1800e5:peers6:\x7f\x00\x00\x01\x1a\xe1e"
                    } else {
                        b"HTTP/1.1 500 Internal Server Error\r\nConnection: close\r\n\r\n"
                    };
                    let _ = socket.write_all(answer).await;
                });
            }
        });
        Url::parse(&format!("http://{addr}/announce")).unwrap()
    }

    /// Torrent privé : un seul tracker à la fois. Le premier est en panne : le deuxième prend le
    /// relais, le troisième (en secours) n'est jamais contacté.
    #[tokio::test]
    async fn private_torrents_use_one_tracker_at_a_time() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let hits: Vec<Arc<AtomicUsize>> = (0..3).map(|_| Arc::new(AtomicUsize::new(0))).collect();
        let trackers = vec![
            counting_tracker(false, hits[0].clone()).await,
            counting_tracker(true, hits[1].clone()).await,
            counting_tracker(true, hits[2].clone()).await,
        ];
        let hash = Id20::new([8; 20]);
        let udp = UdpTrackerClient::new(Default::default(), None)
            .await
            .unwrap();
        let mut stream = TrackerComms::start(
            hash,
            Id20::new([9; 20]),
            trackers.clone(),
            true,
            false,
            Box::new(()),
            None,
            Arc::new(std::sync::atomic::AtomicU16::new(6881)),
            clients(),
            udp,
        )
        .unwrap();
        let peer = tokio::time::timeout(Duration::from_secs(10), stream.next())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(peer, "127.0.0.1:6881".parse().unwrap());
        assert_eq!(hits[0].load(Ordering::SeqCst), 1, "premier essayé une fois");
        assert_eq!(hits[1].load(Ordering::SeqCst), 1, "deuxième : relais");
        assert_eq!(
            hits[2].load(Ordering::SeqCst),
            0,
            "troisième jamais contacté"
        );
        let states: Vec<_> = crate::status::tracker_statuses(&hash)
            .into_iter()
            .map(|s| (s.url, s.state))
            .collect();
        use crate::status::TrackerState::*;
        assert!(
            states.contains(&(trackers[0].to_string(), Failing)),
            "{states:?}"
        );
        assert!(
            states.contains(&(trackers[1].to_string(), Working)),
            "{states:?}"
        );
        assert!(
            states.contains(&(trackers[2].to_string(), Skipped)),
            "{states:?}"
        );
    }

    #[tokio::test]
    async fn trackers_per_torrent_are_bounded() {
        let hash = Id20::new([5; 20]);
        let trackers: Vec<Url> = (0..5000)
            .map(|i| Url::parse(&format!("wss://t{i}.example/announce")).unwrap())
            .chain(
                (0..5000)
                    .map(|i| Url::parse(&format!("udp://t{i}.example:1337/announce")).unwrap()),
            )
            .collect();
        let udp = UdpTrackerClient::new(Default::default(), None)
            .await
            .unwrap();
        let stream = TrackerComms::start(
            hash,
            Id20::new([6; 20]),
            trackers,
            false,
            false,
            Box::new(()),
            None,
            Arc::new(std::sync::atomic::AtomicU16::new(6881)),
            clients(),
            udp,
        );
        assert!(stream.is_some());
        // types inconnus affichés « ignoré », dans la même limite (pas des milliers d'entrées)
        let shown = crate::status::tracker_statuses(&hash).len();
        assert!(shown > 0 && shown <= MAX_TRACKERS_PER_TORRENT, "{shown}");
    }

    /// Faux appareil du réseau local : note les adresses demandées. `answer` : sa réponse.
    async fn local_device(answer: String) -> (SocketAddr, Arc<parking_lot::Mutex<Vec<String>>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(parking_lot::Mutex::new(Vec::new()));
        let log = seen.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut request = [0u8; 4096];
                let n = socket.read(&mut request).await.unwrap_or(0);
                let text = String::from_utf8_lossy(&request[..n]).into_owned();
                log.lock()
                    .push(text.lines().next().unwrap_or_default().to_owned());
                let _ = socket.write_all(answer.as_bytes()).await;
            }
        });
        (addr, seen)
    }

    /// Un magnet piégé ne doit pas faire appeler une page quelconque de la box ou d'un autre
    /// appareil (« /reboot.cgi »), ni directement, ni par la redirection d'un tracker.
    #[tokio::test]
    async fn trackers_cannot_command_devices_of_the_local_network() {
        let ok = "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nd8:intervali1800e5:peers0:e";
        let (device, seen) = local_device(ok.to_owned()).await;
        let (comms, _rx) = comms(Id20::new([11; 20]));
        for target in [
            format!("http://{device}/reboot.cgi?confirm=1"),
            format!("http://localhost:{}/apply.cgi/announce", device.port()),
            format!("http://[::ffff:127.0.0.1]:{}/reboot.cgi", device.port()),
            format!("http://{device}/announce/../reboot.cgi"),
            format!("http://2130706433:{}/reboot.cgi", device.port()),
        ] {
            let url = Url::parse(&target).unwrap();
            let _ = comms.tracker_one_request_http(&url, None).await;
        }
        let (tracker, _) = local_device(format!(
            "HTTP/1.1 302 Found\r\nLocation: http://{device}/reboot.cgi?confirm=1\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
        ))
        .await;
        let url = Url::parse(&format!("http://{tracker}/announce")).unwrap();
        let _ = comms.tracker_one_request_http(&url, None).await;
        assert!(seen.lock().is_empty(), "{:?}", seen.lock());

        // un vrai tracker de ce réseau reste utilisable
        let url = Url::parse(&format!("http://{device}/announce")).unwrap();
        comms.tracker_one_request_http(&url, None).await.unwrap();
        assert_eq!(seen.lock().len(), 1);
    }

    #[tokio::test]
    async fn endless_http_answer_is_cut_instead_of_filling_memory() {
        // 64 Mio envoyés (au-delà du plafond de 4 Mio) : la réponse est abandonnée
        let url = fake_tracker(&[b'x'; 64 * 1024], 1024).await;
        let (comms, _rx) = comms(Id20::new([4; 20]));
        let err = comms
            .tracker_one_request_http(&url, None)
            .await
            .unwrap_err();
        assert!(format!("{err:#}").contains("too large"), "{err:#}");
    }
}
