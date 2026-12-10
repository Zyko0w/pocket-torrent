//! Flux RSS.

use super::*;

/// Flux RSS : état de chaque flux (dernière vérification, erreur, éléments ajoutés).
#[tauri::command]
pub async fn rss_status(state: State<'_, AppState>) -> CommandResult<Vec<crate::manager::FeedStatus>> {
    Ok(state.manager.feed_status())
}

/// Flux RSS : vérification immédiate de tous les flux actifs.
#[tauri::command]
pub async fn rss_check_now(state: State<'_, AppState>) -> CommandResult<Vec<crate::manager::FeedStatus>> {
    state.manager.check_feeds_now().await;
    Ok(state.manager.feed_status())
}

/// Flux RSS : éléments d'un flux et ceux qui passent les filtres, sans rien ajouter.
#[tauri::command]
pub async fn rss_preview(
    state: State<'_, AppState>,
    url: String,
    include: String,
    exclude: String,
    regex: bool,
) -> CommandResult<Vec<crate::manager::FeedPreviewItem>> {
    state.manager.preview_feed(&url, &include, &exclude, regex).await.map_err(message)
}
