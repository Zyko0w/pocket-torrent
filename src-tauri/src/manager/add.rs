//! Ajout : magnets, liens .torrent, fichiers locaux et liens directs.

use super::*;

/// Dossier où sont rangés les .torrent déposés dans la fenêtre, vidé à chaque démarrage.
pub(super) const DROPPED_DIR: &str = "deposes";

impl Manager {
    /// Range un .torrent déposé dans la fenêtre et renvoie son chemin, que l'interface met dans
    /// la zone d'ajout (l'utilisateur choisit encore catégorie, priorité et fichiers).
    pub fn save_dropped_torrent(&self, name: &str, bytes: &[u8]) -> anyhow::Result<PathBuf> {
        if bytes.len() > librqbit::MAX_TORRENT_FILE_BYTES {
            bail!("Fichier trop gros pour être un vrai torrent.");
        }
        librqbit::torrent_from_bytes(bytes).map_err(|_| anyhow!("« {name} » n'est pas un fichier .torrent valide."))?;
        let dir = self.data_dir.join(DROPPED_DIR);
        std::fs::create_dir_all(&dir)?;
        let mut file_name = direct::safe_file_name(name);
        if !file_name.to_lowercase().ends_with(".torrent") {
            file_name.push_str(".torrent");
        }
        let path = direct::unique_path(&dir, &file_name);
        std::fs::write(&path, bytes)?;
        Ok(path)
    }

    pub async fn preview(&self, link: &str) -> anyhow::Result<Preview> {
        let mut preview = self.engine.preview(link).await?;
        if self.data.lock().torrents.get(&preview.info_hash).is_some_and(|e| !e.removed) {
            bail!("Ce torrent est déjà dans la liste.");
        }
        self.flag_danger(&mut preview.files);
        Ok(preview)
    }

    /// Signale (sans bloquer) les fichiers à l'extension dangereuse ou au nom trompeur.
    pub(super) fn flag_danger(&self, files: &mut [FileView]) {
        let excluded = self.settings().security.excluded_extensions;
        for file in files {
            file.danger = danger::warn_reason(&file.path, &excluded);
        }
    }

    pub async fn add_links(self: &Arc<Self>, links: Vec<String>, options: AddOptions) -> anyhow::Result<AddReport> {
        let settings = self.settings();
        if options.category.is_some() && settings.category(options.category.as_deref()).is_none() {
            bail!("Catégorie inconnue.");
        }
        let mut report = AddReport { added: 0, failed: Vec::new(), errors: Vec::new() };
        for link in links.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
            match self.add_link(link, &options, &settings).await {
                Ok(()) => report.added += 1,
                Err(err) => {
                    report.failed.push(link.to_owned());
                    let message = format!("{err:#}");
                    if !report.errors.contains(&message) {
                        report.errors.push(message);
                    }
                }
            }
        }
        self.save_now();
        Ok(report)
    }

    pub(super) async fn add_link(
        self: &Arc<Self>,
        link: &str,
        options: &AddOptions,
        settings: &Settings,
    ) -> anyhow::Result<()> {
        let common = Common::new(options.category.clone(), options.priority, options.dest);
        let lower = link.to_lowercase();
        let torrent_url = (lower.starts_with("http://") || lower.starts_with("https://"))
            && url::Url::parse(link).is_ok_and(|u| u.path().to_lowercase().ends_with(".torrent"));

        let local_file = Path::new(link).is_file();
        if lower.starts_with("magnet:") || torrent_url || local_file {
            if let Some(hash) = magnet_hash(link)
                && self.data.lock().torrents.get(&hash).is_some_and(|e| !e.removed)
            {
                bail!("Ce torrent est déjà dans la liste.");
            }
            let discreet = settings.privacy.hide_announces || settings.privacy.hardened_mode;
            if discreet && lower.starts_with("magnet:") && !magnet_has_discreet_source(link) {
                bail!(
                    "Mode discret actif (Réglages › Confidentialité) : sans DHT, ce magnet ne peut être cherché                      que par un tracker HTTPS, et il n'en contient aucun. Désactive le mode discret ou                      utilise le fichier .torrent."
                );
            }
            if local_file {
                // rien à chercher sur le réseau : ajouté tout de suite, avant que le fichier ne
                // puisse être déplacé ou supprimé (il n'est plus relu ensuite)
                let preview = self.preview(link).await?;
                self.add_resolved(link, options.only_files.clone(), common, &preview).await?;
                return Ok(());
            }
            if options.only_files.is_some() {
                // fichiers déjà choisis dans l'aperçu : les métadonnées sont en cache
                let preview = self.engine.preview(link).await?;
                self.add_resolved(link, options.only_files.clone(), common, &preview).await?;
                return Ok(());
            }
            let id = short_id();
            self.data.lock().pending.push(PendingTorrent {
                id: id.clone(),
                link: link.to_owned(),
                name: magnet_name(link),
                only_files: None,
                common,
            });
            self.spawn_pending(id);
            return Ok(());
        }

        if !direct::is_http_url(link) {
            if crate::engine::looks_like_path(link) {
                bail!("Fichier .torrent introuvable (déplacé ou supprimé ?) : {link}");
            }
            bail!("Lien non reconnu : colle un magnet ou un lien http(s).");
        }
        let id = short_id();
        let folder = match options.dest {
            Dest::StorageTo => settings.download_dir.join(UPLOAD_WORK_DIR).join(&id),
            Dest::Local => settings.folder_for(options.category.as_deref()),
        };
        let part_folder =
            (options.dest == Dest::Local).then(|| settings.incomplete_dir()).flatten().map(Path::to_path_buf);
        self.data.lock().directs.push(DirectEntry {
            id,
            link: link.to_owned(),
            limit_kbps: options.limit_kbps,
            name: None,
            total_bytes: 0,
            received_bytes: 0,
            folder,
            part_folder,
            part_path: None,
            validator: None,
            final_path: None,
            common,
        });
        Ok(())
    }

    pub(super) fn spawn_pending(self: &Arc<Self>, id: String) {
        let manager = self.clone();
        let key = format!("p:{id}");
        let task = tauri::async_runtime::spawn(async move {
            let result = manager.resolve_pending(&id).await;
            manager.tasks.lock().remove(&format!("p:{id}"));
            if let Err(err) = result {
                let message = format!("{err:#}");
                let name = {
                    let mut data = manager.data.lock();
                    data.pending_mut(&id).map(|p| {
                        p.common.error = Some(message.clone());
                        p.name.clone().unwrap_or_else(|| "Torrent".into())
                    })
                };
                if let Some(name) = name {
                    manager.notify(Notify::Error, "Problème de téléchargement", &format!("{name} : {message}"));
                }
                manager.save_now();
            }
        });
        if let Some(previous) = self.tasks.lock().insert(key, task) {
            previous.abort();
        }
    }

    /// Relance la recherche des magnets en attente sur le moteur courant : après un redémarrage
    /// (réglages, VPN), les recherches lancées sur l'ancien moteur, arrêté, n'aboutiraient jamais.
    pub(super) fn respawn_pending(self: &Arc<Self>) {
        let ids: Vec<String> =
            self.data.lock().pending.iter().filter(|p| p.common.error.is_none()).map(|p| p.id.clone()).collect();
        for id in ids {
            self.spawn_pending(id);
        }
    }

    async fn resolve_pending(self: &Arc<Self>, id: &str) -> anyhow::Result<()> {
        let pending =
            self.data.lock().pending.iter().find(|p| p.id == id).cloned().context("Téléchargement retiré.")?;
        let search = Search { started: Instant::now(), peers_seen: Default::default() };
        self.searches.lock().insert(id.to_owned(), search.clone());
        let preview = self.engine.preview_counting(&pending.link, Some(search.peers_seen)).await;
        self.searches.lock().remove(id);
        let preview = preview?;
        self.add_resolved(&pending.link, pending.only_files.clone(), pending.common.clone(), &preview).await?;
        self.data.lock().pending.retain(|p| p.id != id);
        self.save_now();
        Ok(())
    }

    async fn add_resolved(
        self: &Arc<Self>,
        link: &str,
        only_files: Option<Vec<usize>>,
        mut common: Common,
        preview: &Preview,
    ) -> anyhow::Result<()> {
        let hash = preview.info_hash.clone();
        if self.data.lock().torrents.get(&hash).is_some_and(|e| !e.removed) {
            bail!("Ce torrent est déjà dans la liste.");
        }
        let settings = self.settings();
        let final_base = settings.folder_for(common.category.as_deref());
        // dossier « en cours » : téléchargé là, déplacé dans `final_base` une fois terminé
        let incomplete =
            (common.dest == Dest::Local).then(|| settings.incomplete_dir()).flatten().map(Path::to_path_buf);
        let base = match (common.dest, &incomplete) {
            (Dest::StorageTo, _) => settings.download_dir.join(UPLOAD_WORK_DIR),
            (Dest::Local, Some(dir)) => dir.clone(),
            (Dest::Local, None) => final_base.clone(),
        };
        let chosen: Option<HashSet<usize>> = only_files.as_ref().map(|list| list.iter().copied().collect());
        let wanted: u64 = preview
            .files
            .iter()
            .filter(|f| chosen.as_ref().is_none_or(|set| set.contains(&f.index)))
            .map(|f| f.length)
            .sum();
        let space = self.space_problem(&base, wanted);
        if self.vpn_offline() {
            common.hold = Some(Hold::Vpn);
        } else if let Some(problem) = &space {
            common.hold = Some(Hold::Disk);
            common.warning = Some(problem.clone());
        } else if self.queue_full() {
            common.hold = Some(Hold::Queue);
        }
        let paused = common.hold.is_some();

        self.adding.lock().insert(hash.clone());
        self.data.lock().torrents.insert(
            hash.clone(),
            TorrentEntry {
                common,
                name: preview.name.clone(),
                wanted_bytes: wanted,
                source_file: Path::new(link).is_file().then(|| PathBuf::from(link)),
                final_folder: incomplete.is_some().then(|| final_base.clone()),
                incomplete_folder: incomplete.clone(),
                ..Default::default()
            },
        );
        let result = self.engine.add(link, &base, only_files, paused).await;
        self.adding.lock().remove(&hash);
        if let Err(err) = result {
            self.data.lock().torrents.remove(&hash);
            return Err(err);
        }
        if space.is_some() {
            let name = preview.name.clone().unwrap_or_else(|| "Le torrent".into());
            self.notify(Notify::Error, "Espace disque insuffisant", &format!("{name} a été mis en pause."));
        }
        self.save_now();
        Ok(())
    }
}

fn short_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_owned()
}

/// Empreinte v1 d'un magnet en hexadécimal (xt=urn:btih:…, écrite en hexadécimal ou en base 32,
/// magnet hybride compris).
pub(super) fn magnet_hash(link: &str) -> Option<String> {
    Some(librqbit::Magnet::parse(link).ok()?.as_id20()?.as_string())
}

fn magnet_name(link: &str) -> Option<String> {
    let url = url::Url::parse(link).ok()?;
    url.query_pairs().find(|(key, _)| key == "dn").map(|(_, value)| value.into_owned())
}

/// Le magnet a une source utilisable en mode discret (DHT coupée, trackers HTTPS seuls) : un
/// tracker HTTPS ou un pair indiqué directement (`x.pe`).
pub(super) fn magnet_has_discreet_source(link: &str) -> bool {
    let Ok(url) = url::Url::parse(link) else { return false };
    url.query_pairs().any(|(key, value)| (key == "tr" && value.to_lowercase().starts_with("https://")) || key == "x.pe")
}

/// Lien magnet trouvé dans le presse-papiers, proposé à l'ajout.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardMagnet {
    pub link: String,
    pub name: Option<String>,
}

/// Premier lien magnet valable d'un texte copié (une ligne, 8 000 caractères au plus) et son empreinte.
pub(super) fn magnet_in_text(text: &str) -> Option<(String, String, Option<String>)> {
    let link = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    if link.len() > 8000 || !link.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("magnet:?")) {
        return None;
    }
    let magnet = librqbit::Magnet::parse(link).ok()?;
    let hash = magnet.as_id20()?.as_string();
    Some((link.to_owned(), hash, magnet.name))
}

impl Manager {
    /// Au retour sur la fenêtre : lien magnet copié ailleurs, à proposer une seule fois, s'il
    /// n'est pas déjà dans la liste. Le reste du presse-papiers n'est jamais renvoyé à l'interface.
    pub fn clipboard_magnet(&self) -> Option<ClipboardMagnet> {
        if !self.settings.read().offer_clipboard_magnets {
            return None;
        }
        let (link, hash, name) = magnet_in_text(&system::read_clipboard_text(8192)?)?;
        let mut offered = self.clipboard_offered.lock();
        if offered.as_deref() == Some(hash.as_str()) {
            return None;
        }
        *offered = Some(hash.clone());
        drop(offered);
        let data = self.data.lock();
        let listed = data.torrents.get(&hash).is_some_and(|e| !e.removed)
            || data.pending.iter().any(|p| magnet_hash(&p.link).as_deref() == Some(hash.as_str()));
        (!listed).then_some(ClipboardMagnet { link, name })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_real_magnet_is_taken_from_the_clipboard() {
        let hex = "magnet:?xt=urn:btih:e8812d0e9b24a9a82a1376d50f2b786ee6ea797a&dn=Film%202026";
        let (link, hash, name) = super::magnet_in_text(&format!("  {hex}  \nautre ligne")).unwrap();
        assert_eq!(link, hex);
        assert_eq!(hash, "e8812d0e9b24a9a82a1376d50f2b786ee6ea797a");
        assert_eq!(name.as_deref(), Some("Film 2026"));
        // empreinte en base32 (autre forme courante)
        assert!(super::magnet_in_text("MAGNET:?xt=urn:btih:5CAS3DLLG52O3GUFK5OG6QKJVU4Z7SGS").is_some());
        // pas un magnet, magnet invalide, texte énorme, magnet noyé dans un message
        for text in [
            "mot de passe : hunter22",
            "magnet:?xt=urn:btih:zz",
            "",
            "salut regarde magnet:?xt=urn:btih:e8812d0e9b24a9a82a1376d50f2b786ee6ea797a",
        ] {
            assert!(super::magnet_in_text(text).is_none(), "{text}");
        }
        assert!(super::magnet_in_text(&format!("{hex}&tr={}", "a".repeat(9000))).is_none());
    }

    #[test]
    fn magnet_hash_reads_hex_base32_and_hybrid_magnets() {
        let hex = "e8812d0e9b24a9a82a1376d50f2b786ee6ea797a";
        assert_eq!(super::magnet_hash(&format!("magnet:?xt=urn:btih:{}", hex.to_uppercase())).as_deref(), Some(hex));
        // même torrent, empreinte en base 32 : reconnu comme doublon
        let b32 = "5CAS2DU3ESU2QKQTO3KQ6K3YN3TOU6L2";
        assert_eq!(super::magnet_hash(&format!("magnet:?xt=urn:btih:{b32}")).as_deref(), Some(hex));
        let v2 = "urn:btmh:1220caf1e1c30e81cb361b9ee167c4aa64228a7fa4fa9f6105232b28ad099f3a302e";
        assert_eq!(super::magnet_hash(&format!("magnet:?xt=urn:btih:{hex}&xt={v2}")).as_deref(), Some(hex));
        assert_eq!(super::magnet_hash(&format!("magnet:?xt={v2}")), None);
    }

    #[test]
    fn discreet_mode_needs_https_tracker_or_direct_peer() {
        let udp = "magnet:?xt=urn:btih:e8812d0e9b24a9a82a1376d50f2b786ee6ea797a&tr=udp://t.org:1337/announce&tr=http://t.org/a";
        assert!(!super::magnet_has_discreet_source(udp));
        assert!(super::magnet_has_discreet_source(&format!("{udp}&tr=https%3A%2F%2Ft.org%2Fannounce")));
        assert!(super::magnet_has_discreet_source(&format!("{udp}&x.pe=1.2.3.4:5")));
        assert!(!super::magnet_has_discreet_source("pas un lien"));
    }
}
