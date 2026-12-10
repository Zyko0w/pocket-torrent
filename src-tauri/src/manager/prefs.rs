//! Réglages : lecture et enregistrement.

use super::*;

impl Manager {
    pub fn settings_view(&self) -> SettingsView {
        let settings = self.settings();
        let custom_host_headers = settings
            .storage_to
            .custom_hosts
            .iter()
            .filter(|h| secrets::is_set(Secret::CustomHostHeaders(h.id.clone())))
            .map(|h| h.id.clone())
            .collect();
        SettingsView {
            settings,
            secrets: SecretsSet {
                storage_to_token: secrets::is_set(Secret::StorageToToken),
                gofile_token: secrets::is_set(Secret::GofileToken),
                vikingfile_user: secrets::is_set(Secret::VikingfileUser),
                proxy_password: secrets::is_set(Secret::ProxyPassword),
                custom_host_headers,
            },
            start_with_windows: system::start_with_windows_enabled(),
            magnet_handler: system::link_handler_enabled(),
            listen_port: self.engine.listen_port(),
            external_port: self.engine.external_port(),
            defender_available: crate::antivirus::available(),
            defaults: Settings::default(),
        }
    }

    /// Enregistre les réglages modifiés dans l'interface, puis applique ce qui a changé. Les
    /// secrets sont tous vérifiés avant que quoi que ce soit ne soit écrit.
    pub async fn save_settings(self: &Arc<Self>, input: SettingsInput) -> anyhow::Result<SettingsView> {
        let current = self.settings();
        let mut next = checked_settings(input.settings, &current)?;
        let proxy_changed = self.save_secrets(&input.secrets, &next, &current)?;
        apply_windows_integration(input.start_with_windows, input.magnet_handler, &current, &mut next)?;

        next.save(&self.settings_path)?;
        *self.settings.write() = next.clone();
        self.apply_network_changes(&current, &next, proxy_changed).await?;
        self.game.lock().checked = false;
        self.apply_limits();
        self.check_game().await;
        tracing::info!("réglages enregistrés");
        Ok(self.settings_view())
    }

    /// En-têtes des hébergeurs personnalisés, jetons de compte et mot de passe du proxy, rangés
    /// dans le Gestionnaire d'identification. Renvoie vrai si le mot de passe du proxy a changé.
    fn save_secrets(&self, input: &SecretsInput, next: &Settings, current: &Settings) -> anyhow::Result<bool> {
        // en-têtes des hébergeurs personnalisés : tous vérifiés avant d'enregistrer quoi que ce soit
        let custom = &next.storage_to.custom_hosts;
        for (id, headers) in &input.custom_host_headers {
            let host =
                custom.iter().find(|h| &h.id == id).context("Envoi en ligne : hébergeur personnalisé inconnu.")?;
            if headers.len() > 8192 {
                bail!("Hébergeur « {} » : en-têtes trop longs.", host.name);
            }
            crate::hosts::custom::parse_headers(headers)
                .map_err(|err| anyhow::anyhow!("Hébergeur « {} » : {err:#}.", host.name))?;
        }
        for (id, headers) in &input.custom_host_headers {
            secrets::set(Secret::CustomHostHeaders(id.clone()), headers)?;
        }
        // hébergeur retiré : ses clés d'API aussi
        for removed in current.storage_to.custom_hosts.iter().filter(|h| !custom.iter().any(|n| n.id == h.id)) {
            secrets::set(Secret::CustomHostHeaders(removed.id.clone()), "")?;
        }

        let accounts = [
            (&input.storage_to_token, Secret::StorageToToken),
            (&input.gofile_token, Secret::GofileToken),
            (&input.vikingfile_user, Secret::VikingfileUser),
        ];
        for (value, secret) in accounts {
            if let Some(value) = value {
                if value.len() > 512 || value.contains(char::is_control) {
                    bail!("Envoi en ligne : jeton de compte invalide.");
                }
                secrets::set(secret, value)?;
            }
        }
        let Some(password) = &input.proxy_password else { return Ok(false) };
        if password.len() > 255 {
            bail!("Proxy : mot de passe de 255 caractères au plus.");
        }
        secrets::set(Secret::ProxyPassword, password)?;
        *self.proxy_password.lock() = password.clone();
        Ok(true)
    }

    /// VPN, tunnel et moteur : bascule VPN si la liaison voulue change, sinon redémarrage du
    /// moteur si sa configuration change (port, µTP, pairs, chiffrement, liste de blocage…).
    async fn apply_network_changes(
        self: &Arc<Self>,
        current: &Settings,
        next: &Settings,
        proxy_changed: bool,
    ) -> anyhow::Result<()> {
        let vpn_changed = next.vpn.required_adapter() != current.vpn.required_adapter()
            || next.vpn.mode != current.vpn.mode
            || (next.vpn.mode == VpnMode::Proxy && (next.vpn != current.vpn || proxy_changed));
        #[cfg(windows)]
        if current.vpn.mode == VpnMode::Wireguard && next.vpn.mode != VpnMode::Wireguard {
            // tunnel intégré abandonné : on le démonte
            let _ = tauri::async_runtime::spawn_blocking(crate::tunnel::disconnect).await;
        }
        if next.vpn.mode == VpnMode::Wireguard {
            self.reset_tunnel_attempt(None, true);
        }
        if vpn_changed {
            self.check_vpn().await?;
        } else if crate::engine::EngineConfig::of(next) != crate::engine::EngineConfig::of(current)
            || (current.vpn.port_forwarding && !next.vpn.port_forwarding && self.forwarding_view().port.is_some())
        {
            // nouveau port, µTP, plafond de pairs, places d'envoi, chiffrement, liste de blocage,
            // ou fin de la redirection de port : le moteur repart
            let _switching = self.vpn_switching.lock().await;
            if !next.vpn.port_forwarding {
                self.forget_forwarded_port();
            }
            self.restart_engine(next, self.engine.binding(), &self.network()).await?;
        }
        Ok(())
    }

    /// Bouton « Tester » : erreur lisible si Windows n'affichera pas la notification.
    pub async fn test_notification(&self) -> anyhow::Result<()> {
        let id = self.app.config().identifier.clone();
        tauri::async_runtime::spawn_blocking(move || {
            crate::toast::show(&id, "Pocket Torrent", "Les notifications fonctionnent.")
        })
        .await?
    }

    /// Bouton « Tester » : service joignable, compte reconnu (et quota restant pour storage.to).
    pub async fn test_upload_host(&self, host: UploadHost) -> anyhow::Result<String> {
        let host = Host::open(&host, &self.settings().storage_to, None)?;
        host.check(&host.client(&self.network())).await
    }

    /// Poser la question du premier lancement : jamais posée, et Pocket Torrent n'ouvre pas
    /// déjà les liens magnet.
    pub fn should_ask_link_handler(&self) -> bool {
        !self.settings().link_handler_asked && !system::link_handler_enabled()
    }

    /// Réponse à la question du premier lancement. En mode dev, rien n'est enregistré ni écrit
    /// dans Windows : les liens pointeraient vers l'exe de test, et la version installée ne
    /// poserait plus jamais la question (mêmes réglages). Renvoie `false` dans ce cas.
    pub fn answer_link_handler(&self, enable: bool) -> anyhow::Result<bool> {
        if cfg!(debug_assertions) {
            tracing::info!("mode dev : réponse « liens magnet » ({enable}) ni enregistrée ni appliquée");
            return Ok(false);
        }
        let mut next = self.settings();
        if enable && !system::link_handler_enabled() {
            let previous = (next.magnet_previous.clone(), next.torrent_previous.clone());
            let (magnet_previous, torrent_previous) = system::set_link_handler(true, previous)?;
            next.magnet_previous = magnet_previous;
            next.torrent_previous = torrent_previous;
        }
        next.link_handler_asked = true;
        next.save(&self.settings_path)?;
        *self.settings.write() = next;
        Ok(true)
    }
}

/// Réglages venus de l'interface, vérifiés ; ce que l'interface ne modifie pas (anciens
/// programmes associés, question du premier lancement) est repris des réglages actuels, et les
/// dossiers de téléchargement sont créés.
fn checked_settings(mut next: Settings, current: &Settings) -> anyhow::Result<Settings> {
    next.normalize().map_err(anyhow::Error::msg)?;
    next.magnet_previous = current.magnet_previous.clone();
    next.torrent_previous = current.torrent_previous.clone();
    next.link_handler_asked = current.link_handler_asked;
    for dir in next.download_roots() {
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("Impossible de créer le dossier « {} »", dir.display()))?;
    }
    Ok(next)
}

/// Démarrage avec Windows et ouverture des liens magnet / .torrent, s'ils ont changé ; les
/// programmes associés avant sont gardés dans `next` pour être remis si on désactive.
fn apply_windows_integration(
    start_with_windows: bool,
    magnet_handler: bool,
    current: &Settings,
    next: &mut Settings,
) -> anyhow::Result<()> {
    if start_with_windows != system::start_with_windows_enabled() {
        system::set_start_with_windows(start_with_windows)?;
    }
    if magnet_handler != system::link_handler_enabled() {
        let previous = (current.magnet_previous.clone(), current.torrent_previous.clone());
        let (magnet_previous, torrent_previous) = system::set_link_handler(magnet_handler, previous)?;
        next.magnet_previous = magnet_previous;
        next.torrent_previous = torrent_previous;
        // choisi dans les réglages : la question du premier lancement n'a plus lieu d'être
        next.link_handler_asked = true;
    }
    Ok(())
}
