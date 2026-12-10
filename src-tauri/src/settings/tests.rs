//! Tests des réglages : valeurs par défaut partagées avec l'interface, chargement d'un fichier
//! abîmé, dossier « en cours » et vérification de chaque valeur.

mod fixture_tests {
    /// Les tests de l'interface utilisent `src/test/defaultSettings.json` : il doit rester égal à
    /// `Settings::default()` (dossier de téléchargement mis à part, propre à chaque PC).
    /// Pour le régénérer : `UPDATE_FIXTURES=1 cargo test --lib fixture`.
    #[test]
    fn interface_fixture_matches_defaults() {
        let mut expected = serde_json::to_value(crate::settings::Settings::default()).unwrap();
        expected["downloadDir"] = r"C:\Users\test\Downloads\Torrents".into();
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/test/defaultSettings.json");
        if std::env::var_os("UPDATE_FIXTURES").is_some() {
            std::fs::write(path, serde_json::to_string_pretty(&expected).unwrap() + "\n").unwrap();
        }
        let actual: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(actual, expected, "réglages par défaut changés : relancer avec UPDATE_FIXTURES=1");
    }
}

mod load_tests {
    use crate::settings::{Settings, VpnMode};

    /// Réglages abîmés (bac à sable : dossier temporaire dédié) : les valeurs valides restent,
    /// VPN obligatoire compris, et une copie du fichier est gardée.
    #[test]
    fn one_damaged_field_does_not_reset_the_vpn() {
        let dir = std::env::temp_dir().join(format!("pocket-torrent-sandbox-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        let mut settings = Settings::default();
        settings.vpn.mode = VpnMode::Wireguard;
        settings.upload_slots = 7;
        let mut json = serde_json::to_value(&settings).unwrap();
        json["torrentPort"] = "pas un port".into();
        json["limits"] = serde_json::json!([1, 2, 3]);
        json["vpn"]["proxyPort"] = (-1).into();
        json["reglageDUneAutreVersion"] = true.into();
        std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();

        let loaded = Settings::load(&path);
        assert_eq!(loaded.vpn.mode, VpnMode::Wireguard, "VPN obligatoire perdu");
        assert_eq!(loaded.upload_slots, 7);
        assert_eq!(loaded.torrent_port, Settings::default().torrent_port);
        assert!(dir.join("settings.json.illisible").exists());

        // fichier tronqué ou binaire : réglages par défaut, sans panique
        for bytes in [&b"{\"vpn\": {\"mode\": \"wire"[..], &[0xff, 0xfe, 0x00], b""] {
            std::fs::write(&path, bytes).unwrap();
            let _ = Settings::load(&path);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

mod incomplete_dir_tests {
    use crate::settings::{Category, Settings};
    use std::path::PathBuf;

    fn with(incomplete: &str) -> Result<Settings, String> {
        let mut settings = Settings {
            download_dir: PathBuf::from(r"D:\Téléchargements"),
            incomplete_dir: PathBuf::from(incomplete),
            categories: vec![Category { id: "films".into(), name: "Films".into(), folder: PathBuf::from(r"E:\Films") }],
            ..Default::default()
        };
        settings.normalize().map(|()| settings)
    }

    #[test]
    fn incomplete_folder_must_differ_from_final_folders() {
        assert_eq!(with("").unwrap().incomplete_dir(), None, "vide : désactivé");
        let ok = with(r" C:\En cours ").unwrap();
        assert_eq!(ok.incomplete_dir(), Some(std::path::Path::new(r"C:\En cours")));
        assert!(ok.download_roots().contains(&PathBuf::from(r"C:\En cours")), "suppressions permises dedans");
        for bad in [r"D:\Téléchargements", r"d:\téléchargements\", r"E:\Films", "relatif"] {
            assert!(with(bad).is_err(), "{bad}");
        }
    }
}

mod normalize_tests {
    use crate::settings::*;

    fn base() -> Settings {
        Settings { download_dir: PathBuf::from(r"C:\T"), ..Default::default() }
    }

    fn custom(change: impl Fn(&mut CustomHost)) -> CustomHost {
        let mut host = CustomHost {
            id: "h1".into(),
            name: "Mon hébergeur".into(),
            url: "https://a.example/upload/{filename}".into(),
            file_field: "file".into(),
            link_path: "data.url".into(),
            ..Default::default()
        };
        change(&mut host);
        host
    }

    #[test]
    fn custom_hosts_are_cleaned_and_a_removed_choice_falls_back() {
        let mut settings = base();
        settings.storage_to.custom_hosts = vec![custom(|h| {
            h.name = "  Mon hébergeur ".into();
            h.form_fields = vec![FormField::default(), FormField { name: " reqtype ".into(), value: "x".into() }];
        })];
        settings.storage_to.host = UploadHost::Custom("h1".into());
        settings.normalize().unwrap();
        let host = &settings.storage_to.custom_hosts[0];
        assert_eq!(host.name, "Mon hébergeur");
        assert_eq!(host.form_fields, vec![FormField { name: "reqtype".into(), value: "x".into() }]);
        assert_eq!(settings.storage_to.host, UploadHost::Custom("h1".into()));
        settings.storage_to.custom_hosts.clear();
        settings.normalize().unwrap();
        assert_eq!(settings.storage_to.host, UploadHost::StorageTo);
        let json = serde_json::to_string(&UploadHost::Custom("h1".into())).unwrap();
        assert_eq!(json, "\"custom:h1\"");
        assert_eq!(serde_json::from_str::<UploadHost>(&json).unwrap(), UploadHost::Custom("h1".into()));
        assert_eq!(serde_json::from_str::<UploadHost>("\"custom:../x\"").unwrap(), UploadHost::StorageTo);
    }

    fn category(name: &str, folder: &str) -> Category {
        Category { id: String::new(), name: name.into(), folder: folder.into() }
    }

    fn feed(url: &str) -> RssFeed {
        RssFeed { url: url.into(), enabled: true, ..Default::default() }
    }

    /// Chaque valeur hors limites est refusée avec un message, sans rien enregistrer.
    #[test]
    fn every_invalid_value_is_refused() {
        type Change = Box<dyn Fn(&mut Settings)>;
        let cases: Vec<(&str, Change)> = vec![
            ("dossier relatif", Box::new(|s| s.download_dir = "Films".into())),
            ("dossier vide", Box::new(|s| s.download_dir = PathBuf::new())),
            ("catégorie sans nom", Box::new(|s| s.categories = vec![category("  ", r"C:\A")])),
            (
                "catégorie en double",
                Box::new(|s| s.categories = vec![category("Films", r"C:\A"), category("films", r"C:\B")]),
            ),
            ("catégorie relative", Box::new(|s| s.categories = vec![category("Films", "A")])),
            ("vitesse", Box::new(|s| s.limits.down_kbps = MAX_KBPS + 1)),
            ("vitesse jeu", Box::new(|s| s.game_mode.up_kbps = MAX_KBPS + 1)),
            ("file", Box::new(|s| s.queue.max_active = 51)),
            ("programme", Box::new(|s| s.game_mode.processes = vec!["calc.exe & del".into()])),
            ("port réservé", Box::new(|s| s.torrent_port = 80)),
            ("marge", Box::new(|s| s.disk_margin_mb = 1_000_001)),
            ("pairs", Box::new(|s| s.max_peers_per_torrent = 10_001)),
            ("places", Box::new(|s| s.upload_slots = 501)),
            ("rss intervalle", Box::new(|s| s.rss.interval_minutes = 1)),
            ("rss schéma", Box::new(|s| s.rss.feeds = vec![feed("file:///C:/x.xml")])),
            ("rss adresse", Box::new(|s| s.rss.feeds = vec![feed("pas une adresse")])),
            (
                "rss regex",
                Box::new(|s| {
                    let mut f = feed("https://a.org/rss");
                    f.regex = true;
                    f.include = "(".into();
                    s.rss.feeds = vec![f];
                }),
            ),
            ("rss nombre", Box::new(|s| s.rss.feeds = (0..31).map(|_| feed("https://a.org/rss")).collect())),
            ("en cours = final", Box::new(|s| s.incomplete_dir = r"C:\T\".into())),
            ("en cours relatif", Box::new(|s| s.incomplete_dir = "tmp".into())),
            ("storage.to", Box::new(|s| s.storage_to.expiry_days = 8)),
            (
                "hébergeur http",
                Box::new(|s| s.storage_to.custom_hosts = vec![custom(|h| h.url = "http://a.example/up".into())]),
            ),
            ("hébergeur sans nom", Box::new(|s| s.storage_to.custom_hosts = vec![custom(|h| h.name = "  ".into())])),
            (
                "hébergeur champ",
                Box::new(|s| s.storage_to.custom_hosts = vec![custom(|h| h.file_field = "a\"b".into())]),
            ),
            (
                "hébergeur chemin",
                Box::new(|s| s.storage_to.custom_hosts = vec![custom(|h| h.link_path = "data[0]".into())]),
            ),
            (
                "hébergeur modèle",
                Box::new(|s| {
                    s.storage_to.custom_hosts = vec![custom(|h| h.link_template = "https://a.example/x".into())]
                }),
            ),
            ("hébergeur identifiant", Box::new(|s| s.storage_to.custom_hosts = vec![custom(|h| h.id = "../x".into())])),
            ("hébergeurs en double", Box::new(|s| s.storage_to.custom_hosts = vec![custom(|_| {}), custom(|_| {})])),
            ("carte VPN vide", Box::new(|s| s.vpn.mode = VpnMode::Adapter)),
            (
                "proxy hôte",
                Box::new(|s| {
                    s.vpn.mode = VpnMode::Proxy;
                    s.vpn.proxy_host = "a b;c".into();
                    s.vpn.proxy_port = 1080;
                }),
            ),
            (
                "proxy port",
                Box::new(|s| {
                    s.vpn.mode = VpnMode::Proxy;
                    s.vpn.proxy_host = "p.org".into();
                }),
            ),
            ("proxy identifiant", Box::new(|s| s.vpn.proxy_user = "a\nb".into())),
            ("extension", Box::new(|s| s.security.excluded_extensions = vec!["exe".into()])),
            ("heure", Box::new(|s| s.schedule.end_minutes = 1440)),
            (
                "aucun jour",
                Box::new(|s| {
                    s.schedule.enabled = true;
                    s.schedule.days.clear();
                }),
            ),
            ("liste de blocage vide", Box::new(|s| s.blocklist.enabled = true)),
        ];
        assert!(base().normalize().is_ok());
        for (label, change) in cases {
            let mut settings = base();
            change(&mut settings);
            let err = settings.normalize().expect_err(label);
            assert!(!err.is_empty(), "{label}");
        }
    }

    #[test]
    fn values_are_cleaned() {
        let mut s = base();
        s.categories = vec![category(" Films HD ", r"C:\F"), category("Films-HD", r"C:\G")];
        s.game_mode.processes = vec![" cs2.exe ".into(), "".into()];
        s.security.excluded_extensions = vec![" .EXE".into(), ".exe".into(), "".into()];
        s.schedule.days = vec![3, 9, 1, 3];
        s.vpn.proxy_host = " [::1] ".into();
        let mut f = feed(" https://site.org/rss ");
        f.category = Some("inconnue".into());
        s.rss.feeds = vec![f];
        s.normalize().unwrap();
        assert_eq!(s.categories[0].name, "Films HD");
        assert_ne!(s.categories[0].id, s.categories[1].id, "identifiants uniques");
        assert_eq!(s.game_mode.processes, ["cs2.exe"]);
        assert_eq!(s.security.excluded_extensions, [".exe"]);
        assert_eq!(s.schedule.days, [1, 3]);
        assert_eq!(s.vpn.proxy_host, "::1");
        assert_eq!(s.rss.feeds[0].url, "https://site.org/rss");
        assert_eq!(s.rss.feeds[0].name, "site.org", "nom tiré de l'adresse");
        assert!(!s.rss.feeds[0].id.is_empty());
        assert_eq!(s.rss.feeds[0].category, None, "catégorie supprimée : retirée du flux");
    }
}
