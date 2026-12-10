//! Réglages, mode jeu, question des liens magnet, boutons « Tester ».

use super::*;

#[tauri::command]
pub async fn set_game_mode(state: State<'_, AppState>, mode: GameModeSwitch) -> CommandResult<()> {
    state.manager.set_game_mode(mode).await.map_err(message)
}

// ---------------------------------------------------------------- réglages

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> CommandResult<SettingsView> {
    Ok(state.manager.settings_view())
}

#[tauri::command]
pub async fn save_settings(state: State<'_, AppState>, input: SettingsInput) -> CommandResult<SettingsView> {
    state.manager.save_settings(input).await.map_err(message)
}

/// Premier lancement : faut-il demander si Pocket Torrent doit ouvrir les liens magnet ?
#[tauri::command]
pub async fn should_ask_link_handler(state: State<'_, AppState>) -> CommandResult<bool> {
    Ok(state.manager.should_ask_link_handler())
}

#[tauri::command]
/// `false` : mode dev, réponse ignorée (voir `Manager::answer_link_handler`).
pub async fn answer_link_handler(state: State<'_, AppState>, enable: bool) -> CommandResult<bool> {
    state.manager.answer_link_handler(enable).map_err(message)
}

#[tauri::command]
pub async fn test_notification(state: State<'_, AppState>) -> CommandResult<()> {
    state.manager.test_notification().await.map_err(message)
}

// ------------------------------------------------------------ tunnel intégré

/// Exécute une opération bloquante (canal nommé, autorisation administrateur) hors du fil principal.
#[tauri::command]
pub async fn test_defender() -> CommandResult<String> {
    blocking(|| {
        crate::antivirus::self_test()
            .map(|took| format!("Microsoft Defender répond : fichier de test analysé en {:.1} s.", took.as_secs_f64()))
    })
    .await
}

#[tauri::command]
pub async fn test_upload_host(state: State<'_, AppState>, host: UploadHost) -> CommandResult<String> {
    state.manager.test_upload_host(host).await.map_err(message)
}
