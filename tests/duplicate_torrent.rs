//! Duplicate torrents (same infohash) must never create a second download.
//!
//! The engine answers a duplicate infohash with the handle it already manages,
//! which keeps writing to its own folder. Adding the torrent again with a
//! different download folder used to make the app save that new folder even
//! though the files were not there.

mod common;

use common::create_torrent_fixture;
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::persistence::Database;
use torrent_video_player::torrent::manager::TorrentManager;
use torrent_video_player::torrent::metadata::TorrentInput;
use torrent_video_player::torrent::session::{AddTorrentParams, SessionConfig};

fn wait_until(mut condition: impl FnMut() -> bool, timeout: Duration, what: &str) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("timed out waiting for {what}");
}

fn fixture_source(dir: &std::path::Path, name: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(name), vec![0x11u8; 128 * 1024]).unwrap();
}

#[test]
fn duplicate_magnet_reuses_the_existing_torrent_and_its_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    fixture_source(&source, "movie.mp4");
    let fixture = create_torrent_fixture(&source, &tmp.path().join("movie.torrent"), None);
    let info_hash = fixture.info_hash.clone();

    let data_dir = tmp.path().join("data");
    let download_a = tmp.path().join("dl-a");
    let download_b = tmp.path().join("dl-b");

    let mut coord = AppCoordinator::new_local_test(data_dir.clone(), download_a.clone()).unwrap();
    coord.execute(Command::AddTorrent {
        reference: fixture.torrent_path.to_string_lossy().to_string(),
        download_dir: Some(download_a.clone()),
    });
    wait_until(
        || {
            coord.process_events();
            coord.state().torrents.iter().any(|t| t.files.len() == 1)
        },
        Duration::from_secs(20),
        "metadata resolution",
    );
    let resolved = coord.state().torrent(&info_hash).unwrap().clone();
    assert_eq!(resolved.download_dir, download_a);
    assert_eq!(coord.manager().ids().len(), 1);

    // Same torrent, submitted again as a magnet into a different folder.
    coord.execute(Command::AddTorrent {
        reference: fixture.magnet.clone(),
        download_dir: Some(download_b.clone()),
    });

    assert_eq!(
        coord.state().torrents.len(),
        1,
        "a duplicate magnet must not add a second torrent"
    );
    let reused = coord.state().torrent(&info_hash).unwrap();
    assert_eq!(
        reused.download_dir, download_a,
        "the folder the files are actually written to must not change"
    );
    assert_eq!(coord.manager().ids().len(), 1, "one engine handle only");
    assert_eq!(
        coord.state().selected_torrent.as_deref(),
        Some(info_hash.as_str())
    );
    let notice = coord
        .state()
        .notification
        .as_ref()
        .expect("duplicate add is announced")
        .message
        .clone();
    assert!(
        notice.contains("already in your downloads"),
        "unexpected notice: {notice}"
    );
    assert!(!download_b.exists(), "no folder is created for a duplicate");

    // A duplicate `.torrent` file is recognised from its own bytes before the
    // engine is touched, so it never goes back to resolving metadata.
    let status_before = coord.state().torrent(&info_hash).unwrap().status;
    coord.execute(Command::AddTorrent {
        reference: fixture.torrent_path.to_string_lossy().to_string(),
        download_dir: Some(download_b.clone()),
    });
    assert_eq!(
        coord.state().torrents.len(),
        1,
        "a duplicate torrent file must not add a second torrent"
    );
    assert_eq!(
        coord.state().torrent(&info_hash).unwrap().status,
        status_before,
        "a duplicate torrent file must not restart metadata resolution"
    );
    for _ in 0..20 {
        coord.process_events();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        coord.state().torrents.len(),
        1,
        "late events must not resurrect a second row"
    );
    assert_eq!(
        coord.state().torrent(&info_hash).unwrap().download_dir,
        download_a,
        "a duplicate add must not claim the new folder"
    );

    let db_path = data_dir.join("library.sqlite3");
    coord.shutdown();
    drop(coord);
    let db = Database::open(&db_path).unwrap();
    let saved = db.list_torrents().unwrap();
    assert_eq!(saved.len(), 1, "one persisted row per infohash");
    assert_eq!(
        saved[0].download_directory,
        download_a.to_string_lossy(),
        "the persisted folder must stay the one the files live in"
    );
}

#[test]
fn engine_duplicate_reports_the_folder_the_files_live_in() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    fixture_source(&source, "movie.mp4");
    let fixture = create_torrent_fixture(&source, &tmp.path().join("movie.torrent"), None);
    let download_a = tmp.path().join("dl-a");
    let download_b = tmp.path().join("dl-b");
    let manager = TorrentManager::new(SessionConfig::local_test(
        download_a.clone(),
        Some(([127, 0, 0, 1], 0).into()),
    ))
    .unwrap();
    let params = || AddTorrentParams {
        disable_trackers: true,
        metadata_timeout: Duration::from_secs(10),
        ..Default::default()
    };

    let first = manager
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(fixture.torrent_path.clone()),
            &download_a,
            params(),
        )
        .expect("first add");
    assert_eq!(first.download_dir, download_a);

    // Same torrent again into a different folder: the engine answers with the
    // handle it already manages, which keeps writing to the first folder.
    let second = manager
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(fixture.torrent_path.clone()),
            &download_b,
            params(),
        )
        .expect("duplicate add");
    assert_eq!(second.info_hash, first.info_hash);
    assert_eq!(
        second.download_dir, download_a,
        "the reported folder must be the one the files are written to"
    );
    assert_eq!(manager.ids().len(), 1);
}

#[test]
fn a_magnet_for_an_unknown_torrent_still_adds_normally() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    fixture_source(&source, "other.mp4");
    let fixture = create_torrent_fixture(&source, &tmp.path().join("other.torrent"), None);
    let download_dir = tmp.path().join("dl");

    let mut coord =
        AppCoordinator::new_local_test(tmp.path().join("data"), download_dir.clone()).unwrap();
    // No peers and no tracker: metadata never resolves, which is fine — the
    // reuse shortcut must only fire for a torrent that is already known.
    //
    // The provisional row is created synchronously by the add path, so the
    // assertion is made before pumping events: on a machine where the magnet
    // fails fast (no DHT, sandboxed network) the failure event removes the
    // provisional row again, which says nothing about the reuse shortcut.
    coord.execute(Command::AddTorrent {
        reference: fixture.magnet.clone(),
        download_dir: Some(download_dir),
    });
    assert_eq!(coord.state().torrents.len(), 1, "no provisional row added");
    let view = &coord.state().torrents[0];
    assert_eq!(
        view.status,
        torrent_video_player::core::state::TorrentStatus::ResolvingMetadata
    );
    assert!(view.files.is_empty());
    assert!(view.info_hash.is_empty());
    assert!(
        coord
            .state()
            .notification
            .as_ref()
            .is_none_or(|note| !note.message.contains("already in your downloads")),
        "an unknown magnet must not be treated as a duplicate"
    );
    coord.shutdown();
}
