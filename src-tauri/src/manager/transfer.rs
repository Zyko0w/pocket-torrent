//! Export et import de la liste des téléchargements, pour changer de PC : un fichier JSON
//! lisible qui contient le .torrent d'origine de chaque torrent (pas besoin d'attendre les
//! métadonnées des pairs), sa catégorie, sa priorité et ses fichiers choisis, ainsi que les
//! liens directs pas encore terminés. Les fichiers téléchargés eux-mêmes ne sont pas dedans.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use super::*;

const FORMAT: &str = "pocket-torrent-liste";
const VERSION: u32 = 1;
/// Plafond du fichier importé (des milliers de .torrent tiennent largement dedans).
const MAX_IMPORT_BYTES: u64 = 512 * 1024 * 1024;

/// Lien d'une liste importée : magnet ou adresse web seulement. Une liste peut venir de
/// n'importe qui ; un chemin de fichier y serait ouvert par l'appli, et un chemin réseau
/// (« \\serveur\partage\x.torrent ») ferait envoyer par Windows l'empreinte du mot de passe
/// de la session au serveur désigné (connexion SMB automatique). De même, une adresse du réseau
/// local ferait appeler une page de la box : elle doit être collée à la main.
fn importable_link(link: &str) -> bool {
    let link = link.trim();
    link.get(..7).is_some_and(|p| p.eq_ignore_ascii_case("magnet:"))
        || direct::is_http_url(link) && !direct::is_local_link(link)
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListFile {
    format: String,
    version: u32,
    exported_at: u64,
    torrents: Vec<ExportedTorrent>,
    directs: Vec<ExportedDirect>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportedTorrent {
    name: Option<String>,
    /// Fichier .torrent en base64, ou à défaut un lien (magnet, http).
    torrent: Option<String>,
    link: Option<String>,
    category: Option<ExportedCategory>,
    priority: Priority,
    only_files: Option<Vec<usize>>,
    finished: bool,
    /// Absents des listes exportées par une version sans ces réglages.
    #[serde(default)]
    extras: ExportedExtras,
}

/// Réglages propres à un torrent.
#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct ExportedExtras {
    tags: Vec<String>,
    seeding: Option<SeedingSettings>,
    sequential: bool,
    super_seeding: bool,
    /// Trackers ajoutés à la main (les autres sont dans le .torrent).
    trackers: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportedDirect {
    link: String,
    name: Option<String>,
    category: Option<ExportedCategory>,
    priority: Priority,
}

/// Catégorie par identifiant et par nom : sur l'autre PC, l'une ou l'autre peut correspondre.
#[derive(Serialize, Deserialize)]
struct ExportedCategory {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferReport {
    pub added: usize,
    /// Déjà dans la liste, ou terminés quand on ne les importe pas.
    pub skipped: usize,
    pub errors: Vec<String>,
}

fn exported_category(settings: &Settings, id: Option<&str>) -> Option<ExportedCategory> {
    settings.category(id).map(|c| ExportedCategory { id: c.id.clone(), name: c.name.clone() })
}

fn local_category(settings: &Settings, category: Option<&ExportedCategory>) -> Option<String> {
    let category = category?;
    settings
        .categories
        .iter()
        .find(|c| c.id == category.id)
        .or_else(|| settings.categories.iter().find(|c| c.name.eq_ignore_ascii_case(&category.name)))
        .map(|c| c.id.clone())
}

impl Manager {
    /// Torrent déjà présent dans la liste (et pas seulement dans l'historique d'un envoi en ligne).
    fn is_listed(&self, hash: &str) -> bool {
        self.data.lock().torrents.get(hash).is_some_and(|e| !e.removed)
    }

    /// Écrit la liste dans `path` et renvoie le nombre de téléchargements exportés.
    pub fn export_list(&self, path: &Path) -> anyhow::Result<usize> {
        let settings = self.settings();
        let data = self.data.lock().clone();
        let mut torrents = Vec::new();
        for (hash, entry) in data.torrents.iter().filter(|(_, e)| !e.removed) {
            let (torrent, only_files, link) = match self.engine.export_info(hash) {
                Some((bytes, only_files)) => (Some(BASE64.encode(&bytes)), only_files, None),
                None => (None, None, self.engine.magnet(hash).ok()),
            };
            if torrent.is_none() && link.is_none() {
                continue;
            }
            torrents.push(ExportedTorrent {
                name: entry.name.clone(),
                torrent,
                link,
                category: exported_category(&settings, entry.common.category.as_deref()),
                priority: entry.common.priority,
                only_files,
                finished: entry.common.finished_at.is_some(),
                extras: ExportedExtras {
                    tags: entry.common.tags.clone(),
                    seeding: entry.seeding,
                    sequential: entry.sequential,
                    super_seeding: entry.super_seeding,
                    trackers: self.engine.added_trackers(hash).unwrap_or_default(),
                },
            });
        }
        for pending in &data.pending {
            // un .torrent local n'a pas de sens sur un autre PC : son contenu est embarqué
            let local = Path::new(&pending.link).is_file().then(|| std::fs::read(&pending.link).ok()).flatten();
            torrents.push(ExportedTorrent {
                name: pending.name.clone(),
                torrent: local.as_ref().map(|bytes| BASE64.encode(bytes)),
                link: local.is_none().then(|| pending.link.clone()),
                category: exported_category(&settings, pending.common.category.as_deref()),
                priority: pending.common.priority,
                only_files: pending.only_files.clone(),
                finished: false,
                extras: ExportedExtras { tags: pending.common.tags.clone(), ..Default::default() },
            });
        }
        let directs: Vec<ExportedDirect> = data
            .directs
            .iter()
            .filter(|d| d.common.finished_at.is_none())
            .map(|d| ExportedDirect {
                link: d.link.clone(),
                name: d.name.clone(),
                category: exported_category(&settings, d.common.category.as_deref()),
                priority: d.common.priority,
            })
            .collect();
        let count = torrents.len() + directs.len();
        let file = ListFile { format: FORMAT.into(), version: VERSION, exported_at: now_ms(), torrents, directs };
        std::fs::write(path, serde_json::to_vec_pretty(&file)?).context("écriture du fichier impossible")?;
        tracing::info!("liste exportée : {count} téléchargement(s)");
        Ok(count)
    }

    /// Ajoute les téléchargements d'une liste exportée. Les terminés ne sont repris que si
    /// `include_finished` : sans leurs fichiers sur ce PC, ils seraient téléchargés à nouveau.
    pub async fn import_list(self: &Arc<Self>, path: &Path, include_finished: bool) -> anyhow::Result<TransferReport> {
        let file = read_list(path)?;
        let settings = self.settings();
        let mut report = TransferReport { added: 0, skipped: 0, errors: Vec::new() };
        for torrent in file.torrents {
            let name = torrent.name.clone().unwrap_or_else(|| "Torrent".into());
            let outcome = if torrent.finished && !include_finished {
                Outcome::Skipped
            } else {
                self.import_torrent(&torrent, &name, &settings).await
            };
            report.record(&name, outcome);
        }
        for direct in file.directs {
            let name = direct.name.clone().unwrap_or_else(|| direct.link.clone());
            let outcome = self.import_direct(&direct, &settings).await;
            report.record(&name, outcome);
        }
        self.save_now();
        tracing::info!(
            "liste importée : {} ajouté(s), {} ignoré(s), {} erreur(s)",
            report.added,
            report.skipped,
            report.errors.len()
        );
        Ok(report)
    }

    /// Un torrent de la liste : son .torrent embarqué (réécrit sur ce PC), sinon son lien.
    async fn import_torrent(self: &Arc<Self>, torrent: &ExportedTorrent, name: &str, settings: &Settings) -> Outcome {
        let (link, hash) = match (&torrent.torrent, &torrent.link) {
            (Some(encoded), _) => {
                let bytes = match BASE64.decode(encoded) {
                    Ok(bytes) => bytes,
                    Err(err) => return Outcome::Failed(err.into()),
                };
                let hash = librqbit::torrent_from_bytes(&bytes).ok().map(|t| t.info_hash.as_string());
                if hash.as_deref().is_some_and(|h| self.is_listed(h)) {
                    return Outcome::Skipped; // déjà là : inutile de réécrire le .torrent
                }
                match self.save_dropped_torrent(name, &bytes) {
                    Ok(path) => (path.to_string_lossy().into_owned(), hash),
                    Err(err) => return Outcome::Failed(err),
                }
            }
            (None, Some(link)) if importable_link(link) => (link.clone(), add::magnet_hash(link)),
            (None, Some(_)) => {
                return Outcome::Failed(anyhow!("lien refusé (magnet ou http(s) seulement, hors réseau local)"));
            }
            (None, None) => return Outcome::Ignored,
        };
        if hash.as_deref().is_some_and(|h| self.is_listed(h)) {
            return Outcome::Skipped;
        }
        let options = AddOptions {
            category: local_category(settings, torrent.category.as_ref()),
            priority: torrent.priority,
            only_files: torrent.only_files.clone(),
            ..Default::default()
        };
        if let Err(err) = self.add_link(&link, &options, settings).await {
            return Outcome::Failed(err);
        }
        if let Some(hash) = hash {
            self.import_extras(&hash, &torrent.extras).await;
        }
        Outcome::Added
    }

    /// Réglages propres au torrent, vérifiés comme s'ils étaient saisis : la liste peut venir de
    /// n'importe qui. Un réglage refusé est ignoré, le torrent reste ajouté.
    async fn import_extras(&self, hash: &str, extras: &ExportedExtras) {
        if let Some(entry) = self.data.lock().torrents.get_mut(hash) {
            entry.common.tags = clean_tags(&extras.tags).unwrap_or_default();
            entry.seeding = extras.seeding.filter(|limits| super::actions::check_seeding(*limits).is_ok());
            entry.sequential = extras.sequential;
            entry.super_seeding = extras.super_seeding;
        }
        if !extras.trackers.is_empty() {
            let id = JobKey::Torrent(hash.to_owned()).id();
            if let Err(err) = self.add_trackers(&id, &extras.trackers.join("\n")).await {
                tracing::warn!("import : trackers de {hash} ignorés : {err:#}");
            }
        }
    }

    /// Un lien direct de la liste, s'il n'est pas déjà en cours ici.
    async fn import_direct(self: &Arc<Self>, direct: &ExportedDirect, settings: &Settings) -> Outcome {
        if self.data.lock().directs.iter().any(|d| d.link == direct.link && d.common.finished_at.is_none()) {
            return Outcome::Skipped;
        }
        if !importable_link(&direct.link) {
            return Outcome::Failed(anyhow!("lien refusé (http(s) seulement, hors réseau local)"));
        }
        let options = AddOptions {
            category: local_category(settings, direct.category.as_ref()),
            priority: direct.priority,
            ..Default::default()
        };
        self.add_link(&direct.link, &options, settings).await.into()
    }
}

/// Liste lue et vérifiée : taille raisonnable, format et version connus.
fn read_list(path: &Path) -> anyhow::Result<ListFile> {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_IMPORT_BYTES) {
        bail!("Fichier trop gros pour une liste Pocket Torrent.");
    }
    let text = std::fs::read(path).context("fichier illisible")?;
    let file: ListFile = serde_json::from_slice(&text).context("ce n'est pas une liste exportée par Pocket Torrent")?;
    if file.format != FORMAT || file.version > VERSION {
        bail!("Liste d'un format inconnu (exportée par une version plus récente ?).");
    }
    Ok(file)
}

/// Résultat de l'import d'un élément de la liste.
enum Outcome {
    Added,
    /// Déjà dans la liste, ou terminé quand on ne reprend pas les terminés.
    Skipped,
    /// Ni .torrent ni lien : rien à faire, sans le compter.
    Ignored,
    Failed(anyhow::Error),
}

impl From<anyhow::Result<()>> for Outcome {
    fn from(result: anyhow::Result<()>) -> Self {
        match result {
            Ok(()) => Outcome::Added,
            Err(err) => Outcome::Failed(err),
        }
    }
}

impl TransferReport {
    fn record(&mut self, name: &str, outcome: Outcome) {
        match outcome {
            Outcome::Added => self.added += 1,
            Outcome::Skipped => self.skipped += 1,
            Outcome::Ignored => {}
            Outcome::Failed(err) => {
                let message = format!("{name} : {err:#}");
                tracing::warn!("import : {message}");
                self.errors.push(message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imported_lists_cannot_point_to_files_or_network_shares() {
        for link in [
            r"\\attaquant.example\partage\x.torrent",
            r"\\?\UNC\attaquant.example\partage\x.torrent",
            "//attaquant.example/partage/x.torrent",
            r"C:\Users\moi\Documents\secret.torrent",
            "file://attaquant.example/partage/x.torrent",
            "ftp://attaquant.example/x.torrent",
            "http://192.168.1.1/reboot.cgi?confirm=1",
            "http://localhost:8080/x.torrent",
            "http://[::1]/x.torrent",
            "",
        ] {
            assert!(!importable_link(link), "{link}");
        }
        assert!(importable_link("magnet:?xt=urn:btih:e8812d0e9b24a9a82a1376d50f2b786ee6ea797a"));
        assert!(importable_link("https://site.example/x.torrent"));
        assert!(importable_link("http://site.example/film.mkv"));
    }

    #[test]
    fn list_file_round_trip() {
        let file = ListFile {
            format: FORMAT.into(),
            version: VERSION,
            exported_at: 1,
            torrents: vec![ExportedTorrent {
                name: Some("Film".into()),
                torrent: Some(BASE64.encode(b"d4:infodee")),
                link: None,
                category: Some(ExportedCategory { id: "films".into(), name: "Films".into() }),
                priority: Priority::High,
                only_files: Some(vec![0, 2]),
                finished: true,
                extras: ExportedExtras { tags: vec!["À voir".into()], ..Default::default() },
            }],
            directs: vec![ExportedDirect {
                link: "https://x/y.iso".into(),
                name: None,
                category: None,
                priority: Priority::Low,
            }],
        };
        let text = serde_json::to_string(&file).unwrap();
        let back: ListFile = serde_json::from_str(&text).unwrap();
        assert_eq!(back.torrents[0].only_files, Some(vec![0, 2]));
        assert_eq!(BASE64.decode(back.torrents[0].torrent.as_ref().unwrap()).unwrap(), b"d4:infodee");
        assert_eq!(back.torrents[0].extras.tags, ["À voir"]);
        assert_eq!(back.directs[0].priority, Priority::Low);
        // liste exportée par une version sans ces réglages
        let mut old = serde_json::to_value(&file).unwrap();
        old["torrents"][0].as_object_mut().unwrap().remove("extras");
        assert!(serde_json::from_value::<ListFile>(old).unwrap().torrents[0].extras.tags.is_empty());
    }
}
