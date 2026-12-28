//! Super-partage (BEP 16, Pocket Torrent) : une source et plusieurs clients reliés entre eux.
//! Tous finissent, et la source envoie bien moins que ce qu'ils ont reçu en tout ; relancée sans
//! ce mode, elle se présente de nouveau comme complète.

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use tokio::time::timeout;

use crate::{
    AddTorrent, AddTorrentOptions, ListenerMode, Session, SessionOptions, create_torrent,
    listen::ListenerOptions,
    spawn_utils::BlockingSpawner,
    tests::test_util::{create_default_random_dir_with_torrents, setup_test_logging},
    torrent_state::ManagedTorrentHandle,
};

const LEECHERS: u16 = 4;
const BASE_PORT: u16 = 15340;
const FILES: usize = 2;
const FILE_SIZE: usize = 4 << 20;

async fn session(port: u16, out: &std::path::Path) -> std::sync::Arc<Session> {
    Session::new_with_opts(
        out.to_owned(),
        SessionOptions {
            dht: None,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpOnly,
                listen_addr: (Ipv4Addr::LOCALHOST, port).into(),
                ..Default::default()
            }),
            upload_slots: Some(8),
            ..Default::default()
        },
    )
    .await
    .unwrap()
}

async fn add(
    session: &std::sync::Arc<Session>,
    bytes: &bytes::Bytes,
    folder: &std::path::Path,
    initial_peers: Vec<SocketAddr>,
) -> ManagedTorrentHandle {
    session
        .add_torrent(
            AddTorrent::TorrentFileBytes(bytes.clone()),
            Some(AddTorrentOptions {
                overwrite: true,
                output_folder: Some(folder.to_str().unwrap().to_owned()),
                initial_peers: Some(initial_peers),
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn test_e2e_super_seeding() {
    setup_test_logging();
    let source =
        create_default_random_dir_with_torrents(FILES, FILE_SIZE, Some("rqbit_super_seeding"));
    let torrent = create_torrent(
        source.path(),
        crate::CreateTorrentOptions {
            piece_length: Some(64 * 1024),
            ..Default::default()
        },
        &BlockingSpawner::new(1),
    )
    .await
    .unwrap();
    let bytes = torrent.as_bytes().unwrap();
    let total = (FILES * FILE_SIZE) as u64;

    let seeder = session(BASE_PORT, source.path()).await;
    let seeder_handle = add(&seeder, &bytes, source.path(), Vec::new()).await;
    seeder_handle.wait_until_completed().await.unwrap();
    // torrent complet qui tourne déjà : relancé pour changer de mode
    seeder
        .set_super_seeding(&seeder_handle, true)
        .await
        .unwrap();
    assert!(seeder_handle.live().is_some(), "toujours en partage");

    let all_peers: Vec<SocketAddr> = (0..=LEECHERS)
        .map(|i| (Ipv4Addr::LOCALHOST, BASE_PORT + i).into())
        .collect();
    let mut leechers = Vec::new();
    for i in 1..=LEECHERS {
        let out = tempfile::TempDir::with_prefix("rqbit_super_seeding_client").unwrap();
        let session = session(BASE_PORT + i, out.path()).await;
        let others = all_peers
            .iter()
            .copied()
            .filter(|p| p.port() != BASE_PORT + i)
            .collect();
        let handle = add(&session, &bytes, out.path(), others).await;
        leechers.push((out, session, handle));
    }
    timeout(
        Duration::from_secs(60),
        futures::future::try_join_all(leechers.iter().map(|(_, _, h)| h.wait_until_completed())),
    )
    .await
    .expect("les clients n'ont pas fini : le super-partage bloque l'envoi")
    .unwrap();

    for (out, _, _) in &leechers {
        for entry in std::fs::read_dir(source.path()).unwrap().flatten() {
            if entry.path().is_file() {
                assert_eq!(
                    std::fs::read(entry.path()).unwrap(),
                    std::fs::read(out.path().join(entry.file_name())).unwrap()
                );
            }
        }
    }

    let sent = seeder_handle.live().unwrap().get_uploaded_bytes();
    println!(
        "super-partage : {:.2} copies envoyées pour {LEECHERS} clients",
        sent as f64 / total as f64
    );
    assert!(
        sent < total * 2,
        "la source a envoyé {sent} octets pour un torrent de {total}"
    );

    // mode coupé : la source redit tout de suite qu'elle a tout (un nouveau client la voit complète)
    seeder
        .set_super_seeding(&seeder_handle, false)
        .await
        .unwrap();
    let out = tempfile::TempDir::with_prefix("rqbit_super_seeding_after").unwrap();
    let late = session(BASE_PORT + LEECHERS + 1, out.path()).await;
    let handle = add(&late, &bytes, out.path(), vec![all_peers[0]]).await;
    timeout(Duration::from_secs(30), handle.wait_until_completed())
        .await
        .expect("partage normal rétabli")
        .unwrap();
}
