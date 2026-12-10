//! Réseau : VPN, tunnel WireGuard intégré, redirection de port, cartes réseau, IP publique.

use super::*;

/// Redirection de port par le VPN : activée, port obtenu, dernière erreur.
#[tauri::command]
pub async fn forwarding_view(state: State<'_, AppState>) -> CommandResult<crate::manager::ForwardingView> {
    Ok(state.manager.forwarding_view())
}

#[tauri::command]
pub async fn network_adapters() -> CommandResult<Vec<crate::netif::Adapter>> {
    let mut adapters = crate::netif::list();
    // VPN probables en tête, puis cartes actives
    adapters.sort_by_key(|a| (!a.likely_vpn, !a.up, a.name.to_lowercase()));
    Ok(adapters)
}

#[tauri::command]
pub async fn check_public_ip(state: State<'_, AppState>) -> CommandResult<crate::manager::IpCheck> {
    Ok(state.manager.check_public_ip().await)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelInfo {
    #[serde(flatten)]
    pub view: crate::tunnel::TunnelView,
    pub last_error: Option<String>,
}

#[tauri::command]
pub async fn tunnel_view(state: State<'_, AppState>) -> CommandResult<TunnelInfo> {
    let view = blocking(|| Ok(crate::tunnel::view())).await?;
    Ok(TunnelInfo { view, last_error: state.manager.tunnel_error() })
}

#[tauri::command]
pub async fn tunnel_import(path: PathBuf) -> CommandResult<pocket_torrent_tunnel::config::Summary> {
    blocking(move || crate::tunnel::import(&path)).await
}

#[tauri::command]
pub async fn tunnel_forget(state: State<'_, AppState>) -> CommandResult<()> {
    blocking(crate::tunnel::forget).await?;
    state.manager.reset_tunnel_attempt(None, true);
    Ok(())
}

#[tauri::command]
pub async fn tunnel_install_service() -> CommandResult<()> {
    blocking(crate::tunnel::install_service).await
}

#[tauri::command]
pub async fn tunnel_uninstall_service() -> CommandResult<()> {
    blocking(crate::tunnel::uninstall_service).await
}

#[tauri::command]
pub async fn tunnel_connect(state: State<'_, AppState>) -> CommandResult<()> {
    state.manager.set_tunnel_manual_off(false);
    // bloque la reconnexion automatique pendant la connexion manuelle
    state.manager.reset_tunnel_attempt(None, false);
    let result = blocking(crate::tunnel::connect).await;
    state.manager.reset_tunnel_attempt(result.as_ref().err().cloned(), false);
    result?;
    state.manager.check_vpn().await.map_err(message)
}

#[tauri::command]
pub async fn tunnel_disconnect(state: State<'_, AppState>) -> CommandResult<()> {
    // pas de reconnexion automatique après une déconnexion demandée
    state.manager.set_tunnel_manual_off(true);
    blocking(crate::tunnel::disconnect).await?;
    state.manager.check_vpn().await.map_err(message)
}
