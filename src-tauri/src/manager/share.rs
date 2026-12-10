//! Création d'un torrent à partir de fichiers du PC et partage : lien magnet et fichier .torrent.
//! Le torrent créé entre dans la liste comme terminé, en partage ; ses fichiers sont les
//! originaux de l'utilisateur, que l'appli n'efface jamais (voir `TorrentEntry::created`).

use super::*;

/// Choix faits dans la fenêtre « Créer un torrent ».
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateOptions {
    /// Trackers, un par ligne (vide : le torrent se trouve par la DHT).
    pub trackers: String,
    /// Torrent privé (BEP 27) : pour un tracker privé, qui en fournit l'adresse.
    pub private: bool,
    pub category: Option<String>,
}

/// Torrent créé et partagé, pour la fenêtre de partage.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedView {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub file_count: usize,
    pub magnet: String,
}

impl Manager {
    /// Crée le torrent de `path` (fichier ou dossier) et le partage tout de suite.
    pub async fn create_torrent(self: &Arc<Self>, path: &Path, options: CreateOptions) -> anyhow::Result<CreatedView> {
        let trackers = crate::engine::parse_trackers(&options.trackers).map_err(anyhow::Error::msg)?;
        if options.private && trackers.is_empty() {
            bail!("Un torrent privé a besoin d'au moins un tracker (celui du site privé).");
        }
        let category = options.category.filter(|id| self.settings.read().category(Some(id)).is_some());
        let created = self.engine.build_torrent(path, trackers, options.private).await?;
        let hash = created.hash.clone();
        if self.data.lock().torrents.get(&hash).is_some_and(|e| !e.removed) {
            bail!("Ce torrent est déjà dans la liste.");
        }

        // inscrit comme terminé avant d'entrer dans le moteur : ni notification « terminé » ni
        // mise en pause du partage ; `adding` le protège de la boucle d'ici là
        self.adding.lock().insert(hash.clone());
        self.data.lock().torrents.insert(
            hash.clone(),
            TorrentEntry {
                common: Common { finished_at: Some(now_ms()), ..Common::new(category, Priority::Normal, Dest::Local) },
                name: Some(created.name.clone()),
                wanted_bytes: created.size,
                file_count: created.file_count,
                selected_files: created.file_count,
                folder: Some(created.folder.clone()),
                created: true,
                ..Default::default()
            },
        );
        let seeded = self.engine.seed_created(&created).await;
        self.adding.lock().remove(&hash);
        if let Err(err) = seeded {
            self.data.lock().torrents.remove(&hash);
            return Err(err);
        }
        self.save_now();
        tracing::info!(
            "torrent créé et partagé : {} ({}, {} fichier(s))",
            created.name,
            format_bytes(created.size),
            created.file_count
        );
        Ok(CreatedView {
            id: JobKey::Torrent(hash.clone()).id(),
            name: created.name,
            size: created.size,
            file_count: created.file_count,
            magnet: self.engine.magnet(&hash)?,
        })
    }

    /// Enregistre le fichier .torrent d'un torrent de la liste (créé ou téléchargé) dans `path`.
    pub fn export_torrent_file(&self, id: &str, path: &Path) -> anyhow::Result<()> {
        let JobKey::Torrent(hash) = JobKey::parse(id)? else { bail!("Disponible seulement pour les torrents.") };
        let (bytes, _) = self.engine.export_info(&hash).context("Fichier .torrent indisponible (torrent retiré ?).")?;
        crate::store::write_atomic(path, &bytes).context("écriture du fichier .torrent impossible")?;
        tracing::info!("fichier .torrent enregistré : {}", path.display());
        Ok(())
    }
}
