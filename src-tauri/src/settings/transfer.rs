//! Transferts : limites de vitesse, file d'attente, planificateur, mode jeu, partage.

use serde::{Deserialize, Serialize};

/// Limites de vitesse en Ko/s, 0 = illimitée.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct SpeedLimits {
    pub down_kbps: u32,
    pub up_kbps: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QueueSettings {
    /// Téléchargements actifs en même temps, 0 = illimité.
    pub max_active: u32,
    /// Un téléchargement quasi à l'arrêt ne compte pas dans cette limite, pour ne pas
    /// bloquer la file avec un torrent sans pair.
    pub ignore_slow: bool,
    /// Vitesse (réception + envoi) en dessous de laquelle un téléchargement est « lent ».
    pub slow_threshold_kbps: u32,
}

impl Default for QueueSettings {
    fn default() -> Self {
        Self { max_active: 3, ignore_slow: false, slow_threshold_kbps: 10 }
    }
}

/// Planificateur de limites (§5) : applique `down_kbps`/`up_kbps` pendant une plage horaire,
/// les jours cochés ; les limites normales (`Settings::limits`) s'appliquent en dehors.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ScheduleSettings {
    pub enabled: bool,
    /// Minutes depuis minuit, heure locale (0-1439).
    pub start_minutes: u16,
    pub end_minutes: u16,
    /// Jours où le planificateur s'applique : dimanche = 0 … samedi = 6.
    pub days: Vec<u8>,
    pub down_kbps: u32,
    pub up_kbps: u32,
}

impl Default for ScheduleSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            start_minutes: 0,
            end_minutes: 8 * 60,
            days: (0..=6).collect(),
            down_kbps: 0,
            up_kbps: 0,
        }
    }
}

impl ScheduleSettings {
    /// Vrai si l'heure locale actuelle tombe dans la plage programmée (gère le passage de minuit).
    pub fn active_now(&self) -> bool {
        use chrono::{Datelike, Timelike};
        let now = chrono::Local::now();
        let minutes = u16::try_from(now.hour() * 60 + now.minute()).unwrap_or(0);
        self.active_at(now.weekday().num_days_from_sunday() as u8, minutes)
    }

    /// `weekday` : dimanche = 0. Une plage qui passe minuit (23 h → 7 h) compte pour le jour où
    /// elle commence : samedi 1 h relève du vendredi. Début = fin : toute la journée.
    pub fn active_at(&self, weekday: u8, minutes: u16) -> bool {
        if !self.enabled {
            return false;
        }
        let day = |d: u8| self.days.contains(&d);
        let (start, end) = (self.start_minutes, self.end_minutes);
        if start == end {
            day(weekday)
        } else if start < end {
            day(weekday) && minutes >= start && minutes < end
        } else if minutes >= start {
            day(weekday)
        } else {
            minutes < end && day((weekday + 6) % 7)
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GameModeSwitch {
    Auto,
    On,
    Off,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GameAction {
    Limit,
    Pause,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameModeSettings {
    pub mode: GameModeSwitch,
    /// Programmes qui activent le mode jeu (ex. cs2.exe).
    pub processes: Vec<String>,
    pub action: GameAction,
    pub down_kbps: u32,
    pub up_kbps: u32,
}

impl Default for GameModeSettings {
    fn default() -> Self {
        Self {
            mode: GameModeSwitch::Auto,
            processes: vec!["cs2.exe".into(), "RocketLeague.exe".into()],
            action: GameAction::Limit,
            down_kbps: 500,
            up_kbps: 50,
        }
    }
}

/// Limites de partage après la fin d'un téléchargement (0 = illimité) : utile sur les trackers
/// privés, qui exigent souvent un ratio ou une durée de partage minimum, mais bannissent
/// aussi ceux qui abusent de la bande passante en partageant indéfiniment.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct SeedingSettings {
    /// Ratio envoyé / reçu au-delà duquel le partage s'arrête, 0 = illimité.
    pub ratio_limit: f64,
    /// Minutes de partage après la fin du téléchargement, 0 = illimité.
    pub time_limit_minutes: u32,
}

impl ScheduleSettings {
    pub(super) fn normalize(&mut self) -> Result<(), String> {
        if self.start_minutes > 1439 || self.end_minutes > 1439 {
            return Err("Planificateur : heures entre 00:00 et 23:59.".into());
        }
        self.days.retain(|d| *d <= 6);
        self.days.sort_unstable();
        self.days.dedup();
        if self.enabled && self.days.is_empty() {
            return Err("Planificateur : coche au moins un jour.".into());
        }
        Ok(())
    }
}

impl GameModeSettings {
    /// Noms de programmes nettoyés ; seulement des caractères de nom de fichier (ex. cs2.exe).
    pub(super) fn normalize(&mut self) -> Result<(), String> {
        self.processes = self.processes.iter().map(|p| p.trim().to_owned()).filter(|p| !p.is_empty()).collect();
        if self.processes.len() > 30
            || self
                .processes
                .iter()
                .any(|p| p.chars().count() > 60 || !p.chars().all(|c| c.is_alphanumeric() || " ._()-".contains(c)))
        {
            return Err("Mode jeu : noms de programmes invalides (ex. cs2.exe), 30 maximum.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod schedule_tests {
    use super::ScheduleSettings;

    fn schedule(start: u16, end: u16, days: &[u8]) -> ScheduleSettings {
        ScheduleSettings {
            enabled: true,
            start_minutes: start,
            end_minutes: end,
            days: days.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn day_ranges_follow_the_chosen_days() {
        let s = schedule(9 * 60, 17 * 60, &[1, 2]); // lundi, mardi 9 h → 17 h
        assert!(s.active_at(1, 9 * 60));
        assert!(s.active_at(2, 16 * 60 + 59));
        assert!(!s.active_at(2, 17 * 60), "fin exclue");
        assert!(!s.active_at(3, 12 * 60), "mercredi non choisi");
        assert!(!ScheduleSettings { enabled: false, ..s }.active_at(1, 10 * 60));
    }

    /// Plage de nuit : vendredi 23 h → 7 h dure jusqu'au samedi 7 h (avant : coupée à minuit).
    #[test]
    fn night_ranges_belong_to_the_day_they_start() {
        let s = schedule(23 * 60, 7 * 60, &[5]); // vendredi
        assert!(s.active_at(5, 23 * 60 + 30));
        assert!(s.active_at(6, 60), "samedi 1 h : suite de la nuit de vendredi");
        assert!(!s.active_at(6, 7 * 60));
        assert!(!s.active_at(6, 23 * 60 + 30), "samedi soir non choisi");
        assert!(!s.active_at(5, 60), "vendredi 1 h : suite de jeudi, non choisi");
        // dimanche → lundi (passage de 0 à 6)
        assert!(schedule(22 * 60, 6 * 60, &[6]).active_at(0, 3 * 60));
    }

    #[test]
    fn equal_start_and_end_cover_the_whole_day() {
        let s = schedule(8 * 60, 8 * 60, &[0]);
        assert!(s.active_at(0, 0) && s.active_at(0, 23 * 60 + 59));
        assert!(!s.active_at(1, 12 * 60));
    }
}
