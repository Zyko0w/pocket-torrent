#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

/// Aucun réseau dans les tests, sauf ceux qui échangent entre deux moteurs sur ce PC.
const OFFLINE: Options = Options { online: false, encrypted_only: false, down: 0, up: 0 };
const ONLINE: Options = Options { online: true, encrypted_only: true, down: 0, up: 0 };

fn text(s: &[u8]) -> Vec<u8> {
    [format!("{}:", s.len()).as_bytes(), s].concat()
}

/// .torrent fabriqué à la main : (chemin, taille), avec des empreintes de morceaux quelconques.
fn torrent(name: &str, files: &[(&[&str], u64)], extra: &[u8]) -> Bytes {
    let total: u64 = files.iter().map(|f| f.1).sum();
    let mut out = [b"d4:infod5:filesl".as_slice()].concat();
    for (path, size) in files {
        out.extend(format!("d6:lengthi{size}e4:pathl").bytes());
        path.iter().for_each(|p| out.extend(text(p.as_bytes())));
        out.extend(b"ee");
    }
    out.extend(b"e4:name");
    out.extend(text(name.as_bytes()));
    out.extend(b"12:piece lengthi16384e6:pieces");
    out.extend(text(&vec![7; total.div_ceil(16384) as usize * 20]));
    out.extend(extra);
    out.extend(b"ee");
    out.into()
}

async fn engine(dir: &Path, options: Options) -> Engine {
    Engine::start(dir.join("donnees"), dir.join("Telechargements"), options).await.unwrap()
}

#[test]
fn links_are_sorted_out() {
    let hash = "a".repeat(40);
    for good in [
        format!("magnet:?xt=urn:btih:{hash}"),
        format!("MAGNET:?xt=urn:btih:{hash}&dn=x"),
        hash.clone(),
        "https://exemple.fr/a.torrent".into(),
    ] {
        assert!(source_of(&good).is_ok(), "{good}");
    }
    for bad in [
        "",
        "bonjour",
        "magnet:?dn=x",
        "http://exemple.fr/a.torrent",
        "file:///data/data/app.pocket.torrent/x",
        "content://x/y",
        "/sdcard/a.torrent",
        "javascript:alert(1)",
        &"m".repeat(100_000),
        &format!("magnet:?xt=urn:btmh:1220{}", "b".repeat(64)),
    ] {
        assert!(source_of(bad).is_err(), "{}", &bad[..bad.len().min(60)]);
    }
    let many = format!("magnet:?xt=urn:btih:{hash}{}", "&x.pe=192.0.2.1:6881".repeat(5000));
    assert_eq!(magnet_peers(&many).unwrap().len(), 50);
}

#[test]
fn folders_never_escape() {
    for name in ["..", "../../x", "/etc", "a/b", "a\\b", ".", "", "   ", "...", "C:", "a:b", "a\0b", ".nomedia"] {
        let f = folder_name(name);
        assert!(inside(Path::new(&f)) && Path::new(&f).components().count() == 1, "{name:?} → {f:?}");
        assert!(!f.starts_with('.') && !f.contains(['/', '\\', ':', '\0']), "{name:?} → {f:?}");
    }
    assert!(folder_name(&"é".repeat(500)).len() <= 255);
}

/// Un .torrent piégé ne peut ni écrire ni faire effacer hors de son dossier.
#[tokio::test(flavor = "multi_thread")]
async fn hostile_torrents_stay_in_their_folder() {
    let dir = tempfile::tempdir().unwrap();
    let e = engine(dir.path(), OFFLINE).await;
    let witness = dir.path().join("temoin.txt");
    std::fs::write(&witness, "intact").unwrap();
    for (i, path) in [
        vec!["..", "temoin.txt"],
        vec!["..", "..", "temoin.txt"],
        vec!["/etc/passwd"],
        vec!["a/../../../temoin.txt"],
        vec!["..\\..\\temoin.txt"],
        vec!["", "x"],
        vec!["."],
    ]
    .iter()
    .enumerate()
    {
        let t = torrent(&format!("piege{i}"), &[(path, 20_000), (&["bon.txt"], 10)], b"");
        // Refusé, ou rangé sous un nom inoffensif.
        let Ok(p) = e.preview("", t).await else {
            continue;
        };
        assert!(p.files.iter().all(|f| inside(Path::new(&f.path))), "{path:?} → {}", p.files[0].path);
        if e.add(&p.hash, None, "").await.is_ok() {
            e.remove(&p.hash, true).await.unwrap();
        }
    }
    // Nom de torrent piégé : c'est lui qui donne le dossier.
    let t = torrent("../../dehors", &[(&["a.txt"], 10), (&["b.txt"], 10)], b"");
    if let Ok(p) = e.preview("", t).await {
        e.add(&p.hash, None, "").await.unwrap();
        assert!(Path::new(&e.details(&p.hash).unwrap().path).starts_with(dir.path().join("Telechargements")));
        e.remove(&p.hash, true).await.unwrap();
    }
    assert_eq!(std::fs::read_to_string(&witness).unwrap(), "intact");
    assert!(!dir.path().join("dehors").exists());
    e.stop().await;
}

/// Fichiers abîmés au hasard : une erreur, jamais un plantage.
#[tokio::test(flavor = "multi_thread")]
async fn broken_torrents_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let e = engine(dir.path(), OFFLINE).await;
    for raw in [&b"d"[..], b"de", b"i9e", b"d4:infodee", &b"l".repeat(200_000), &b"d1:a".repeat(100_000), &[0xff; 5000]]
    {
        assert!(e.preview("", Bytes::copy_from_slice(raw)).await.is_err());
    }
    let good = torrent("album", &[(&["a.mp3"], 40_000), (&["film.mkv.exe"], 100)], b"");
    let p = e.preview("", good.clone()).await.unwrap();
    assert_eq!((p.size, p.files.len()), (40_100, 2));
    assert!(p.files[0].danger.is_none() && p.files[1].danger.as_ref().unwrap().contains("fausse vidéo"));
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x as usize
    };
    for _ in 0..3000 {
        let mut raw = good.to_vec();
        for _ in 0..=next() % 3 {
            let at = next() % raw.len();
            match next() % 3 {
                0 => raw[at] = next() as u8,
                1 => drop(raw.remove(at)),
                _ => raw.insert(at, b"0123456789:dlie-"[next() % 16]),
            }
        }
        if let Ok(p) = e.preview("", raw.into()).await {
            assert!(p.files.iter().all(|f| inside(Path::new(&f.path))));
        }
    }
    e.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_list_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let e = engine(dir.path(), OFFLINE).await;
    let p = e.preview("", torrent("serie", &[(&["1.mkv"], 50_000), (&["2.mkv"], 60_000)], b"")).await.unwrap();
    assert!(e.add(&p.hash, Some(vec![]), "").await.is_err(), "aucun fichier choisi");
    e.add(&p.hash, Some(vec![1]), "").await.unwrap();
    assert!(
        e.preview("", torrent("serie", &[(&["1.mkv"], 50_000), (&["2.mkv"], 60_000)], b"")).await.is_err(),
        "déjà là"
    );
    e.pause(&p.hash, true).await.unwrap();
    // Changement de réseau : nouveau moteur, même liste.
    e.configure(Options { encrypted_only: true, ..OFFLINE }, false).await.unwrap();
    let list = e.list();
    assert_eq!((list.len(), list[0].size, list[0].files), (1, 60_000, 2));
    tokio::time::timeout(Duration::from_secs(20), async {
        while e.list()[0].state != "paused" {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("la pause est gardée");
    assert!(e.file(&p.hash, 1).is_err(), "pas encore complet");
    assert!(e.file(&p.hash, 99).is_err());
    e.choose(&p.hash, vec![0, 1]).await.unwrap();
    assert_eq!(e.list()[0].size, 110_000);
    e.remove(&p.hash, true).await.unwrap();
    assert!(e.list().is_empty());
    e.stop().await;
}

/// La clé personnelle d'un site privé ne part pas avec le lien partagé.
#[tokio::test(flavor = "multi_thread")]
async fn private_trackers_are_not_shared() {
    let dir = tempfile::tempdir().unwrap();
    let e = engine(dir.path(), OFFLINE).await;
    let info = torrent("prive", &[(&["a"], 10), (&["b"], 10)], b"7:privatei1e");
    let url = "https://tracker.exemple/clesecrete/announce";
    let raw = [b"d8:announce".as_slice(), &text(url.as_bytes()), &info[1..]].concat();
    let p = e.preview("", raw.into()).await.unwrap();
    e.add(&p.hash, None, "").await.unwrap();
    let d = e.details(&p.hash).unwrap();
    assert!(d.private && !d.magnet.contains("clesecrete"), "{}", d.magnet);
    e.stop().await;
}

/// Un vrai échange entre deux moteurs : contenu identique, chiffré, et rien sans réseau autorisé.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_travels_and_offline_is_silent() {
    use librqbit::{CreateTorrentOptions, create_torrent, spawn_utils::BlockingSpawner};
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    std::fs::create_dir_all(&source).unwrap();
    let content: Vec<u8> = (0..3_000_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    std::fs::write(source.join("film.mkv"), &content).unwrap();
    let options = CreateTorrentOptions { is_private: true, ..Default::default() };
    let made = create_torrent(&source.join("film.mkv"), options, &BlockingSpawner::new(2)).await.unwrap();
    let raw = made.as_bytes().unwrap();

    let seeder = Session::new_with_opts(
        source.clone(),
        SessionOptions {
            dht: None,
            persistence: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpOnly,
                listen_addr: "127.0.0.1:0".parse().unwrap(),
                ..Default::default()
            }),
            connect: Some(ConnectionOptions { encryption: EncryptionMode::Require, ..Default::default() }),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let options = AddTorrentOptions {
        overwrite: true,
        output_folder: Some(source.to_string_lossy().into_owned()),
        ..Default::default()
    };
    let seed = seeder.add_torrent(AddTorrent::from_bytes(raw.clone()), Some(options)).await.unwrap();
    seed.into_handle().unwrap().wait_until_completed().await.unwrap();
    let port = seeder.listen_addr().unwrap().port();
    let link = format!("magnet:?xt=urn:btih:{}&x.pe=127.0.0.1:{port}", "a".repeat(40));

    let e = engine(dir.path(), OFFLINE).await;
    let p = e.preview("", raw).await.unwrap();
    e.add(&p.hash, None, &link).await.unwrap();
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!((e.list()[0].done, e.list()[0].peers), (0, 0), "réseau non autorisé");
    e.remove(&p.hash, true).await.unwrap();

    // Changer de réseau en cours de route ne perd pas ce qui est déjà arrivé.
    e.configure(Options { down: 500, ..ONLINE }, false).await.unwrap();
    let p = e.preview("", made.as_bytes().unwrap()).await.unwrap();
    e.add(&p.hash, None, &link).await.unwrap();
    let before = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let done = e.list()[0].done;
            if done > 1_000_000 {
                return done;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("téléchargement commencé");
    // Même si Android tue l'application juste après.
    e.pause(&p.hash, true).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let saved = std::fs::read_dir(dir.path().join("donnees/session")).unwrap().flatten();
    let saved = saved.map(|f| f.path()).find(|f| f.extension().is_some_and(|x| x == "bitv")).unwrap();
    let pieces: u32 = std::fs::read(saved).unwrap().iter().map(|b| b.count_ones()).sum();
    assert!(pieces > 0, "{before} octets reçus, aucun noté sur le disque");
    e.configure(OFFLINE, false).await.unwrap();
    e.remove(&p.hash, true).await.unwrap();

    e.configure(ONLINE, false).await.unwrap();
    let raw = made.as_bytes().unwrap();
    let p = e.preview("", raw).await.unwrap();
    e.add(&p.hash, None, &link).await.unwrap();
    tokio::time::timeout(Duration::from_secs(40), async {
        while !e.list()[0].finished {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("téléchargement terminé");
    assert_eq!(std::fs::read(e.file(&p.hash, 0).unwrap()).unwrap(), content);
    e.stop().await;
    seeder.stop().await;
}
