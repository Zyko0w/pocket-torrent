//! Vue d'ensemble envoyée à l'interface (liste des téléchargements).

use super::*;

impl Manager {
    pub fn overview(&self) -> Overview {
        let views = self.engine.torrents();
        let by_hash: HashMap<&str, &TorrentView> = views.iter().map(|v| (v.info_hash.as_str(), v)).collect();
        let settings = self.settings.read().clone();
        let data = self.data.lock();
        let runtimes = self.directs.lock();
        let mut jobs = Vec::new();

        for (hash, entry) in &data.torrents {
            jobs.push(torrent_job(hash, entry, by_hash.get(hash.as_str()).copied()));
        }
        let searches = self.searches.lock();
        for pending in &data.pending {
            jobs.push(pending_job(pending, searches.get(&pending.id)));
        }
        drop(searches);
        for entry in &data.directs {
            jobs.push(direct_job(entry, runtimes.get(&entry.id)));
        }

        let (_, queued) = {
            drop(runtimes);
            drop(data);
            self.slots(&views)
        };
        let positions: HashMap<String, usize> =
            queued.iter().enumerate().map(|(position, slot)| (slot.key.id(), position + 1)).collect();
        for job in &mut jobs {
            job.queue_position = positions.get(&job.id).copied();
            // hors verrou : un disque endormi ou un partage réseau lent ne bloque pas le reste
            job.source_file.take_if(|p| !Path::new(p).is_file());
        }
        jobs.sort_by_key(|job| std::cmp::Reverse(job.added_at));

        let game = self.game.lock().clone();
        Overview {
            down_speed: jobs.iter().map(|j| j.down_speed).sum(),
            up_speed: jobs.iter().map(|j| j.up_speed).sum(),
            jobs,
            game: GameView {
                active: game.active,
                process: game.process,
                mode: settings.game_mode.mode,
                action: settings.game_mode.action,
            },
            categories: settings
                .categories
                .iter()
                .map(|c| CategoryView { id: c.id.clone(), name: c.name.clone() })
                .collect(),
            vpn: self.vpn_view(&settings),
            power: self.power_view(),
        }
    }
}

fn base_job(id: String, kind: &'static str, common: &Common) -> JobView {
    JobView {
        id,
        kind,
        name: None,
        link: None,
        status: "queued",
        hold: common.hold,
        error: common.error.clone(),
        warning: common.warning.clone(),
        progress_bytes: 0,
        wanted_bytes: 0,
        uploaded_bytes: 0,
        down_speed: 0,
        up_speed: 0,
        eta_secs: None,
        peers_live: 0,
        file_count: 0,
        selected_files: 0,
        category: common.category.clone(),
        tags: common.tags.clone(),
        priority: common.priority,
        dest: common.dest,
        queue_position: None,
        added_at: common.added_at,
        finished_at: common.finished_at,
        // les preuves de propriété storage.to restent côté Rust
        delivery: common.delivery.clone().map(|mut delivery| {
            let leftovers = delivery.leftovers.iter_mut().flat_map(|copy| &mut copy.links);
            delivery.links.iter_mut().chain(leftovers).for_each(|link| link.owner_token.clear());
            delivery
        }),
        limit_kbps: 0,
        seeding: None,
        sequential: false,
        super_seeding: false,
        in_engine: false,
        source_file: None,
        search_secs: None,
        peers_found: None,
        scan: common.scan.clone(),
        created: false,
    }
}

fn delivery_status(common: &Common) -> Option<&'static str> {
    match common.delivery.as_ref()?.state {
        DeliveryState::Uploading => Some("uploading"),
        DeliveryState::Error => Some("error"),
        DeliveryState::Done => None,
    }
}

fn torrent_job(hash: &str, entry: &TorrentEntry, view: Option<&TorrentView>) -> JobView {
    let mut job = base_job(format!("t:{hash}"), "torrent", &entry.common);
    job.name = entry.name.clone();
    job.wanted_bytes = entry.wanted_bytes;
    job.file_count = entry.file_count;
    job.selected_files = entry.selected_files;
    job.limit_kbps = entry.limit_kbps;
    job.uploaded_bytes = entry.uploaded_bytes;
    job.seeding = entry.seeding;
    job.sequential = entry.sequential;
    job.super_seeding = entry.super_seeding;
    job.created = entry.created;
    job.source_file = entry.source_file.as_deref().map(|p| p.to_string_lossy().into_owned());

    let Some(view) = view else {
        job.progress_bytes = entry.wanted_bytes;
        job.status =
            delivery_status(&entry.common).unwrap_or(if entry.common.error.is_some() { "error" } else { "done" });
        return job;
    };
    job.in_engine = true;
    job.progress_bytes = view.progress_bytes;
    job.down_speed = view.down_speed;
    job.up_speed = view.up_speed;
    job.peers_live = view.peers_live;
    if view.error.is_some() {
        job.error = view.error.clone();
    }
    job.eta_secs = (view.down_speed > 0 && view.wanted_bytes > view.progress_bytes)
        .then(|| (view.wanted_bytes - view.progress_bytes) / view.down_speed);
    job.status = delivery_status(&entry.common).unwrap_or(match view.state {
        EngineState::Error => "error",
        EngineState::Initializing => "checking",
        EngineState::Paused if view.finished => "done",
        EngineState::Paused if entry.common.hold == Some(Hold::Queue) => "queued",
        EngineState::Paused => "paused",
        EngineState::Live if view.finished => "seeding",
        EngineState::Live => "downloading",
    });
    job
}

fn pending_job(pending: &PendingTorrent, search: Option<&Search>) -> JobView {
    let mut job = base_job(format!("p:{}", pending.id), "torrent", &pending.common);
    job.name = pending.name.clone();
    job.link = Some(pending.link.clone());
    job.source_file = Some(pending.link.clone());
    job.status = if pending.common.error.is_some() { "error" } else { "metadata" };
    if let Some(search) = search.filter(|_| pending.common.error.is_none()) {
        job.search_secs = Some(search.started.elapsed().as_secs());
        job.peers_found = Some(search.peers_seen.load(Ordering::Relaxed));
    }
    job
}

fn direct_job(entry: &DirectEntry, runtime: Option<&DirectRuntime>) -> JobView {
    let mut job = base_job(format!("d:{}", entry.id), "http", &entry.common);
    job.name = entry.name.clone();
    job.link = Some(entry.link.clone());
    job.limit_kbps = entry.limit_kbps;
    job.file_count = 1;
    job.selected_files = 1;
    job.wanted_bytes = entry.total_bytes;
    job.progress_bytes = entry.received_bytes;
    if let Some(runtime) = runtime {
        job.progress_bytes = runtime.progress.received.load(Ordering::Relaxed);
        job.wanted_bytes = runtime.progress.total.load(Ordering::Relaxed).max(entry.total_bytes);
        job.down_speed = runtime.speed;
        job.eta_secs = (runtime.speed > 0 && job.wanted_bytes > job.progress_bytes)
            .then(|| (job.wanted_bytes - job.progress_bytes) / runtime.speed);
        if let Some(name) = runtime.progress.file.lock().name.clone() {
            job.name = Some(name);
        }
    }
    let c = &entry.common;
    job.status = delivery_status(c).unwrap_or(if c.error.is_some() {
        "error"
    } else if c.finished_at.is_some() {
        "done"
    } else if let Some(runtime) = runtime {
        if runtime.progress.file.lock().started { "downloading" } else { "connecting" }
    } else if matches!(c.hold, Some(Hold::User | Hold::Game | Hold::Disk)) {
        "paused"
    } else {
        "queued"
    });
    job
}

pub fn format_bytes(bytes: u64) -> String {
    let units = ["o", "Ko", "Mo", "Go", "To"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} o")
    } else {
        format!("{} {}", format!("{value:.1}").replace('.', ","), units[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_owner_tokens_never_reach_the_interface() {
        let link = Link {
            name: "Film.mkv".into(),
            size: 10,
            key: "FQxyz1234".into(),
            url: "https://storage.to/FQxyz1234".into(),
            kind: "file".into(),
            owner_token: "owner_v1_secret".into(),
        };
        let old = Link { key: "ancien".into(), owner_token: "owner_v1_secret_ancien".into(), ..link.clone() };
        let common = Common {
            delivery: Some(Delivery {
                leftovers: vec![OnlineCopy { host: UploadHost::StorageTo, links: vec![old] }],
                host: UploadHost::StorageTo,
                host_name: None,
                deletable: true,
                state: DeliveryState::Done,
                compressing: false,
                sent_bytes: 10,
                total_bytes: 10,
                links: vec![link],
                expires_at: None,
            }),
            ..Default::default()
        };
        let json = serde_json::to_string(&base_job("t:x".into(), "torrent", &common)).unwrap();
        assert!(json.contains("storage.to/FQxyz1234"));
        assert!(!json.contains("owner_v1_secret") && !json.contains("ownerToken"), "{json}");
        // le jeton reste bien enregistré côté Rust (suppression possible plus tard)
        assert!(serde_json::to_string(&common).unwrap().contains("owner_v1_secret"));
        // un envoi relancé garde de quoi supprimer les copies des précédents
        let copies = common.delivery.unwrap().online_copies();
        let keys: Vec<&str> = copies.iter().flat_map(|c| &c.links).map(|l| l.key.as_str()).collect();
        assert_eq!(keys, ["ancien", "FQxyz1234"]);
        assert!(copies.iter().flat_map(|c| &c.links).all(|l| !l.owner_token.is_empty()));
    }
}
