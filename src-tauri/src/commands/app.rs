//! Application : page du projet, presse-papiers, arrêt du PC, préparation d'une mise à jour.

use super::*;

/// Page GitHub de Pocket Torrent (versions publiées), seule adresse que l'interface peut ouvrir.
pub const PROJECT_PAGE: &str = "https://github.com/Zyko0w/pocket-torrent-releases";

/// Ouvre la page du projet dans le navigateur. Pas d'adresse fournie par la page : rien d'autre
/// ne peut être lancé par ce biais.
#[tauri::command]
pub async fn open_project_page() -> CommandResult<()> {
    crate::system::open_with_default(std::path::Path::new(PROJECT_PAGE)).map_err(message)
}

#[tauri::command]
pub async fn copy_text(text: String) -> CommandResult<()> {
    crate::system::copy_text(&text).map_err(message)
}

#[tauri::command]
pub async fn set_shutdown_when_done(state: State<'_, AppState>, enabled: bool) -> CommandResult<()> {
    state.manager.set_shutdown_when_done(enabled).map_err(message)
}

#[tauri::command]
pub async fn cancel_shutdown(state: State<'_, AppState>) -> CommandResult<()> {
    state.manager.cancel_shutdown().map_err(message)
}

/// Avant l'installeur de mise à jour, qui ferme l'appli sans passer par « Quitter ».
#[tauri::command]
pub async fn prepare_for_update(state: State<'_, AppState>) -> CommandResult<()> {
    state.manager.shutdown().await;
    Ok(())
}
