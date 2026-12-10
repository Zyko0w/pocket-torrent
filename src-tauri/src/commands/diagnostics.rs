//! Diagnostic : mesures de performance, journal, statistiques de trafic.

use super::*;

#[tauri::command]
pub async fn traffic_stats(state: State<'_, AppState>) -> CommandResult<crate::manager::TrafficStats> {
    Ok(state.manager.traffic_stats())
}

#[tauri::command]
pub async fn reset_traffic_stats(state: State<'_, AppState>) -> CommandResult<crate::manager::TrafficStats> {
    Ok(state.manager.reset_traffic_stats())
}

// ------------------------------------------------------------ performance (§2.2)

#[tauri::command]
pub async fn performance_snapshot(state: State<'_, AppState>) -> CommandResult<crate::perf::Snapshot> {
    Ok(state.manager.performance_snapshot().await)
}

#[tauri::command]
pub async fn export_performance_snapshot(state: State<'_, AppState>, path: PathBuf) -> CommandResult<()> {
    let path = export_path(path, &["json"])?;
    let snapshot = state.manager.performance_snapshot().await;
    let text = serde_json::to_vec_pretty(&snapshot).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("écriture impossible : {e}"))
}

// ------------------------------------------------------------------------- journal (§5)

#[tauri::command]
pub async fn read_log(state: State<'_, AppState>, max_lines: usize) -> CommandResult<String> {
    state.manager.log_tail(max_lines).map_err(message)
}

#[tauri::command]
pub async fn export_log(state: State<'_, AppState>, path: PathBuf) -> CommandResult<()> {
    state.manager.export_log(&export_path(path, &["log", "txt"])?).map_err(message)
}

#[tauri::command]
pub async fn open_log_folder(state: State<'_, AppState>) -> CommandResult<()> {
    state.manager.open_log_folder().map_err(message)
}
