//! Commandes appelées par l'interface React, un fichier par sujet. Chacune est une fine
//! enveloppe autour du `Manager` : la logique est dans `manager/`. Nouvelle commande : la
//! fonction dans le fichier du sujet, son nom dans `generate_handler!` (lib.rs) et son appel
//! dans `src/api/index.ts`.

use std::path::PathBuf;

use serde::Serialize;
use tauri::State;

use crate::AppState;
use crate::engine::{FileView, PeerView, Preview};
use crate::manager::{AddOptions, AddReport, Overview, SettingsInput, SettingsView};
use crate::settings::{GameModeSwitch, SeedingSettings, UploadHost};
use crate::store::{Priority, SendOptions};

mod app;
mod diagnostics;
mod feeds;
mod jobs;
mod network;
mod settings;
mod transfer;

pub use app::*;
pub use diagnostics::*;
pub use feeds::*;
pub use jobs::*;
pub use network::*;
pub use settings::*;
pub use transfer::*;

type CommandResult<T> = Result<T, String>;

fn message(err: anyhow::Error) -> String {
    format!("{err:#}")
}

/// Fichier d'export choisi dans la fenêtre « Enregistrer » : seulement les extensions prévues
/// (défense en profondeur : même un script injecté dans l'interface ne pourrait pas déposer un
/// `.bat` ou un `.lnk` dans le dossier Démarrage). Sans extension, la première est ajoutée.
fn export_path(path: PathBuf, allowed: &[&str]) -> CommandResult<PathBuf> {
    match path.extension().and_then(|e| e.to_str()) {
        None => Ok(path.with_extension(allowed[0])),
        Some(ext) if allowed.iter().any(|a| a.eq_ignore_ascii_case(ext)) => Ok(path),
        Some(ext) => Err(format!("extension .{ext} refusée pour un export ({})", allowed.join(", "))),
    }
}

async fn blocking<T: Send + 'static>(job: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> CommandResult<T> {
    tauri::async_runtime::spawn_blocking(job).await.map_err(|e| e.to_string())?.map_err(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_only_write_expected_file_types() {
        let check = |p: &str| export_path(PathBuf::from(p), &["log", "txt"]);
        assert_eq!(check(r"C:\x\journal.log").unwrap(), PathBuf::from(r"C:\x\journal.log"));
        assert_eq!(check(r"C:\x\journal.TXT").unwrap(), PathBuf::from(r"C:\x\journal.TXT"));
        assert_eq!(check(r"C:\x\journal").unwrap(), PathBuf::from(r"C:\x\journal.log"));
        for hostile in [
            r"C:\Users\a\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup\x.bat",
            r"C:\x\raccourci.lnk",
            r"C:\x\journal.log.exe",
            r"C:\x\a.ps1",
        ] {
            assert!(check(hostile).is_err(), "{hostile}");
        }
    }
}
