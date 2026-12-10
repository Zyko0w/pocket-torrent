//! Création d'un torrent à partir d'un fichier ou d'un dossier du PC, puis son partage.
//!
//! En deux temps : `build_torrent` calcule le torrent (empreinte de chaque pièce) sans rien
//! ajouter au moteur, puis `seed_created` l'ajoute, fichiers déjà là. Entre les deux, l'appli
//! l'inscrit comme terminé : sinon elle le verrait « finir » juste après, avec la notification
//! d'un téléchargement terminé et, selon les réglages, une mise en pause du partage.

use librqbit::spawn_utils::BlockingSpawner;
use librqbit::{CreateTorrentOptions, create_torrent};

use super::*;

/// Trackers au plus dans un torrent créé.
pub const MAX_TRACKERS: usize = 30;

/// Torrent créé, pas encore dans le moteur.
pub struct Created {
    pub hash: String,
    pub name: String,
    /// Contenu du fichier .torrent.
    pub bytes: Bytes,
    /// Dossier d'où le moteur partage les fichiers (le dossier lui-même pour un dossier).
    pub folder: PathBuf,
    pub size: u64,
    pub file_count: usize,
}

impl Engine {
    /// Calcule le torrent de `path` : lit tous ses fichiers pour en calculer les empreintes (long
    /// pour un gros dossier, à la vitesse du disque). `private` : BEP 27, ni DHT ni échange de
    /// pairs pour les clients qui le respectent (trackers privés).
    pub async fn build_torrent(&self, path: &Path, trackers: Vec<String>, private: bool) -> anyhow::Result<Created> {
        if !path.is_absolute() || !(path.is_file() || path.is_dir()) {
            bail!("Fichier ou dossier introuvable : {}", path.display());
        }
        let options = CreateTorrentOptions { trackers, is_private: private, ..Default::default() };
        // deux lectures de fichiers en même temps au plus : le reste du moteur continue de tourner
        let spawner = BlockingSpawner::new(2);
        let result = create_torrent(path, options, &spawner).await.context("création du torrent impossible")?;
        let info = &result.meta.info.data;
        // dossier : liste des fichiers ; fichier seul : sa taille
        let (file_count, size) = match &info.files {
            Some(files) => (files.len(), files.iter().map(|f| f.length).sum()),
            None => (1, info.length.unwrap_or(0)),
        };
        if file_count == 0 {
            bail!("Dossier vide : rien à partager.");
        }
        let name = path.file_name().map_or_else(|| "Torrent".into(), |n| n.to_string_lossy().into_owned());
        Ok(Created {
            hash: result.info_hash().as_string(),
            name,
            bytes: result.as_bytes()?,
            folder: result.output_folder.clone(),
            size,
            file_count,
        })
    }

    /// Ajoute au moteur un torrent créé par `build_torrent` : ses fichiers sont déjà sur le disque,
    /// la vérification les retrouve et il part en partage.
    pub async fn seed_created(&self, created: &Created) -> anyhow::Result<()> {
        let response = self
            .session()
            .add_torrent(
                AddTorrent::from_bytes(created.bytes.clone()),
                Some(AddTorrentOptions {
                    output_folder: Some(created.folder.to_string_lossy().into_owned()),
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await
            .context("impossible de partager le torrent créé")?;
        match response {
            AddTorrentResponse::Added(..) => Ok(()),
            AddTorrentResponse::AlreadyManaged(..) => bail!("Ce torrent est déjà dans la liste."),
            AddTorrentResponse::ListOnly(_) => bail!("Réponse inattendue du moteur torrent."),
        }
    }
}

/// Trackers saisis (un par ligne, ou séparés par des espaces) : adresses http(s) ou udp, sans
/// doublon, `MAX_TRACKERS` au plus. Aucun tracker est permis : le torrent se trouve alors par la
/// DHT (sauf torrent privé, qui en a besoin d'au moins un).
pub fn parse_trackers(text: &str) -> Result<Vec<String>, String> {
    let mut trackers: Vec<String> = Vec::new();
    for tracker in text.split_whitespace() {
        let url = url::Url::parse(tracker).map_err(|_| format!("Tracker invalide : {tracker}"))?;
        if !matches!(url.scheme(), "http" | "https" | "udp") || url.host_str().is_none() || tracker.len() > 500 {
            return Err(format!("Tracker invalide (http, https ou udp attendu) : {tracker}"));
        }
        if !trackers.iter().any(|t| t == tracker) {
            trackers.push(tracker.to_owned());
        }
    }
    if trackers.len() > MAX_TRACKERS {
        return Err(format!("{MAX_TRACKERS} trackers au plus."));
    }
    Ok(trackers)
}

#[cfg(test)]
mod tests {
    use super::{MAX_TRACKERS, parse_trackers};

    #[test]
    fn trackers_are_cleaned_and_checked() {
        let text = " udp://a.org:6969/announce\nhttps://b.org/announce   udp://a.org:6969/announce\n\n";
        assert_eq!(parse_trackers(text).unwrap(), ["udp://a.org:6969/announce", "https://b.org/announce"]);
        assert_eq!(parse_trackers("").unwrap(), Vec::<String>::new(), "aucun tracker : DHT seulement");
        for bad in ["file:///C:/x", "magnet:?xt=urn:btih:x", "pas-une-adresse", "javascript:alert(1)"] {
            assert!(parse_trackers(bad).is_err(), "{bad}");
        }
        let many: Vec<String> = (0..=MAX_TRACKERS).map(|i| format!("udp://t{i}.org:1/announce")).collect();
        assert!(parse_trackers(&many.join("\n")).is_err());
    }
}
