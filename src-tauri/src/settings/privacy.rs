//! Confidentialité : chiffrement entre pairs, liste de blocage, extensions signalées.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EncryptionLevel {
    /// Connexions en clair.
    Off,
    /// Chiffre quand le pair le permet.
    Prefer,
    /// Refuse les pairs qui ne chiffrent pas : le trafic entre pairs n'est jamais reconnaissable.
    #[default]
    Require,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct PrivacySettings {
    pub encryption: EncryptionLevel,
    /// Désactive ce qui reste reconnaissable malgré le chiffrement : DHT, découverte locale,
    /// trackers HTTP et UDP (seuls les trackers HTTPS restent).
    pub hide_announces: bool,
    /// Mode confidentialité renforcée (§9.6) : en plus de `hide_announces`, coupe l'UPnP,
    /// masque l'identifiant et la version du client auprès des pairs, et ne leur révèle pas
    /// l'IP qu'on leur voit (BEP 10 `yourip`) et ne cherche pas de mise à jour au démarrage.
    /// Aucune télémétrie n'existe de toute façon dans Pocket Torrent.
    pub hardened_mode: bool,
}

/// Liste de blocage d'IP (§9.7) : chemin d'un fichier local ou URL http(s) au format P2P
/// (« nom:début-fin » par ligne, gzip accepté). Efficacité faible en pratique — les IP
/// surveillées changent souvent — mais gardée à la demande du plan, avec l'avertissement en
/// interface : ce n'est pas une vraie protection.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct BlocklistSettings {
    pub enabled: bool,
    /// Chemin local ou URL http(s)/file. Rechargée à chaque démarrage du moteur (§7.3 :
    /// mise à jour automatique) — pas de vérification périodique en tâche de fond.
    pub source: String,
}

/// Extensions dangereuses recommandées par défaut (voir §15.3 du plan d'upgrade) :
/// exécutables et raccourcis qu'un torrent peut faire passer pour un média.
fn default_excluded_extensions() -> Vec<String> {
    [".exe", ".scr", ".lnk", ".bat", ".cmd", ".vbs", ".msi", ".ps1", ".js", ".jar", ".com", ".pif"]
        .iter()
        .map(|s| (*s).to_owned())
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct SecuritySettings {
    /// Extensions signalées avant le téléchargement (avec le point, ex. « .exe »).
    /// Ces fichiers sont décochés par défaut à l'ajout d'un torrent, sans être bloqués :
    /// l'utilisateur garde la main s'il les veut vraiment.
    pub excluded_extensions: Vec<String>,
}

impl Default for SecuritySettings {
    fn default() -> Self {
        Self { excluded_extensions: default_excluded_extensions() }
    }
}

impl SecuritySettings {
    pub(super) fn normalize(&mut self) -> Result<(), String> {
        self.excluded_extensions = self.excluded_extensions.iter().map(|e| e.trim().to_lowercase()).collect();
        let mut extensions = HashSet::new();
        self.excluded_extensions.retain(|ext| !ext.is_empty() && extensions.insert(ext.clone()));
        if self.excluded_extensions.len() > 60
            || self
                .excluded_extensions
                .iter()
                .any(|e| e.len() > 20 || !e.starts_with('.') || !e[1..].chars().all(|c| c.is_ascii_alphanumeric()))
        {
            return Err("Extensions signalées : un point suivi de lettres/chiffres (ex. « .exe »), 60 maximum.".into());
        }
        Ok(())
    }
}

impl BlocklistSettings {
    pub(super) fn normalize(&mut self) -> Result<(), String> {
        self.source = self.source.trim().to_owned();
        if self.enabled && self.source.is_empty() {
            return Err("Liste de blocage : indique un fichier ou une adresse http(s).".into());
        }
        if self.source.chars().count() > 2000 {
            return Err("Liste de blocage : adresse trop longue.".into());
        }
        Ok(())
    }
}
