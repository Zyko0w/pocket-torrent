//! Aides au registre de l'utilisateur (HKCU), communes au démarrage avec Windows et aux
//! associations de fichiers. Windows seulement.

use std::path::Path;

use winreg::RegKey;
use winreg::enums::HKEY_CURRENT_USER;

pub fn hkcu() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

/// Commande qui lance l'exe avec un argument (« "C:\…\pocket-torrent.exe" "%1" »).
pub fn our_command(exe: &Path, arg: &str) -> String {
    format!("\"{}\" {arg}", exe.display())
}

pub fn our_icon(exe: &Path) -> String {
    format!("{},0", exe.display())
}

/// Commande posée par une version précédente de l'appli : même exe, dossier éventuellement
/// différent (mise à jour qui change le dossier d'installation).
pub fn is_ours(command: &str, exe: &Path) -> bool {
    let exe_name = exe.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    command.to_lowercase().contains(&format!("\\{exe_name}\""))
}
