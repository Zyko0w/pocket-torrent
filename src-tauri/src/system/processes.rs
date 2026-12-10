//! Programmes lancés (mode jeu automatique).

use std::collections::HashSet;

pub struct ProcessWatcher {
    /// `None` si Windows refuse la lecture des programmes : liste vide, le mode jeu automatique
    /// ne se déclenche pas, mais l'appli continue.
    system: Option<sysinfo::System>,
}

impl ProcessWatcher {
    pub fn new() -> Self {
        let system = sysinfo::System::new()
            .inspect_err(|err| tracing::warn!("liste des programmes illisible, mode jeu automatique inactif : {err}"))
            .ok();
        Self { system }
    }

    /// Noms des programmes lancés, en minuscules (ex. « cs2.exe »).
    pub fn running(&mut self) -> HashSet<String> {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate};
        let Some(system) = self.system.as_mut() else { return HashSet::new() };
        // seulement la liste des processus : pas de mesure CPU/mémoire, pour rester léger pendant les jeux
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        system.processes().values().map(|p| p.name().to_string_lossy().to_lowercase()).collect()
    }
}

pub fn normalize_exe(name: &str) -> String {
    let name = name.trim().to_lowercase();
    if name.ends_with(".exe") { name } else { format!("{name}.exe") }
}

#[cfg(test)]
mod tests {
    /// Mode jeu automatique : le programme en cours (ce test) doit apparaître dans la liste,
    /// sous le nom normalisé comparé aux jeux choisis dans les réglages.
    #[test]
    fn running_programs_include_this_one() {
        let exe = std::env::current_exe().unwrap();
        let name = super::normalize_exe(&exe.file_name().unwrap().to_string_lossy());
        assert!(super::ProcessWatcher::new().running().contains(&name), "{name} absent de la liste");
    }
}
