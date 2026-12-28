//! Réglages d'un torrent modifiables après son ajout (ajouté pour Pocket Torrent) : trackers,
//! noms des fichiers sur le disque, téléchargement dans l'ordre et super-partage.

use std::{
    collections::HashSet,
    path::{Component, Path},
    sync::{Arc, atomic::Ordering},
};

use anyhow::{Context, bail, ensure};

use crate::{Session, torrent_state::ManagedTorrentHandle};

impl Session {
    /// Remplace les trackers du torrent. S'il tourne, il est relancé un instant : les annonces
    /// partent d'une liste fixée au démarrage.
    pub async fn set_trackers(
        self: &Arc<Self>,
        handle: &ManagedTorrentHandle,
        trackers: HashSet<url::Url>,
    ) -> anyhow::Result<()> {
        {
            let mut current = handle.shared().trackers.write();
            if *current == trackers {
                return Ok(());
            }
            *current = trackers;
        }
        if handle.live().is_some() {
            self.restart(handle).await
        } else {
            self.try_update_persistence_metadata(handle).await;
            Ok(())
        }
    }

    /// Renomme un fichier du torrent sur le disque, dans le même sous-dossier. Le torrent peut
    /// tourner : ses fichiers restent ouverts, et le renommage n'y change rien. `new_name` doit
    /// déjà être un nom acceptable pour Windows ; un nom pris n'est jamais écrasé.
    pub async fn rename_file(
        &self,
        handle: &ManagedTorrentHandle,
        file_id: usize,
        new_name: &str,
    ) -> anyhow::Result<()> {
        let new_name = Path::new(new_name);
        let mut parts = new_name.components();
        ensure!(
            matches!(
                (parts.next(), parts.next()),
                (Some(Component::Normal(name)), None) if name == new_name.as_os_str()
            ),
            "nom de fichier invalide"
        );
        let metadata = handle
            .metadata
            .load_full()
            .context("torrent is not resolved")?;
        let file = metadata
            .file_infos
            .get(file_id)
            .filter(|file| !file.attrs.padding)
            .context("fichier introuvable dans ce torrent")?;
        let shared = handle.shared();
        {
            // gardé pendant le renommage : deux demandes à la fois ne peuvent pas se croiser
            let mut names = shared.file_names.write();
            let on_disk = |id: usize, original: &Path| {
                names
                    .get(&id)
                    .map_or_else(|| original.to_path_buf(), Clone::clone)
            };
            let from = on_disk(file_id, &file.relative_filename);
            let to = from.with_file_name(new_name);
            if from == to {
                return Ok(());
            }
            // Windows ne distingue pas les majuscules
            let folded = |path: &Path| path.to_string_lossy().to_lowercase();
            let wanted = folded(&to);
            let taken = metadata.file_infos.iter().enumerate().any(|(id, other)| {
                id != file_id
                    && !other.attrs.padding
                    && folded(&on_disk(id, &other.relative_filename)) == wanted
            });
            let base = &shared.options.output_folder;
            // seule la casse change : la « cible » qui existe est le fichier lui-même
            let same_file = folded(&from) == wanted;
            if taken || (!same_file && base.join(&to).symlink_metadata().is_ok()) {
                bail!("un fichier porte déjà ce nom dans ce dossier");
            }
            std::fs::rename(base.join(&from), base.join(&to)).context("renommage impossible")?;
            if to == file.relative_filename {
                names.remove(&file_id);
            } else {
                names.insert(file_id, to);
            }
        }
        self.try_update_persistence_metadata(handle).await;
        Ok(())
    }

    /// Pièces dans l'ordre (vrai) ou les plus rares d'abord (faux) ; pris en compte à la
    /// prochaine pièce demandée.
    pub fn set_sequential(&self, handle: &ManagedTorrentHandle, enabled: bool) {
        handle.shared().sequential.store(enabled, Ordering::Relaxed);
    }

    /// Active ou coupe le super-partage (BEP 16). Un torrent complet qui tourne est relancé un
    /// instant : ses pairs savent déjà qu'il a tout, seule une nouvelle connexion peut le cacher.
    pub async fn set_super_seeding(
        self: &Arc<Self>,
        handle: &ManagedTorrentHandle,
        enabled: bool,
    ) -> anyhow::Result<()> {
        let before = handle
            .shared()
            .super_seeding
            .swap(enabled, Ordering::Relaxed);
        if before != enabled && handle.live().is_some_and(|live| live.has_every_piece()) {
            self.restart(handle).await?;
        }
        Ok(())
    }

    async fn restart(self: &Arc<Self>, handle: &ManagedTorrentHandle) -> anyhow::Result<()> {
        handle.pause()?;
        self.unpause(handle).await
    }
}
