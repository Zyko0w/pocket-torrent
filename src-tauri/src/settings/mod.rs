//! Réglages de l'application, enregistrés en JSON dans le dossier de configuration.
//! Les secrets (jetons storage.to, WireGuard) n'y sont pas : voir `secrets.rs`.
//!
//! Un fichier par domaine (`categories`, `transfer`, `privacy`, `vpn`, `feeds`, `upload`) :
//! ses types, leurs valeurs par défaut et leur vérification (`normalize`). Pour un nouveau
//! réglage : son champ dans le domaine concerné, sa vérification dans le `normalize` du domaine,
//! et un cas dans `normalize_tests` (ici) s'il peut être refusé.

mod categories;
mod feeds;
mod privacy;
mod transfer;
mod upload;
mod vpn;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use categories::Category;
pub use feeds::{RssFeed, RssSettings};
pub use privacy::{BlocklistSettings, EncryptionLevel, PrivacySettings, SecuritySettings};
pub use transfer::{
    GameAction, GameModeSettings, GameModeSwitch, QueueSettings, ScheduleSettings, SeedingSettings, SpeedLimits,
};
pub use upload::{CustomHost, CustomMethod, MAX_DOWNLOADS, StorageToSettings, UploadHost};
pub use vpn::{VpnMode, VpnSettings};
// ailleurs, seulement dans des tests (faux hébergeur, choix de la carte du tunnel)
#[cfg(test)]
pub use upload::FormField;
#[cfg(test)]
pub use vpn::WIREGUARD_ADAPTER;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Dossier où arrivent les téléchargements sans catégorie.
    pub download_dir: PathBuf,
    /// Dossier des téléchargements en cours (vide : désactivé). Les fichiers y restent jusqu'à
    /// la fin, puis sont déplacés vers le dossier de téléchargement ou de la catégorie.
    pub incomplete_dir: PathBuf,
    pub categories: Vec<Category>,
    pub limits: SpeedLimits,
    pub queue: QueueSettings,
    pub schedule: ScheduleSettings,
    pub game_mode: GameModeSettings,
    pub notifications: NotificationSettings,
    /// Port d'écoute des torrents, 0 = automatique.
    pub torrent_port: u16,
    /// µTP (BEP 29), en plus du TCP : plus de pairs joignables derrière un NAT strict,
    /// mais le module µTP de librqbit est encore jeune (désactivé par défaut).
    pub utp_enabled: bool,
    /// Pairs connectés en même temps, par torrent ; 0 = illimité (§4.3).
    pub max_peers_per_torrent: u32,
    /// Places d'envoi par torrent (choking, §4.2) : les pairs qui nous envoient le plus sont
    /// servis en priorité, plus une place tournante. 0 = tous les pairs servis en même temps.
    pub upload_slots: u32,
    /// Espace à laisser libre sur le disque, en Mo.
    pub disk_margin_mb: u64,
    /// Continuer à partager un torrent une fois téléchargé.
    pub seed_when_done: bool,
    pub seeding: SeedingSettings,
    /// Fermer la fenêtre la cache (l'icône reste dans la zone de notification).
    pub close_to_tray: bool,
    /// Empêche la mise en veille de Windows pendant qu'un transfert est actif.
    pub prevent_sleep: bool,
    /// Analyse chaque téléchargement terminé avec Microsoft Defender (§10.4). Rapport
    /// seulement : ne supprime ni ne met jamais en quarantaine automatiquement.
    pub scan_downloads: bool,
    /// Marque les fichiers téléchargés comme venus d'Internet (voir `origin`), pour que Windows
    /// les vérifie à l'ouverture.
    pub mark_downloads: bool,
    /// Cherche une nouvelle version au démarrage (GitHub Releases) et la propose, sans
    /// jamais l'installer d'office. Seule connexion de l'appli qui ne concerne pas un transfert.
    pub check_updates: bool,
    /// Propose d'ajouter un lien magnet copié ailleurs, au retour sur la fenêtre (le presse-papiers
    /// n'est lu qu'à ce moment-là, et seul un lien magnet en est retenu).
    pub offer_clipboard_magnets: bool,
    /// Question « ouvrir les liens magnet avec Pocket Torrent ? » déjà posée (premier lancement) :
    /// elle ne revient plus, le choix se change ensuite dans les réglages.
    pub link_handler_asked: bool,
    /// Ancien programme associé aux liens magnet, remis en place si on désactive le nôtre.
    pub magnet_previous: Option<String>,
    /// Ancien programme associé aux fichiers .torrent, remis en place si on désactive le nôtre.
    pub torrent_previous: Option<String>,
    pub storage_to: StorageToSettings,
    pub rss: RssSettings,
    pub vpn: VpnSettings,
    pub privacy: PrivacySettings,
    pub security: SecuritySettings,
    pub blocklist: BlocklistSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationSettings {
    pub done: bool,
    pub error: bool,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self { done: true, error: true }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            incomplete_dir: PathBuf::new(),
            categories: Vec::new(),
            limits: SpeedLimits::default(),
            queue: QueueSettings::default(),
            schedule: ScheduleSettings::default(),
            game_mode: GameModeSettings::default(),
            notifications: NotificationSettings::default(),
            torrent_port: 0,
            utp_enabled: false,
            max_peers_per_torrent: 0,
            upload_slots: 8,
            disk_margin_mb: 1024,
            seed_when_done: false,
            seeding: SeedingSettings::default(),
            close_to_tray: true,
            prevent_sleep: true,
            scan_downloads: false,
            mark_downloads: true,
            check_updates: true,
            link_handler_asked: false,
            offer_clipboard_magnets: true,
            magnet_previous: None,
            torrent_previous: None,
            storage_to: StorageToSettings::default(),
            rss: RssSettings::default(),
            vpn: VpnSettings::default(),
            privacy: PrivacySettings::default(),
            security: SecuritySettings::default(),
            blocklist: BlocklistSettings::default(),
        }
    }
}

fn default_download_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Downloads")
        .join("Torrents")
}

const MAX_KBPS: u32 = 4_000_000; // ~4 Go/s, au-delà une limite n'a pas de sens

/// Chemin complet exigé (« D:\Téléchargements »), pas relatif ni vide.
fn require_absolute(path: &Path, label: &str) -> Result<(), String> {
    if path.as_os_str().is_empty() || !path.is_absolute() {
        return Err(format!("{label} : chemin complet attendu (ex. D:\\Téléchargements)."));
    }
    Ok(())
}

impl Settings {
    /// Fichier illisible (coupure de courant, valeur d'une autre version) : une copie
    /// « settings.json.illisible » est gardée et chaque réglage valide est repris un par un.
    /// Avant, un seul champ abîmé remettait tout par défaut, VPN obligatoire compris : les
    /// torrents repartaient sans protection.
    pub fn load(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else { return Self::default() };
        serde_json::from_slice(&bytes).unwrap_or_else(|err| {
            tracing::error!(
                "settings.json illisible ({err}) : réglages valides repris, copie dans settings.json.illisible"
            );
            let _ = std::fs::copy(path, path.with_extension("json.illisible"));
            crate::store::salvage(&bytes)
        })
    }

    /// Écriture sûre (fichier temporaire mis sur le disque puis renommé) : une coupure de courant
    /// ne laisse jamais un fichier de réglages vide.
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        crate::store::write_atomic(path, &serde_json::to_vec_pretty(self)?)
    }

    pub fn category(&self, id: Option<&str>) -> Option<&Category> {
        let id = id?;
        self.categories.iter().find(|c| c.id == id)
    }

    /// Dossier de destination d'un téléchargement selon sa catégorie.
    pub fn folder_for(&self, category: Option<&str>) -> PathBuf {
        self.category(category).map_or_else(|| self.download_dir.clone(), |c| c.folder.clone())
    }

    /// Tous les dossiers où l'application range des fichiers (garde-fou des suppressions).
    pub fn download_roots(&self) -> Vec<PathBuf> {
        std::iter::once(self.download_dir.clone())
            .chain(self.categories.iter().map(|c| c.folder.clone()))
            .chain(self.incomplete_dir().map(Path::to_path_buf))
            .collect()
    }

    /// Dossier des téléchargements en cours, s'il est choisi.
    pub fn incomplete_dir(&self) -> Option<&Path> {
        (!self.incomplete_dir.as_os_str().is_empty()).then_some(self.incomplete_dir.as_path())
    }

    /// Nettoie les valeurs saisies puis les vérifie. Renvoie un message en français en cas d'erreur.
    /// Les domaines sont vérifiés dans cet ordre (le premier refus est celui affiché).
    pub fn normalize(&mut self) -> Result<(), String> {
        require_absolute(&self.download_dir, "Dossier de téléchargement")?;
        self.incomplete_dir = PathBuf::from(self.incomplete_dir.to_string_lossy().trim());
        categories::normalize(&mut self.categories)?;
        self.check_speeds()?;
        self.game_mode.normalize()?;
        self.check_engine_limits()?;
        let categories: Vec<String> = self.categories.iter().map(|c| c.id.clone()).collect();
        self.rss.normalize(&categories)?;
        self.check_incomplete_dir()?;
        self.storage_to.normalize()?;
        self.vpn.normalize()?;
        self.security.normalize()?;
        self.schedule.normalize()?;
        self.blocklist.normalize()?;
        Ok(())
    }

    /// Limites de vitesse (normales, mode jeu, planifiées, seuil de lenteur) et file d'attente.
    fn check_speeds(&self) -> Result<(), String> {
        for (value, label) in [
            (self.limits.down_kbps, "Réception max"),
            (self.limits.up_kbps, "Envoi max"),
            (self.game_mode.down_kbps, "Réception en mode jeu"),
            (self.game_mode.up_kbps, "Envoi en mode jeu"),
            (self.queue.slow_threshold_kbps, "Seuil de vitesse lente"),
            (self.schedule.down_kbps, "Réception planifiée"),
            (self.schedule.up_kbps, "Envoi planifié"),
        ] {
            if value > MAX_KBPS {
                return Err(format!("{label} : {MAX_KBPS} Ko/s maximum."));
            }
        }
        if self.queue.max_active > 50 {
            return Err("Téléchargements simultanés : 50 maximum (0 = illimité).".into());
        }
        Ok(())
    }

    /// Port, marge disque, pairs et places d'envoi par torrent.
    fn check_engine_limits(&self) -> Result<(), String> {
        if self.torrent_port != 0 && self.torrent_port < 1024 {
            return Err("Port des torrents : 0 (automatique) ou un port entre 1024 et 65535.".into());
        }
        if self.disk_margin_mb > 1_000_000 {
            return Err("Marge d'espace disque : 1 000 000 Mo maximum.".into());
        }
        if self.max_peers_per_torrent > 10_000 {
            return Err("Pairs par torrent : 10 000 maximum (0 = illimité).".into());
        }
        if self.upload_slots > 500 {
            return Err("Places d'envoi par torrent : 500 maximum (0 = tous les pairs).".into());
        }
        Ok(())
    }

    /// Dossier des téléchargements en cours : absolu, et différent des dossiers finaux.
    fn check_incomplete_dir(&self) -> Result<(), String> {
        if let Some(dir) = self.incomplete_dir().map(Path::to_path_buf) {
            require_absolute(&dir, "Dossier des téléchargements en cours")?;
            let same = |other: &Path| {
                let norm = |p: &Path| p.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
                norm(&dir) == norm(other)
            };
            if same(&self.download_dir) || self.categories.iter().any(|c| same(&c.folder)) {
                return Err(
                    "Dossier des téléchargements en cours : choisis un autre dossier que celui des téléchargements terminés."
                        .into(),
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
