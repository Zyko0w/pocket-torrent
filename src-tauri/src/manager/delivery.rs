//! Envoi en ligne une fois le téléchargement fini, sur le service choisi (voir `hosts`).

use super::*;
use crate::archive;

impl Manager {
    pub(super) fn start_delivery(self: &Arc<Self>, key: JobKey) {
        let manager = self.clone();
        let task_key = format!("upload:{}", key.id());
        let task = tauri::async_runtime::spawn(async move {
            let result = manager.deliver(&key).await;
            manager.tasks.lock().remove(&format!("upload:{}", key.id()));
            manager.on_delivery_done(&key, result);
        });
        self.tasks.lock().insert(task_key, task);
    }

    /// Envoi à la demande d'un téléchargement terminé gardé sur le PC, avec ses propres choix
    /// (durée de vie, limite de téléchargements, effacement local) à la place des réglages.
    pub fn send_online(self: &Arc<Self>, id: &str, options: SendOptions) -> anyhow::Result<()> {
        if !(1..=7).contains(&options.expiry_days) {
            bail!("Durée des liens entre 1 et 7 jours.");
        }
        if options.max_downloads > crate::settings::MAX_DOWNLOADS {
            bail!("Au plus {} téléchargements avant effacement.", crate::settings::MAX_DOWNLOADS);
        }
        let key = JobKey::parse(id)?;
        if self.tasks.lock().contains_key(&format!("upload:{}", key.id())) {
            bail!("Envoi déjà en cours.");
        }
        let host = Host::open(&options.host, &self.settings().storage_to, None)?;
        {
            let mut data = self.data.lock();
            let (common, size) = match &key {
                JobKey::Torrent(hash) => {
                    let entry = data.torrents.get_mut(hash).context("Téléchargement introuvable.")?;
                    if entry.removed {
                        bail!("Fichiers supprimés : rien à envoyer.");
                    }
                    if entry.final_folder.is_some() {
                        bail!("Fichiers pas encore rangés dans leur dossier final : réessaie dans un instant.");
                    }
                    (&mut entry.common, entry.wanted_bytes)
                }
                JobKey::Direct(id) => {
                    let entry = data.direct_mut(id).context("Téléchargement introuvable.")?;
                    if !entry.final_path.as_deref().is_some_and(Path::is_file) {
                        bail!("Fichier téléchargé introuvable.");
                    }
                    (&mut entry.common, entry.total_bytes)
                }
                JobKey::Pending(_) => bail!("Rien à envoyer."),
            };
            if common.finished_at.is_none() {
                bail!("Le téléchargement n'est pas terminé.");
            }
            if let Some(delivery) = common.delivery.as_ref().filter(|d| d.state != DeliveryState::Error) {
                bail!("Déjà envoyé sur {}.", delivery.host_name());
            }
            // trop gros pour ce service : refusé tout de suite, un autre peut être choisi
            check_size(&host, size)?;
            // gardé avec le téléchargement : un envoi repris au prochain lancement les respecte
            common.send_options = Some(options);
        }
        self.save_now();
        self.start_delivery(key);
        Ok(())
    }

    pub(super) fn with_common<R>(&self, key: &JobKey, f: impl FnOnce(&mut Common) -> R) -> Option<R> {
        let mut data = self.data.lock();
        match key {
            JobKey::Torrent(hash) => data.torrents.get_mut(hash).map(|e| f(&mut e.common)),
            JobKey::Direct(id) => data.direct_mut(id).map(|e| f(&mut e.common)),
            JobKey::Pending(id) => data.pending_mut(id).map(|e| f(&mut e.common)),
        }
    }

    /// Mise en ligne d'un téléchargement terminé : ce qu'il faut envoyer, zip si besoin, envoi
    /// fichier par fichier, puis effacement de la copie locale si demandé.
    async fn deliver(&self, key: &JobKey) -> anyhow::Result<()> {
        let settings = self.settings();
        let shipment = self.shipment(key, &settings)?;
        let host = Host::open(&shipment.kind, &settings.storage_to, shipment.limits)?;
        let raw_total: u64 = shipment.files.iter().map(|(_, _, size)| size).sum();
        check_size(&host, raw_total)?;
        // plusieurs fichiers ou un exécutable : un seul zip
        let zip = archive::needed(&shipment.files);

        self.with_common(key, |c| {
            c.error = None;
            c.error_notified = false;
            // envoi précédent interrompu : ce qu'il a déjà mis en ligne reste à supprimer
            let leftovers = c.delivery.as_ref().map(Delivery::online_copies).unwrap_or_default();
            c.delivery = Some(Delivery {
                host: shipment.kind.clone(),
                host_name: Some(host.name()),
                state: DeliveryState::Uploading,
                compressing: zip,
                sent_bytes: 0,
                total_bytes: raw_total,
                links: Vec::new(),
                expires_at: None,
                deletable: host.can_delete(),
                leftovers,
            });
        });
        self.save_now();
        self.clean_leftovers(key).await;

        // le zip reste sur le disque jusqu'à la fin de l'envoi, réussi ou non (garde effacé ici)
        let (files, _archive) = self.pack(key, shipment.files, &shipment.name, zip).await?;
        let total: u64 = files.iter().map(|(_, _, size)| size).sum();
        let links = self.upload_all(key, &host, &files, &shipment.name, total).await?;

        let expires_at = host.expiry_days().map(|days| now_ms() + u64::from(days) * 86_400_000);
        self.update_delivery(key, |d| {
            *d = Delivery { state: DeliveryState::Done, sent_bytes: total, links, expires_at, ..d.clone() };
        });
        if shipment.delete_local {
            self.delete_local_copy(key, shipment.dest).await?;
        }
        Ok(())
    }

    /// Supprime des fichiers en ligne. Un groupe (collection, dossier) emporte ses fichiers :
    /// inutile de les supprimer un par un.
    pub(super) async fn delete_online_copy(&self, copy: &OnlineCopy) -> anyhow::Result<()> {
        let host = Host::open(&copy.host, &self.settings().storage_to, None)?;
        let http = host.client(&self.network());
        let grouped = copy.links.iter().any(|l| l.kind == hosts::GROUP);
        for link in copy.links.iter().filter(|l| !grouped || l.kind == hosts::GROUP) {
            host.delete(&http, &link.kind, &link.key, &link.owner_token)
                .await
                .with_context(|| format!("suppression de « {} » sur {} impossible", link.name, host.name()))?;
        }
        Ok(())
    }

    /// Avant un nouvel envoi, supprime ce que les précédents ont laissé en ligne. Ce qui résiste
    /// est gardé en mémoire : la suppression du téléchargement réessaiera.
    async fn clean_leftovers(&self, key: &JobKey) {
        let leftovers =
            self.with_common(key, |c| c.delivery.as_ref().map(|d| d.leftovers.clone())).flatten().unwrap_or_default();
        if leftovers.is_empty() {
            return;
        }
        let mut kept = Vec::new();
        for copy in leftovers {
            if let Err(err) = self.delete_online_copy(&copy).await {
                tracing::warn!("envoi interrompu : {err:#}");
                kept.push(copy);
            }
        }
        self.update_delivery(key, |d| d.leftovers = kept);
        self.save_now();
    }

    /// Fichiers à envoyer et choix du service : ceux de l'envoi à la demande, sinon les réglages
    /// (« Envoyer en ligne » choisi à l'ajout).
    fn shipment(&self, key: &JobKey, settings: &Settings) -> anyhow::Result<Shipment> {
        let (files, name, dest, options) = {
            let data = self.data.lock();
            match key {
                JobKey::Torrent(hash) => {
                    let entry = data.torrents.get(hash).context("téléchargement retiré")?;
                    (None, entry.name.clone(), entry.common.dest, entry.common.send_options.clone())
                }
                JobKey::Direct(id) => {
                    let entry = data.directs.iter().find(|d| &d.id == id).context("téléchargement retiré")?;
                    let path = entry.final_path.clone().context("fichier téléchargé introuvable")?;
                    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(entry.total_bytes);
                    let rel = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    (
                        Some(vec![(rel, path, size)]),
                        entry.name.clone(),
                        entry.common.dest,
                        entry.common.send_options.clone(),
                    )
                }
                JobKey::Pending(_) => bail!("rien à envoyer"),
            }
        };
        let files = match (files, key) {
            (Some(files), _) => files,
            (None, JobKey::Torrent(hash)) => self.engine.selected_file_paths(hash)?,
            _ => unreachable!(),
        };
        let (kind, limits, delete_local) = match options {
            Some(o) => (o.host.clone(), Some((o.expiry_days, o.max_downloads)), o.delete_local),
            None => {
                let delete = settings.storage_to.delete_after_upload && dest == Dest::StorageTo;
                (settings.storage_to.host.clone(), None, delete)
            }
        };
        Ok(Shipment { files, name: name.unwrap_or_else(|| "fichiers".into()), dest, kind, limits, delete_local })
    }

    /// Tout dans un seul zip si `zip` : écrit à côté des fichiers (même disque), sous un nom
    /// propre à ce téléchargement. Renvoie les fichiers à envoyer et le garde qui efface le zip.
    async fn pack(
        &self,
        key: &JobKey,
        files: Vec<archive::Entry>,
        name: &str,
        zip: bool,
    ) -> anyhow::Result<(Vec<archive::Entry>, Option<archive::TempArchive>)> {
        if !zip {
            return Ok((files, None));
        }
        let path = archive_path(&files[0], &key.id());
        let temp = archive::TempArchive { path: path.clone() };
        tracing::info!("{} fichier(s) mis dans un zip avant l'envoi : {}", files.len(), path.display());
        let size = archive::write_async(path.clone(), files, |done| self.update_delivery(key, |d| d.sent_bytes = done))
            .await
            .context("préparation de l'archive zip")?;
        self.update_delivery(key, |d| {
            d.compressing = false;
            d.sent_bytes = 0;
            d.total_bytes = size;
        });
        Ok((vec![(archive::file_name(name), path, size)], Some(temp)))
    }

    /// Envoie les fichiers un par un. Le groupe de tous les fichiers (collection, dossier), créé
    /// par le service au premier fichier s'il en fait, donne un seul lien pour le tout, en tête.
    async fn upload_all(
        &self,
        key: &JobKey,
        host: &Host,
        files: &[archive::Entry],
        name: &str,
        total: u64,
    ) -> anyhow::Result<Vec<Link>> {
        let http = host.client(&self.network());
        let mut links: Vec<Link> = Vec::new();
        let mut group: Option<Hosted> = None;
        let mut done_before = 0u64;
        for (rel, path, size) in files {
            let file_name =
                Path::new(rel).file_name().map_or_else(|| rel.clone(), |n| n.to_string_lossy().into_owned());
            let started = std::time::Instant::now();
            let uploaded = host
                .upload(&http, path, &file_name, files.len(), group.as_ref(), &mut |sent| {
                    self.update_delivery(key, |d| d.sent_bytes = done_before + sent);
                })
                .await
                .with_context(|| format!("envoi de « {rel} »"))?;
            tracing::info!(
                "« {file_name} » envoyé sur {} : {} en {}",
                host.name(),
                format_bytes(*size),
                crate::perf::rate(*size, started.elapsed())
            );
            done_before += size;
            if let Some(created) = uploaded.group {
                let group_name = if files.len() > 1 { format!("{name} (tous les fichiers)") } else { rel.clone() };
                links.insert(0, Link::new(group_name, total, hosts::GROUP, created.clone()));
                group = Some(created);
            }
            if let Some(file) = uploaded.file {
                links.push(Link::new(rel.clone(), *size, hosts::FILE, file));
            }
            // liens enregistrés au fil de l'eau : un arrêt en cours d'envoi permet quand même
            // de supprimer ce qui est déjà en ligne
            self.update_delivery(key, |d| d.links = links.clone());
        }
        Ok(links)
    }

    /// Fichiers envoyés effacés du PC (option « effacer une fois envoyé »).
    async fn delete_local_copy(&self, key: &JobKey, dest: Dest) -> anyhow::Result<()> {
        match key {
            JobKey::Torrent(hash) => {
                // torrent créé ici : fichiers d'origine de l'utilisateur, jamais effacés
                if self.data.lock().torrents.get(hash).is_some_and(|e| e.created) {
                    tracing::info!("torrent créé envoyé en ligne : fichiers d'origine gardés");
                    return Ok(());
                }
                self.engine.delete(hash, true).await.context("fichiers envoyés, mais suppression locale impossible")?;
                if let Some(entry) = self.data.lock().torrents.get_mut(hash) {
                    entry.removed = true;
                }
            }
            JobKey::Direct(id) => {
                let target = self.data.lock().directs.iter().find(|d| &d.id == id).map(|d| match dest {
                    // dossier de travail propre à cet envoi
                    Dest::StorageTo => d.folder.clone(),
                    // gardé sur le PC : son dossier est celui des téléchargements, seul le fichier part
                    Dest::Local => d.final_path.clone().unwrap_or_default(),
                });
                if let Some(target) = target.filter(|t| !t.as_os_str().is_empty()) {
                    self.safe_remove(&target);
                }
                if let Some(entry) = self.data.lock().direct_mut(id) {
                    entry.final_path = None;
                }
            }
            JobKey::Pending(_) => {}
        }
        Ok(())
    }

    /// Met à jour l'état de l'envoi en cours de ce téléchargement (progression, liens…).
    fn update_delivery(&self, key: &JobKey, change: impl FnOnce(&mut Delivery)) {
        self.with_common(key, |c| {
            if let Some(d) = c.delivery.as_mut() {
                change(d);
            }
        });
    }

    fn on_delivery_done(&self, key: &JobKey, result: anyhow::Result<()>) {
        let host = self
            .with_common(key, |c| c.delivery.as_ref().map(Delivery::host_name))
            .flatten()
            .unwrap_or_else(|| "le service d'hébergement".into());
        let name = {
            let data = self.data.lock();
            match key {
                JobKey::Torrent(hash) => data.torrents.get(hash).and_then(|e| e.name.clone()),
                JobKey::Direct(id) => data.directs.iter().find(|d| &d.id == id).and_then(|d| d.name.clone()),
                JobKey::Pending(_) => None,
            }
            .unwrap_or_else(|| "Téléchargement".into())
        };
        match result {
            Ok(()) => {
                tracing::info!("envoyé sur {host} : {name}");
                self.notify(Notify::Done, &format!("Envoyé sur {host}"), &name);
            }
            Err(err) => {
                let message = format!("Envoi en ligne : {err:#}");
                tracing::error!("{name} : {message}");
                self.with_common(key, |c| {
                    c.error = Some(message.clone());
                    // tout est en ligne, seul l'effacement local a échoué : réessayer renverrait tout et
                    // supprimerait des liens peut-être déjà partagés
                    if let Some(d) = c.delivery.as_mut().filter(|d| d.state != DeliveryState::Done) {
                        d.state = DeliveryState::Error;
                    }
                });
                self.notify(Notify::Error, &format!("Envoi sur {host} impossible"), &format!("{name} : {message}"));
            }
        }
        self.save_now();
    }

    /// Supprime un fichier ou dossier, seulement s'il est dans un dossier de téléchargement.
    pub(super) fn safe_remove(&self, target: &Path) -> bool {
        use std::path::Component;
        let roots = self.settings.read().download_roots();
        // « Téléchargements\..\Windows » commence par le dossier mais en sort : chemins avec « .. » refusés
        let plain = |p: &Path| !p.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir));
        let inside =
            plain(target) && roots.iter().any(|root| plain(root) && target.starts_with(root) && target != root);
        if !inside {
            tracing::error!("suppression refusée (hors des dossiers de téléchargement) : {}", target.display());
            return false;
        }
        let result = if target.is_dir() { std::fs::remove_dir_all(target) } else { std::fs::remove_file(target) };
        match result {
            Ok(()) => true,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => true,
            Err(err) => {
                tracing::warn!("suppression impossible de {} : {err}", target.display());
                false
            }
        }
    }
}

/// Tout part en un seul fichier (zip compris) : il doit tenir dans la limite du service.
fn check_size(host: &Host, size: u64) -> anyhow::Result<()> {
    if let Some(max) = host.max_file_bytes().filter(|&max| size > max) {
        const GB: f64 = 1024.0 * 1024.0 * 1024.0;
        bail!(
            "Fichier trop volumineux pour {} ({:.1} Go, au plus {:.0} Go par fichier) : choisis un autre hébergeur.",
            host.name(),
            size as f64 / GB,
            max as f64 / GB
        );
    }
    Ok(())
}

/// Ce qu'un envoi en ligne doit faire : fichiers, nom (zip, groupe), service et options.
struct Shipment {
    files: Vec<archive::Entry>,
    name: String,
    dest: Dest,
    kind: UploadHost,
    /// Durée de vie et limite de téléchargements choisies pour cet envoi (sinon les réglages).
    limits: Option<(u8, u16)>,
    delete_local: bool,
}

/// Emplacement du zip : dans le dossier du téléchargement (`first` : chemin relatif et chemin
/// sur le disque de son premier fichier), donc sur le même disque, sous un nom propre à `job_id`.
fn archive_path(first: &archive::Entry, job_id: &str) -> PathBuf {
    let (rel, disk_path, _) = first;
    let base = disk_path.ancestors().nth(Path::new(rel).components().count()).unwrap_or(Path::new("."));
    base.join(format!(".pocket-torrent-envoi-{}.zip", job_id.replace(':', "-")))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::archive_path;

    #[test]
    fn zip_goes_next_to_the_download_folder() {
        // torrent à dossier : « Saison/E01.mkv » dans D:\Séries → D:\Séries
        let entry = ("Saison/E01.mkv".to_owned(), PathBuf::from(r"D:\Séries\Saison\E01.mkv"), 1);
        assert_eq!(archive_path(&entry, "t:abc"), PathBuf::from(r"D:\Séries\.pocket-torrent-envoi-t-abc.zip"));
        // fichier seul : son propre dossier
        let entry = ("outil.exe".to_owned(), PathBuf::from(r"D:\Téléchargements\outil.exe"), 1);
        assert_eq!(archive_path(&entry, "d:42"), PathBuf::from(r"D:\Téléchargements\.pocket-torrent-envoi-d-42.zip"));
    }
}
