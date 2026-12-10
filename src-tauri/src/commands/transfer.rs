//! Export et import de la liste des téléchargements (changement de PC).

use super::*;

#[tauri::command]
pub async fn export_list(state: State<'_, AppState>, path: PathBuf) -> CommandResult<usize> {
    state.manager.export_list(&export_path(path, &["json"])?).map_err(message)
}

#[tauri::command]
pub async fn import_list(
    state: State<'_, AppState>,
    path: PathBuf,
    include_finished: bool,
) -> CommandResult<crate::manager::TransferReport> {
    state.manager.import_list(&path, include_finished).await.map_err(message)
}
