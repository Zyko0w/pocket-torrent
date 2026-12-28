//! Ce que l'interface reçoit (liste, réglages) et envoie (options d'ajout, réglages modifiés) :
//! le contrat entre le cœur et React, sérialisé en camelCase. Changer un champ ici, c'est le
//! changer aussi dans `src/api/types.ts`.

use super::*;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobView {
    pub id: String,
    /// torrent | http
    pub kind: &'static str,
    pub name: Option<String>,
    pub link: Option<String>,
    /// metadata | checking | connecting | queued | downloading | paused | seeding | uploading | done | error
    pub status: &'static str,
    pub hold: Option<Hold>,
    pub error: Option<String>,
    pub warning: Option<String>,
    pub progress_bytes: u64,
    pub wanted_bytes: u64,
    pub uploaded_bytes: u64,
    pub down_speed: u64,
    pub up_speed: u64,
    pub eta_secs: Option<u64>,
    pub peers_live: u32,
    pub file_count: usize,
    pub selected_files: usize,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub priority: Priority,
    pub dest: Dest,
    pub queue_position: Option<usize>,
    pub added_at: u64,
    pub finished_at: Option<u64>,
    pub delivery: Option<Delivery>,
    pub limit_kbps: u32,
    /// Limites de partage propres à ce torrent (`None` : celles des réglages).
    pub seeding: Option<SeedingSettings>,
    pub sequential: bool,
    pub super_seeding: bool,
    /// Le torrent est dans le moteur : fichiers et pairs consultables.
    pub in_engine: bool,
    /// Fichier .torrent local d'origine, s'il existe encore (proposé à la suppression).
    pub source_file: Option<String>,
    /// Recherche des infos d'un magnet : secondes écoulées et pairs trouvés jusqu'ici.
    pub search_secs: Option<u64>,
    pub peers_found: Option<usize>,
    /// Analyse Microsoft Defender du téléchargement terminé.
    pub scan: Option<Scan>,
    /// Torrent créé dans Pocket Torrent : ses fichiers (les originaux) ne sont jamais effacés.
    pub created: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    pub active: bool,
    pub process: Option<String>,
    pub mode: GameModeSwitch,
    pub action: GameAction,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryView {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub jobs: Vec<JobView>,
    pub down_speed: u64,
    pub up_speed: u64,
    pub game: GameView,
    pub categories: Vec<CategoryView>,
    pub vpn: VpnView,
    pub power: PowerView,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AddOptions {
    pub category: Option<String>,
    pub priority: Priority,
    pub dest: Dest,
    pub limit_kbps: u32,
    pub only_files: Option<Vec<usize>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddReport {
    pub added: usize,
    pub failed: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SecretsSet {
    pub storage_to_token: bool,
    pub gofile_token: bool,
    pub vikingfile_user: bool,
    /// Hébergeurs personnalisés qui ont des en-têtes enregistrés (identifiants).
    pub custom_host_headers: Vec<String>,
    pub proxy_password: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub settings: Settings,
    pub secrets: SecretsSet,
    pub start_with_windows: bool,
    pub magnet_handler: bool,
    pub listen_port: Option<u16>,
    /// Port ouvert sur la box (UPnP) quand il diffère du port d'écoute.
    pub external_port: Option<u16>,
    /// Microsoft Defender (`MpCmdRun.exe`) trouvé sur ce PC, pour l'analyse optionnelle (§10.4).
    pub defender_available: bool,
    /// Réglages d'origine, pour les boutons « valeurs par défaut » de chaque section.
    pub defaults: Settings,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SecretsInput {
    /// `None` : inchangé ; chaîne vide : effacer.
    pub storage_to_token: Option<String>,
    pub gofile_token: Option<String>,
    pub vikingfile_user: Option<String>,
    /// En-têtes modifiés, par identifiant d'hébergeur personnalisé (chaîne vide : effacer).
    pub custom_host_headers: std::collections::HashMap<String, String>,
    pub proxy_password: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsInput {
    pub settings: Settings,
    #[serde(default)]
    pub secrets: SecretsInput,
    pub start_with_windows: bool,
    pub magnet_handler: bool,
}
