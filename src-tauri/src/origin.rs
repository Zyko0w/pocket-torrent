//! Marque « venu d'Internet » de Windows (flux NTFS `Zone.Identifier`), posée sur les fichiers
//! téléchargés comme le font les navigateurs : SmartScreen vérifie alors un programme avant de le
//! lancer, et Office ouvre un document en mode protégé. Seule la zone est écrite, pas l'adresse
//! d'origine : un fichier recopié ailleurs ne dit pas d'où il vient.

use std::io::Write;
use std::path::Path;

const MARK: &[u8] = b"[ZoneTransfer]\r\nZoneId=3\r\n";

/// Marque un fichier. Une marque déjà présente est gardée. Sur un disque sans flux (FAT, exFAT,
/// certains partages réseau), rien n'est possible : l'échec est seulement noté dans le journal.
pub fn mark(file: &Path) {
    if !file.is_file() {
        return;
    }
    let mut stream = file.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(Path::new(&stream))
        .and_then(|mut stream| stream.write_all(MARK));
    match written {
        Err(err) if err.kind() != std::io::ErrorKind::AlreadyExists => {
            tracing::debug!("marque « venu d'Internet » impossible sur {} : {err}", file.display());
        }
        _ => {}
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn files_are_marked_once_and_keep_their_content() {
        let root = std::env::temp_dir().join(format!("pocket-torrent-sandbox-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("Programme (1).exe");
        std::fs::write(&file, b"contenu").unwrap();
        let stream = root.join("Programme (1).exe:Zone.Identifier");
        // fichier encore ouvert par le moteur (partage en cours)
        let open = std::fs::OpenOptions::new().read(true).write(true).open(&file).unwrap();
        mark(&file);
        assert_eq!(std::fs::read(&stream).unwrap(), MARK);
        assert_eq!(std::fs::read(&file).unwrap(), b"contenu");
        drop(open);

        std::fs::write(&stream, b"[ZoneTransfer]\r\nZoneId=4\r\n").unwrap();
        mark(&file);
        assert!(std::fs::read(&stream).unwrap().ends_with(b"ZoneId=4\r\n"), "marque existante gardée");

        // ni un dossier ni un fichier absent : rien n'est créé
        mark(&root.join("absent.exe"));
        assert!(!root.join("absent.exe").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
