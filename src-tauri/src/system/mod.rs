//! Intégration Windows, un fichier par sujet : espace disque, programmes lancés, alimentation
//! (arrêt, veille, fin de session), Explorateur, presse-papiers, démarrage avec Windows et
//! association des liens magnet / fichiers .torrent.
//!
//! Chaque sujet suit le même modèle : la fonction publique, puis `mod imp` pour Windows et un
//! `mod imp` de secours pour les autres systèmes (l'appli ne vise que Windows ; le secours
//! garde le reste du code compilable et testable ailleurs).

mod associations;
mod clipboard;
mod disk;
mod power;
mod processes;
#[cfg(windows)]
mod registry;
mod shell;
mod startup;

use std::path::PathBuf;

use anyhow::Context;

pub use associations::{link_handler_enabled, set_link_handler};
pub use clipboard::{copy_text, read_clipboard_text};
pub use disk::free_space;
pub use power::{cancel_shutdown, on_session_end, prevent_sleep, schedule_shutdown};
pub use processes::{ProcessWatcher, normalize_exe};
pub use shell::{open_with_default, reveal};
pub use startup::{set_start_with_windows, start_with_windows_enabled};

/// Argument passé au lancement automatique : l'application démarre cachée dans la zone de notification.
pub const HIDDEN_ARG: &str = "--cache";

/// Après une mise à jour qui change le dossier d'installation : le démarrage avec Windows et
/// les liens magnet / .torrent, s'ils étaient activés, sont remis sur l'exe actuel. Rien n'est
/// activé qui ne l'était pas. Pas en version de développement : l'exe de développement
/// prendrait la place de l'application installée.
pub fn refresh_registration() -> anyhow::Result<()> {
    if cfg!(debug_assertions) {
        return Ok(());
    }
    startup::refresh()?;
    associations::refresh()
}

/// Chemin complet d'un outil de Windows : lancé par son seul nom, il serait d'abord cherché
/// dans le dossier de l'application (modifiable par l'utilisateur), avant System32.
pub fn system32(exe: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    root.join("System32").join(exe)
}

/// Outil en ligne de commande lancé sans fenêtre : l'application n'a pas de console
/// (`windows_subsystem = "windows"`), Windows en ouvrirait donc une à chaque lancement.
pub fn hidden_command(exe: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut command = std::process::Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg_attr(not(windows), allow(dead_code))]
fn current_exe() -> anyhow::Result<PathBuf> {
    std::env::current_exe().context("chemin du programme introuvable")
}
