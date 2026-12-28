//! Téléchargements : liste, ajout, pause et reprise, suppression, fichiers, pairs, trackers.

use super::*;

#[tauri::command]
pub async fn overview(state: State<'_, AppState>) -> CommandResult<Overview> {
    Ok(state.manager.overview())
}

#[tauri::command]
pub async fn preview_torrent(state: State<'_, AppState>, link: String) -> CommandResult<Preview> {
    state.manager.preview(&link).await.map_err(message)
}

#[tauri::command]
pub async fn add_links(
    state: State<'_, AppState>,
    links: Vec<String>,
    options: AddOptions,
) -> CommandResult<AddReport> {
    state.manager.add_links(links, options).await.map_err(message)
}

#[tauri::command]
pub async fn pause_job(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.manager.pause(&id).await.map_err(message)
}

#[tauri::command]
pub async fn resume_job(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.manager.resume(&id).await.map_err(message)
}

#[tauri::command]
pub async fn send_job_online(state: State<'_, AppState>, id: String, options: SendOptions) -> CommandResult<()> {
    state.manager.send_online(&id, options).map_err(message)
}

#[tauri::command]
pub async fn start_job_now(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.manager.start_now(&id).await.map_err(message)
}

#[tauri::command]
pub async fn pause_all(state: State<'_, AppState>) -> CommandResult<usize> {
    Ok(state.manager.pause_all().await)
}

#[tauri::command]
pub async fn resume_all(state: State<'_, AppState>) -> CommandResult<usize> {
    Ok(state.manager.resume_all().await)
}

#[tauri::command]
pub async fn set_job_priority(state: State<'_, AppState>, id: String, priority: Priority) -> CommandResult<()> {
    state.manager.set_priority(&id, priority).map_err(message)
}

#[tauri::command]
pub async fn set_job_limit(state: State<'_, AppState>, id: String, limit_kbps: u32) -> CommandResult<()> {
    state.manager.set_limit(&id, limit_kbps).map_err(message)
}

#[tauri::command]
pub async fn set_job_tags(state: State<'_, AppState>, id: String, tags: Vec<String>) -> CommandResult<()> {
    state.manager.set_tags(&id, &tags).map_err(message)
}

#[tauri::command]
pub async fn set_job_seeding(
    state: State<'_, AppState>,
    id: String,
    seeding: Option<SeedingSettings>,
) -> CommandResult<()> {
    state.manager.set_seeding(&id, seeding).map_err(message)
}

#[tauri::command]
pub async fn set_job_modes(
    state: State<'_, AppState>,
    id: String,
    sequential: bool,
    super_seeding: bool,
) -> CommandResult<()> {
    state.manager.set_modes(&id, sequential, super_seeding).map_err(message)
}

#[tauri::command]
pub async fn rename_job_file(state: State<'_, AppState>, id: String, index: usize, name: String) -> CommandResult<()> {
    state.manager.rename_file(&id, index, &name).await.map_err(message)
}

#[tauri::command]
pub async fn add_job_trackers(state: State<'_, AppState>, id: String, trackers: String) -> CommandResult<()> {
    state.manager.add_trackers(&id, &trackers).await.map_err(message)
}

#[tauri::command]
pub async fn remove_job_tracker(state: State<'_, AppState>, id: String, url: String) -> CommandResult<()> {
    state.manager.remove_tracker(&id, &url).await.map_err(message)
}

#[tauri::command]
pub async fn delete_job(
    state: State<'_, AppState>,
    id: String,
    delete_files: bool,
    delete_online: bool,
    delete_source: Option<bool>,
) -> CommandResult<()> {
    state.manager.delete(&id, delete_files, delete_online, delete_source.unwrap_or(false)).await.map_err(message)
}

#[tauri::command]
pub async fn clear_finished(state: State<'_, AppState>) -> CommandResult<usize> {
    state.manager.clear_finished().await.map_err(message)
}

#[tauri::command]
pub async fn job_files(state: State<'_, AppState>, id: String) -> CommandResult<Vec<FileView>> {
    state.manager.files(&id).map_err(message)
}

#[tauri::command]
pub async fn set_job_files(state: State<'_, AppState>, id: String, files: Vec<usize>) -> CommandResult<()> {
    state.manager.set_files(&id, files).await.map_err(message)
}

#[tauri::command]
pub async fn move_file_priority(state: State<'_, AppState>, id: String, index: usize, up: bool) -> CommandResult<()> {
    state.manager.move_file_priority(&id, index, up).await.map_err(message)
}

#[tauri::command]
pub async fn recheck_job(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.manager.recheck(&id).await.map_err(message)
}

#[tauri::command]
pub async fn job_peers(state: State<'_, AppState>, id: String) -> CommandResult<Vec<PeerView>> {
    state.manager.peers(&id).map_err(message)
}

#[tauri::command]
pub async fn job_trackers(state: State<'_, AppState>, id: String) -> CommandResult<Vec<crate::engine::TrackerView>> {
    state.manager.trackers(&id).map_err(message)
}

#[tauri::command]
pub async fn job_piece_map(state: State<'_, AppState>, id: String) -> CommandResult<crate::engine::PieceMap> {
    state.manager.piece_map(&id).map_err(message)
}

#[tauri::command]
pub async fn job_magnet(state: State<'_, AppState>, id: String) -> CommandResult<String> {
    state.manager.magnet(&id).map_err(message)
}

#[tauri::command]
pub async fn open_job_folder(state: State<'_, AppState>, id: String) -> CommandResult<()> {
    state.manager.open_folder(&id).map_err(message)
}

/// Fichier .torrent déposé dans la fenêtre : contenu brut dans le corps de la requête, nom
/// (encodé pour l'URL) dans l'en-tête `x-file-name`. Renvoie le chemin où il a été rangé.
#[tauri::command]
pub async fn drop_torrent_file(state: State<'_, AppState>, request: tauri::ipc::Request<'_>) -> CommandResult<String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("contenu du fichier manquant".into());
    };
    let name = request
        .headers()
        .get("x-file-name")
        .and_then(|h| h.to_str().ok())
        .map(|n| percent_encoding::percent_decode_str(n).decode_utf8_lossy().into_owned())
        .unwrap_or_else(|| "depose.torrent".into());
    let path = state.manager.save_dropped_torrent(&name, bytes).map_err(message)?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn take_launch_links(state: State<'_, AppState>) -> CommandResult<Vec<String>> {
    Ok(state.manager.take_launch_links())
}

/// Débits des 5 dernières minutes, d'un téléchargement ou de l'ensemble (`id` absent).
#[tauri::command]
pub async fn speed_history(
    state: State<'_, AppState>,
    id: Option<String>,
) -> CommandResult<crate::manager::SpeedHistory> {
    Ok(state.manager.speed_history(id.as_deref()))
}

/// Au retour sur la fenêtre : lien magnet copié ailleurs à proposer (jamais le reste du presse-papiers).
#[tauri::command]
pub async fn clipboard_magnet(state: State<'_, AppState>) -> CommandResult<Option<crate::manager::ClipboardMagnet>> {
    Ok(state.manager.clipboard_magnet())
}

/// Crée le torrent d'un fichier ou dossier choisi dans la fenêtre « Ouvrir », et le partage.
#[tauri::command]
pub async fn create_torrent(
    state: State<'_, AppState>,
    path: PathBuf,
    options: crate::manager::CreateOptions,
) -> CommandResult<crate::manager::CreatedView> {
    state.manager.create_torrent(&path, options).await.map_err(message)
}

/// Enregistre le fichier .torrent d'un torrent de la liste (fenêtre « Enregistrer » : .torrent seulement).
#[tauri::command]
pub async fn export_torrent_file(state: State<'_, AppState>, id: String, path: PathBuf) -> CommandResult<()> {
    let path = export_path(path, &["torrent"])?;
    state.manager.export_torrent_file(&id, &path).map_err(message)
}
