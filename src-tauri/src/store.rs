//! Informations propres à Pocket Torrent sur chaque téléchargement (catégorie, priorité,
//! destination, raison d'une pause, envoi en ligne…), enregistrées dans `jobs.json`.
//! L'état des torrents eux-mêmes est gardé par librqbit.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::settings::{SeedingSettings, UploadHost};

/// Lecture d'un fichier JSON abîmé : valeurs par défaut, remplacées par chaque valeur
/// enregistrée qui reste valide (champ par champ ; pour une liste, élément par élément).
/// Un seul champ ou un seul téléchargement illisible ne fait plus tout perdre.
pub fn salvage<T: Default + Serialize + serde::de::DeserializeOwned>(bytes: &[u8]) -> T {
    use serde_json::Value;
    fn leaves(defaults: &Value, path: Vec<String>, saved: Value, out: &mut Vec<(Vec<String>, Value)>) {
        match (defaults, saved) {
            (Value::Object(defaults), Value::Object(saved)) => {
                for (key, value) in saved {
                    let mut path = path.clone();
                    path.push(key.clone());
                    match defaults.get(&key) {
                        Some(default) => leaves(default, path, value, out),
                        None => out.push((path, value)),
                    }
                }
            }
            (_, saved) => out.push((path, saved)),
        }
    }
    let valid = |candidate: &Value| serde_json::from_value::<T>(candidate.clone()).is_ok();
    // le chemin ne traverse que des objets (ceux des valeurs par défaut)
    let slot = |root: &mut Value, path: &[String], value: Value| {
        *path.iter().fold(root, |node, key| &mut node[key.as_str()]) = value;
    };
    let Ok(saved) = serde_json::from_slice::<Value>(bytes) else { return T::default() };
    let Ok(mut kept) = serde_json::to_value(T::default()) else { return T::default() };
    let mut found = Vec::new();
    leaves(&kept, Vec::new(), saved, &mut found);
    for (path, value) in found {
        let mut candidate = kept.clone();
        slot(&mut candidate, &path, value.clone());
        if valid(&candidate) {
            kept = candidate;
        } else if let Value::Array(items) = value {
            let mut good = Vec::new();
            for item in items {
                good.push(item);
                let mut candidate = kept.clone();
                slot(&mut candidate, &path, Value::Array(good.clone()));
                if !valid(&candidate) {
                    good.pop();
                }
            }
            slot(&mut kept, &path, Value::Array(good));
            if !valid(&kept) {
                slot(&mut kept, &path, Value::Array(Vec::new()));
            }
        }
    }
    serde_json::from_value(kept).unwrap_or_default()
}

/// Écrit un fichier sans jamais laisser de version à moitié écrite : fichier temporaire mis sur
/// le disque, puis renommé. Une coupure de courant (arrêt du PC programmé compris) laisse
/// l'ancienne version ou la nouvelle, jamais un fichier vide.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    std::fs::rename(tmp, path)?;
    Ok(())
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    High,
    #[default]
    Normal,
    Low,
}

impl Priority {
    pub fn rank(self) -> u8 {
        match self {
            Priority::High => 0,
            Priority::Normal => 1,
            Priority::Low => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Dest {
    /// Garder sur le PC.
    #[default]
    Local,
    /// Envoyer en ligne une fois terminé (service choisi dans les réglages ; nom d'origine gardé
    /// pour les téléchargements déjà enregistrés).
    StorageTo,
}

/// Une destination inconnue devient « garder sur le PC » : rien n'est envoyé en ligne sans que
/// l'utilisateur l'ait choisi.
impl<'de> Deserialize<'de> for Dest {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match String::deserialize(deserializer)?.as_str() {
            "storageTo" => Dest::StorageTo,
            _ => Dest::Local,
        })
    }
}

/// Pourquoi un téléchargement est arrêté.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hold {
    /// Mis en pause par l'utilisateur.
    User,
    /// En attente d'une place dans la file.
    Queue,
    /// Mis en pause par le mode jeu, repris automatiquement ensuite.
    Game,
    /// Espace disque insuffisant.
    Disk,
    /// VPN exigé mais coupé : reprise automatique quand il revient.
    Vpn,
    /// Limite de partage (ratio ou durée) atteinte.
    Seeded,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Common {
    pub category: Option<String>,
    /// Étiquettes libres (voir `clean_tags`), en plus de la catégorie.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    pub priority: Priority,
    pub dest: Dest,
    pub added_at: u64,
    pub finished_at: Option<u64>,
    pub hold: Option<Hold>,
    /// « Démarrer maintenant » : ignore la limite de la file d'attente.
    pub forced: bool,
    pub warning: Option<String>,
    pub error: Option<String>,
    pub error_notified: bool,
    pub delivery: Option<Delivery>,
    /// Choix de l'envoi fait à la demande (menu du téléchargement), à la place des réglages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub send_options: Option<SendOptions>,
    /// Analyse Microsoft Defender du téléchargement terminé (option des réglages).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scan: Option<Scan>,
}

/// Résultat de l'analyse Microsoft Defender d'un téléchargement terminé, affiché sous celui-ci.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum Scan {
    /// En cours (jamais conservé d'un lancement à l'autre).
    Running,
    Clean,
    Threat {
        threats: Vec<String>,
    },
    /// Defender absent, désactivé ou remplacé par un autre antivirus.
    Unavailable,
}

impl Common {
    pub fn new(category: Option<String>, priority: Priority, dest: Dest) -> Self {
        Self { category, priority, dest, added_at: now_ms(), ..Default::default() }
    }
}

const MAX_TAGS: usize = 10;
const MAX_TAG_CHARS: usize = 30;

/// Étiquettes nettoyées : espaces réduits, vides et doublons (sans tenir compte des majuscules)
/// retirés.
pub fn clean_tags(tags: &[String]) -> Result<Vec<String>, String> {
    let mut clean: Vec<String> = Vec::new();
    for tag in tags {
        let visible: String = tag.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let tag = visible.split_whitespace().collect::<Vec<_>>().join(" ");
        if tag.chars().count() > MAX_TAG_CHARS {
            return Err(format!("Étiquette trop longue ({MAX_TAG_CHARS} caractères au plus)."));
        }
        if !tag.is_empty() && !clean.iter().any(|t| t.to_lowercase() == tag.to_lowercase()) {
            clean.push(tag);
        }
    }
    if clean.len() > MAX_TAGS {
        return Err(format!("{MAX_TAGS} étiquettes au plus."));
    }
    Ok(clean)
}

/// Envoi en ligne lancé à la demande, avec ses propres choix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendOptions {
    /// Service d'hébergement (storage.to si absent : envois enregistrés par une version précédente).
    #[serde(default)]
    pub host: UploadHost,
    /// Durée de vie des liens, en jours (1 à 7 ; storage.to seulement).
    pub expiry_days: u8,
    /// Effacement de storage.to après ce nombre de téléchargements (0 : sans limite).
    pub max_downloads: u16,
    /// Efface les fichiers du PC une fois envoyés.
    pub delete_local: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeliveryState {
    Uploading,
    Done,
    Error,
}

/// Envoi en ligne une fois le téléchargement fini.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    /// Service qui héberge les fichiers (storage.to pour les envois d'avant le choix du service).
    #[serde(default)]
    pub host: UploadHost,
    /// Nom du service au moment de l'envoi (celui d'un hébergeur personnalisé peut changer ou
    /// disparaître des réglages).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_name: Option<String>,
    pub state: DeliveryState,
    /// Préparation de l'archive zip avant l'envoi (`sent_bytes` : octets déjà mis dedans).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compressing: bool,
    pub sent_bytes: u64,
    pub total_bytes: u64,
    pub links: Vec<Link>,
    /// Fin de validité des liens (storage.to ; les autres services effacent après inactivité).
    pub expires_at: Option<u64>,
    /// Les fichiers en ligne peuvent être supprimés depuis Pocket Torrent (pas un envoi
    /// VikingFile sans compte).
    #[serde(default = "yes")]
    pub deletable: bool,
    /// Copies laissées en ligne par des envois interrompus, pas encore supprimées.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leftovers: Vec<OnlineCopy>,
}

/// Fichiers en ligne chez un service.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineCopy {
    pub host: UploadHost,
    pub links: Vec<Link>,
}

impl Delivery {
    /// Tout ce que cet envoi a laissé en ligne et qui peut être supprimé.
    pub fn online_copies(&self) -> Vec<OnlineCopy> {
        let mut copies = self.leftovers.clone();
        if self.deletable && !self.links.is_empty() {
            copies.push(OnlineCopy { host: self.host.clone(), links: self.links.clone() });
        }
        copies
    }

    /// Nom du service qui héberge les fichiers.
    pub fn host_name(&self) -> String {
        self.host_name.clone().unwrap_or_else(|| self.host.label().to_owned())
    }
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub name: String,
    pub size: u64,
    /// Identifiant du fichier ou de la collection (dossier) chez le service d'hébergement.
    pub key: String,
    pub url: String,
    /// « file » ou « collection » (tous les fichiers du téléchargement sous un seul lien).
    #[serde(default = "file_kind")]
    pub kind: String,
    /// Preuve de propriété renvoyée par le service (storage.to, compte invité GoFile), pour
    /// supprimer le fichier. Vide avec un compte : son jeton reste dans le Gestionnaire
    /// d'identification. Jamais envoyée à l'interface (retirée par `overview`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub owner_token: String,
}

impl Link {
    pub fn new(name: String, size: u64, kind: &str, hosted: crate::hosts::Hosted) -> Self {
        Self { name, size, key: hosted.id, url: hosted.url, kind: kind.to_owned(), owner_token: hosted.owner_token }
    }
}

fn file_kind() -> String {
    "file".into()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TorrentEntry {
    #[serde(flatten)]
    pub common: Common,
    /// Copie des infos du torrent, utile une fois retiré du moteur (après un envoi en ligne).
    pub name: Option<String>,
    pub wanted_bytes: u64,
    pub file_count: usize,
    pub selected_files: usize,
    pub folder: Option<PathBuf>,
    /// Faux une fois le torrent retiré du moteur (fichiers envoyés en ligne puis effacés).
    pub removed: bool,
    /// Ordre de téléchargement des fichiers choisi par l'utilisateur (§4.1). Le moteur ne le
    /// garde que tant que le torrent tourne : réappliqué après une pause ou un redémarrage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_priorities: Option<Vec<usize>>,
    /// Vitesse de réception maximale choisie pour ce torrent, en Ko/s (0 = aucune limite propre).
    pub limit_kbps: u32,
    /// Limites de partage propres à ce torrent ; absentes : celles des réglages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seeding: Option<SeedingSettings>,
    /// Octets envoyés depuis l'ajout. Le moteur recompte à partir de zéro à chaque pause ou
    /// redémarrage ; `uploaded_seen` : sa dernière valeur déjà comptée ici.
    pub uploaded_bytes: u64,
    #[serde(skip)]
    pub uploaded_seen: u64,
    /// Pièces téléchargées dans l'ordre (réappliqué au moteur par la boucle).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sequential: bool,
    /// Super-partage (BEP 16) une fois terminé (réappliqué au moteur par la boucle).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub super_seeding: bool,
    /// Fichier .torrent local d'où vient ce torrent (absent pour un magnet ou un lien http),
    /// proposé à la suppression avec le téléchargement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_file: Option<PathBuf>,
    /// Téléchargé dans le dossier « en cours » (`incomplete_folder`) : dossier où le déplacer une
    /// fois terminé. Retiré après le déplacement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub final_folder: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incomplete_folder: Option<PathBuf>,
    /// Torrent créé dans Pocket Torrent à partir de fichiers de l'utilisateur, partagés là où ils
    /// sont : ces fichiers d'origine ne sont jamais effacés par l'appli (suppression, envoi en ligne).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub created: bool,
}

impl TorrentEntry {
    /// Ajoute au total ce que le moteur a envoyé depuis la dernière fois ; vrai s'il a changé.
    pub fn count_uploaded(&mut self, engine_total: u64) -> bool {
        // compteur reparti de zéro (pause, redémarrage du moteur)
        let new = engine_total.checked_sub(self.uploaded_seen).unwrap_or(engine_total);
        self.uploaded_seen = engine_total;
        self.uploaded_bytes = self.uploaded_bytes.saturating_add(new);
        new > 0
    }

    /// Ratio ou durée de partage atteints (`general` : limites des réglages, 0 = illimité).
    pub fn seeding_limit_reached(&self, general: SeedingSettings, now: u64) -> bool {
        let limits = self.seeding.unwrap_or(general);
        let ratio = limits.ratio_limit > 0.0
            && self.wanted_bytes > 0
            && self.uploaded_bytes as f64 / self.wanted_bytes as f64 >= limits.ratio_limit;
        let time = limits.time_limit_minutes > 0
            && self
                .common
                .finished_at
                .is_some_and(|at| now.saturating_sub(at) >= u64::from(limits.time_limit_minutes) * 60_000);
        ratio || time
    }
}

/// Magnet en attente de ses métadonnées.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingTorrent {
    pub id: String,
    pub link: String,
    pub name: Option<String>,
    pub only_files: Option<Vec<usize>>,
    #[serde(flatten)]
    pub common: Common,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectEntry {
    pub id: String,
    pub link: String,
    pub limit_kbps: u32,
    pub name: Option<String>,
    pub total_bytes: u64,
    pub received_bytes: u64,
    pub folder: PathBuf,
    /// Dossier du fichier « .part » s'il diffère de `folder` (dossier « en cours ») : le
    /// fichier terminé est ensuite déplacé dans `folder`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part_folder: Option<PathBuf>,
    pub part_path: Option<PathBuf>,
    /// Version du fichier en cours de réception (voir `direct::FileState`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validator: Option<String>,
    pub final_path: Option<PathBuf>,
    #[serde(flatten)]
    pub common: Common,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StoreData {
    /// Clé : empreinte du torrent.
    pub torrents: BTreeMap<String, TorrentEntry>,
    pub pending: Vec<PendingTorrent>,
    pub directs: Vec<DirectEntry>,
    /// Statistiques cumulées (octets reçus et envoyés), voir `manager::stats`.
    pub totals: TrafficTotals,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TrafficTotals {
    pub downloaded: u64,
    pub uploaded: u64,
    /// Début du décompte (ms depuis 1970), 0 tant que rien n'a été compté.
    pub since: u64,
}

impl StoreData {
    pub fn load(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else { return Self::default() };
        serde_json::from_slice(&bytes).unwrap_or_else(|err| {
            tracing::error!(
                "jobs.json illisible ({err}) : téléchargements valides repris, copie dans jobs.json.illisible"
            );
            let _ = std::fs::copy(path, path.with_extension("json.illisible"));
            salvage(&bytes)
        })
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        write_atomic(path, &serde_json::to_vec(self)?)
    }

    pub fn direct_mut(&mut self, id: &str) -> Option<&mut DirectEntry> {
        self.directs.iter_mut().find(|d| d.id == id)
    }

    pub fn pending_mut(&mut self, id: &str) -> Option<&mut PendingTorrent> {
        self.pending.iter_mut().find(|p| p.id == id)
    }
}

#[cfg(test)]
mod entry_tests {
    use super::{Common, SeedingSettings, TorrentEntry, clean_tags};

    #[test]
    fn uploads_add_up_across_pauses_and_restarts() {
        let mut entry = TorrentEntry::default();
        for engine_total in [100, 250, 250, 0, 40, 10] {
            entry.count_uploaded(engine_total);
        }
        assert_eq!(entry.uploaded_bytes, 250 + 40 + 10);
        // relu au démarrage suivant : le total reste, le compteur du moteur repart de zéro
        let saved = serde_json::to_string(&entry).unwrap();
        let mut entry: TorrentEntry = serde_json::from_str(&saved).unwrap();
        assert!(entry.count_uploaded(5));
        assert_eq!(entry.uploaded_bytes, 305);
        assert!(!entry.count_uploaded(5), "rien de nouveau");
    }

    #[test]
    fn a_torrent_can_have_its_own_seeding_limits() {
        let limits = |ratio_limit, time_limit_minutes| SeedingSettings { ratio_limit, time_limit_minutes };
        let mut entry = TorrentEntry {
            wanted_bytes: 100,
            uploaded_bytes: 150,
            common: Common { finished_at: Some(0), ..Default::default() },
            ..Default::default()
        };
        assert!(!entry.seeding_limit_reached(limits(0.0, 0), u64::MAX), "0 : illimité");
        assert!(entry.seeding_limit_reached(limits(1.5, 0), 0));
        assert!(entry.seeding_limit_reached(limits(0.0, 10), 600_000));
        assert!(!entry.seeding_limit_reached(limits(0.0, 10), 599_999));
        entry.seeding = Some(limits(0.0, 0));
        assert!(!entry.seeding_limit_reached(limits(1.0, 1), u64::MAX), "illimité pour ce torrent");
        entry.seeding = Some(limits(1.2, 0));
        assert!(entry.seeding_limit_reached(limits(0.0, 0), 0), "limite propre sans limite générale");
    }

    #[test]
    fn tags_are_cleaned() {
        let tags = |list: &[&str]| clean_tags(&list.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>());
        assert_eq!(tags(&["  À   voir ", "", "à voir", "4K\n"]).unwrap(), ["À voir", "4K"]);
        assert!(tags(&["x".repeat(31).as_str()]).is_err());
        let many: Vec<String> = (0..11).map(|n| n.to_string()).collect();
        assert!(clean_tags(&many).is_err());
    }
}

#[cfg(test)]
mod dest_tests {
    use super::{Delivery, Dest, SendOptions, UploadHost};

    #[test]
    fn unknown_destinations_fall_back_to_the_pc() {
        let parse = |text: &str| serde_json::from_str::<Dest>(text).unwrap();
        assert_eq!(parse("\"storageTo\""), Dest::StorageTo);
        assert_eq!(parse("\"local\""), Dest::Local);
        assert_eq!(parse("\"inconnue\""), Dest::Local, "destination inconnue : aucun envoi");
        assert_eq!(serde_json::to_string(&Dest::StorageTo).unwrap(), "\"storageTo\"");
    }

    #[test]
    fn unknown_upload_hosts_fall_back_to_storage_to() {
        let parse = |text: &str| serde_json::from_str::<UploadHost>(text).unwrap();
        assert_eq!(parse("\"gofile\""), UploadHost::Gofile);
        assert_eq!(parse("\"vikingfile\""), UploadHost::Vikingfile);
        assert_eq!(parse("\"inconnu\""), UploadHost::StorageTo);
        assert_eq!(serde_json::to_string(&UploadHost::Vikingfile).unwrap(), "\"vikingfile\"");
        // envoi enregistré avant le choix du service : storage.to, supprimable
        let old: Delivery =
            serde_json::from_str(r#"{"state":"done","sentBytes":1,"totalBytes":1,"links":[],"expiresAt":null}"#)
                .unwrap();
        assert_eq!(old.host, UploadHost::StorageTo);
        assert!(old.deletable);
        let options: SendOptions =
            serde_json::from_str(r#"{"expiryDays":3,"maxDownloads":0,"deleteLocal":false}"#).unwrap();
        assert_eq!(options.host, UploadHost::StorageTo);
    }
}

#[cfg(test)]
mod salvage_tests {
    use super::StoreData;

    /// jobs.json abîmé (bac à sable : dossier temporaire dédié) : seuls les éléments illisibles
    /// sont perdus, une copie du fichier est gardée.
    #[test]
    fn one_damaged_download_does_not_lose_the_whole_list() {
        let dir = std::env::temp_dir().join(format!("pocket-torrent-sandbox-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("jobs.json");
        let good_direct = |id: &str| {
            serde_json::json!({
                "id": id, "link": "https://exemple.org/a.iso", "limitKbps": 0, "name": null, "totalBytes": 0,
                "receivedBytes": 0, "folder": "C:\\x", "partPath": null, "finalPath": null,
            })
        };
        let json = serde_json::json!({
            "torrents": { "aaaa": {}, "bbbb": 42, "cccc": {} },
            "directs": [good_direct("d1"), { "id": [1, 2] }, good_direct("d3")],
            "totals": { "downloaded": 5, "uploaded": "beaucoup", "since": 1 },
        });
        std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();

        let data = StoreData::load(&path);
        assert_eq!(data.torrents.keys().collect::<Vec<_>>(), ["aaaa", "cccc"]);
        assert_eq!(data.directs.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["d1", "d3"]);
        assert_eq!((data.totals.downloaded, data.totals.uploaded, data.totals.since), (5, 0, 1));
        assert!(dir.join("jobs.json.illisible").exists());

        for bytes in [&b"{\"torrents\": {\"aa"[..], &[0xff, 0x00], b"[]", b""] {
            std::fs::write(&path, bytes).unwrap();
            let _ = StoreData::load(&path);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod write_tests {
    #[test]
    fn atomic_write_replaces_the_file_and_leaves_no_temporary() {
        let dir = std::env::temp_dir().join(format!("pocket-torrent-sandbox-{}", uuid::Uuid::new_v4().simple()));
        let path = dir.join("reglages.json");
        super::write_atomic(&path, b"{\"a\":1}").unwrap();
        super::write_atomic(&path, b"{\"a\":2}").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"a\":2}");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "aucun fichier temporaire laissé");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod scan_tests {
    use super::Scan;

    /// Forme lue par l'interface (`src/api/types.ts`, type `Scan`).
    #[test]
    fn scan_results_have_the_shape_the_interface_reads() {
        let json = |scan: &Scan| serde_json::to_string(scan).unwrap();
        assert_eq!(json(&Scan::Running), r#"{"state":"running"}"#);
        assert_eq!(json(&Scan::Clean), r#"{"state":"clean"}"#);
        assert_eq!(json(&Scan::Unavailable), r#"{"state":"unavailable"}"#);
        assert_eq!(
            json(&Scan::Threat { threats: vec!["Virus:X".into()] }),
            r#"{"state":"threat","threats":["Virus:X"]}"#
        );
    }
}
