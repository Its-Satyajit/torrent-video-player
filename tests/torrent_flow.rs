mod common;

use common::{Seeder, create_torrent_fixture, generate_video};
use std::time::{Duration, Instant};
use torrent_video_player::core::events::AppEvent;
use torrent_video_player::core::state::TorrentStatus;
use torrent_video_player::torrent::metadata::{TorrentInput, parse_torrent_input};
use torrent_video_player::torrent::session::{AddTorrentParams, SessionConfig};
use torrent_video_player::torrent::{TorrentManager, TorrentSession};

fn wait_until(mut condition: impl FnMut() -> bool, timeout: Duration, what: &str) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("timed out waiting for {what}");
}

/// Pieces are 4 KiB and files are concatenated in the torrent, so a piece can
/// straddle the last selected file and an unselected one. The engine then has
/// to write that piece, which may create the unselected file with a few bytes.
/// Whether it happens depends on the encoded size of the generated fixtures, so
/// the assertion is that the unselected file is never downloaded in full.
fn assert_not_fully_downloaded(progress: u64, size: u64) {
    assert!(
        progress < size,
        "unselected file must not be downloaded in full: {progress} of {size} bytes"
    );
}

#[test]
fn active_download_pause_stops_progress_and_resume_completes() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    let video = generate_video(&source_dir, "pause.mp4", "mp4", 2.0, Some(800));
    let original = std::fs::read(&video).unwrap();
    assert!(
        original.len() > 100 * 1024,
        "fixture must be large enough to observe partial progress"
    );
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("pause.torrent"),
        Some(16 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let download_dir = tmp.path().join("dl");
    let manager = TorrentManager::new(SessionConfig::local_test(
        download_dir.clone(),
        Some(([127, 0, 0, 1], 0).into()),
    ))
    .unwrap();
    let added = manager
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(fixture.torrent_path.clone()),
            &download_dir,
            AddTorrentParams {
                initial_peers: Some(vec![seeder.addr]),
                disable_trackers: true,
                ratelimits: librqbit::limits::LimitsConfig {
                    download_bps: std::num::NonZeroU32::new(32 * 1024),
                    upload_bps: None,
                },
                metadata_timeout: Duration::from_secs(5),
            },
        )
        .unwrap();
    let id = added.info_hash.clone();
    let file_idx = added.files[0].file_index;
    manager.select_file(&id, file_idx).unwrap();
    manager.start_download(&id).unwrap();

    wait_until(
        || {
            manager
                .stats(&id)
                .map(|s| s.progress_bytes > 0 && s.progress_bytes < s.total_bytes)
                .unwrap_or(false)
        },
        Duration::from_secs(10),
        "partial progress before active pause",
    );

    manager.pause_download(&id).unwrap();
    wait_until(
        || {
            manager
                .status_and_stats(&id)
                .map(|(status, stats)| status == TorrentStatus::Paused && !stats.finished)
                .unwrap_or(false)
        },
        Duration::from_secs(5),
        "paused status while incomplete",
    );
    std::thread::sleep(Duration::from_millis(150));
    let paused_progress = manager.stats(&id).unwrap().progress_bytes;
    assert!(paused_progress > 0);
    assert!(paused_progress < original.len() as u64);
    std::thread::sleep(Duration::from_millis(600));
    let after_wait = manager.stats(&id).unwrap().progress_bytes;
    assert_eq!(
        after_wait, paused_progress,
        "paused download must not continue receiving pieces"
    );

    manager.start_download(&id).unwrap();
    wait_until(
        || manager.stats(&id).map(|s| s.finished).unwrap_or(false),
        Duration::from_secs(20),
        "download completion after resume",
    );
    let (status, stats) = manager.status_and_stats(&id).unwrap();
    assert_eq!(status, TorrentStatus::Completed);
    assert!(stats.finished);
    let output = manager.output_path(&id, file_idx).unwrap();
    assert_eq!(std::fs::read(output).unwrap(), original);
    manager.remove_torrent(&id, false).unwrap();
    seeder.stop();
}

#[test]
fn metadata_inspection_file_selection_and_download() {
    let tmp = tempfile::tempdir().unwrap();
    let fixture_dir = tmp.path().join("source");
    std::fs::create_dir_all(fixture_dir.join("Show/Season1")).unwrap();
    let video_path = generate_video(
        &fixture_dir.join("Show/Season1"),
        "episode1.mp4",
        "mp4",
        1.0,
        None,
    );
    let extras = fixture_dir.join("Show/extras.bin");
    std::fs::write(&extras, vec![0xABu8; 128 * 1024]).unwrap();

    let torrent_path = tmp.path().join("show.torrent");
    let fixture = create_torrent_fixture(&fixture_dir, &torrent_path, Some(4 * 1024));
    let original_video = std::fs::read(&video_path).unwrap();

    let seeder = Seeder::start(&fixture_dir, fixture.torrent_bytes.clone(), true);
    // Metadata resolution from local .torrent.
    let download_dir = tmp.path().join("downloads");
    let manager = TorrentManager::new(SessionConfig::local_test(
        download_dir.clone(),
        Some(([127, 0, 0, 1], 0).into()),
    ))
    .unwrap();
    let added = manager
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(torrent_path.clone()),
            &download_dir,
            AddTorrentParams {
                initial_peers: Some(vec![seeder.addr]),
                disable_trackers: true,
                metadata_timeout: Duration::from_secs(5),
                ..Default::default()
            },
        )
        .unwrap();
    let entries: Vec<_> = std::fs::read_dir(&download_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert!(
        entries.is_empty(),
        "adding a torrent must not create files or directories before selection: {entries:?}"
    );
    assert_eq!(added.info_hash, fixture.info_hash);
    assert_eq!(added.files.len(), 2);
    // `relative_path` is always `/`-separated; the fixture path is native.
    assert_eq!(
        added.files[0].relative_path,
        fixture.files[0].0.to_string_lossy().replace('\\', "/")
    );
    assert!(added.files.iter().all(|f| !f.relative_path.contains("..")));
    let extras_idx = added
        .files
        .iter()
        .find(|f| f.relative_path.ends_with("extras.bin"))
        .expect("unselected fixture file")
        .file_index;
    let video_idx = added
        .files
        .iter()
        .find(|f| f.relative_path.ends_with("episode1.mp4"))
        .expect("video candidate identified")
        .file_index;
    assert!(added.files.iter().any(|f| f.is_video));
    assert_eq!(
        added.files.iter().map(|f| f.size).sum::<u64>(),
        fixture.files.iter().map(|f| f.1).sum::<u64>()
    );

    // Select only the video and download it from the local seeder.
    let id = added.info_hash.clone();
    manager.select_file(&id, video_idx).unwrap();
    manager.start_download(&id).unwrap();

    wait_until(
        || manager.stats(&id).map(|s| s.finished).unwrap_or(false),
        Duration::from_secs(15),
        "video download completion",
    );
    let (status, stats) = manager.status_and_stats(&id).unwrap();
    assert_eq!(status, TorrentStatus::Completed);
    assert!(stats.finished);
    assert!(stats.progress_bytes > 0);
    let stats_raw = manager.stats(&id).unwrap();
    assert!(stats_raw.file_progress[video_idx] > 0);
    assert_not_fully_downloaded(
        stats_raw.file_progress[extras_idx],
        added.files[extras_idx].size,
    );
    assert_eq!(
        manager.handle(&id).unwrap().only_files(),
        Some(vec![video_idx])
    );

    let downloaded = manager.output_path(&id, video_idx).unwrap();
    assert_eq!(
        std::fs::read(&downloaded).unwrap(),
        original_video,
        "downloaded video must match source bytes"
    );
    // Unselected files must never be downloaded in full, whatever the engine
    // had to write for a straddling piece.
    let downloaded_extras = download_dir.join("Show/extras.bin");
    if let Ok(bytes) = std::fs::read(&downloaded_extras) {
        assert_ne!(
            bytes,
            std::fs::read(&extras).unwrap(),
            "unselected file must not be written in full"
        );
    }

    // Pause/resume lifecycle.
    manager.pause_download(&id).unwrap();
    let paused = manager.status_and_stats(&id).unwrap().0;
    assert_eq!(paused, TorrentStatus::Completed);
    manager.start_download(&id).unwrap();

    // Remove preserves data unless deletion requested.
    manager.remove_torrent(&id, false).unwrap();
    assert!(downloaded.exists(), "removal must preserve downloaded data");

    // Adding again and removing with delete_files=true removes data.
    let manager2 = TorrentManager::new(SessionConfig::local_test(
        download_dir.clone(),
        Some(([127, 0, 0, 1], 0).into()),
    ))
    .unwrap();
    let added2 = manager2
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(torrent_path.clone()),
            &download_dir,
            AddTorrentParams {
                initial_peers: Some(vec![seeder.addr]),
                disable_trackers: true,
                metadata_timeout: Duration::from_secs(5),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(added2.info_hash, id);
    manager2.remove_torrent(&id, true).unwrap();
    assert!(
        !downloaded.exists(),
        "explicit deletion should remove files"
    );
    seeder.stop();
}

#[test]
fn magnet_metadata_resolves_from_local_peer() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    let path = generate_video(&source_dir, "movie.mp4", "mp4", 1.0, None);
    assert!(path.exists());
    let fixture = create_torrent_fixture(&source_dir, &tmp.path().join("m.torrent"), None);
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);

    let input = parse_torrent_input(&fixture.magnet).unwrap();
    assert!(matches!(input, TorrentInput::Magnet(_)));
    let manager =
        TorrentManager::new(SessionConfig::local_test(tmp.path().join("dl"), None)).unwrap();
    let added = manager
        .add_torrent_blocking(
            &input,
            &tmp.path().join("dl"),
            AddTorrentParams {
                initial_peers: Some(vec![seeder.addr]),
                disable_trackers: true,
                metadata_timeout: Duration::from_secs(10),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(added.info_hash, fixture.info_hash);
    assert_eq!(added.files.len(), 1);
    assert!(added.files[0].is_video);
    seeder.stop();
}

#[test]
fn invalid_and_malformed_torrent_inputs_fail_cleanly() {
    let tmp = tempfile::tempdir().unwrap();
    let bad = tmp.path().join("bad.torrent");
    std::fs::write(&bad, b"not a bencoded torrent").unwrap();
    let manager =
        TorrentManager::new(SessionConfig::local_test(tmp.path().join("dl"), None)).unwrap();
    let err = manager
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(bad.clone()),
            &tmp.path().join("dl"),
            AddTorrentParams {
                metadata_timeout: Duration::from_secs(2),
                ..Default::default()
            },
        )
        .err()
        .expect("malformed torrent must fail");
    assert!(err.to_string().contains("torrent"));

    // Invalid magnet/URL validation.
    assert!(parse_torrent_input("magnet:?dn=nohash").is_err());
    assert!(parse_torrent_input("ftp://example.com/x.torrent").is_err());
    assert!(parse_torrent_input("   ").is_err());
}

#[test]
fn remote_http_torrent_url_is_fetched_with_size_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "remote.mp4", "mp4", 1.0, None);
    let fixture = create_torrent_fixture(&source_dir, &tmp.path().join("r.torrent"), None);
    let bytes = fixture.torrent_bytes.clone();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        for _ in 0..3 {
            if let Ok((mut stream, _)) = listener.accept() {
                use std::io::{Read, Write};
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/x-bittorrent\r\nConnection: close\r\n\r\n",
                    bytes.len()
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.write_all(&bytes);
                let _ = stream.flush();
            }
        }
    });
    let url = format!("http://{addr}/file.torrent");
    let input = parse_torrent_input(&url).unwrap();
    assert!(matches!(input, TorrentInput::Url(_)));
    let session =
        TorrentSession::new(SessionConfig::local_test(tmp.path().join("dl"), None)).unwrap();
    let added = session
        .block_on(session.add_paused(
            &input,
            &tmp.path().join("dl"),
            AddTorrentParams {
                metadata_timeout: Duration::from_secs(5),
                ..Default::default()
            },
        ))
        .unwrap();
    assert_eq!(added.info_hash, fixture.info_hash);
    drop(server);
}

#[test]
fn malformed_piece_is_not_considered_complete() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    let video = generate_video(&source_dir, "integrity.mp4", "mp4", 1.0, None);
    let _fixture =
        create_torrent_fixture(&source_dir, &tmp.path().join("i.torrent"), Some(8 * 1024));

    // Simulate an existing destination file with a corrupted byte before the
    // engine verifies it. The engine must not mark it complete merely because
    // the file length matches.
    let download_dir = tmp.path().join("dl");
    std::fs::create_dir_all(&download_dir).unwrap();
    let mut corrupted = std::fs::read(&video).unwrap();
    let mid = corrupted.len() / 2;
    corrupted[mid] ^= 0xff;
    std::fs::write(download_dir.join("integrity.mp4"), &corrupted).unwrap();

    let manager =
        TorrentManager::new(SessionConfig::local_test(download_dir.clone(), None)).unwrap();
    let added = manager
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(tmp.path().join("i.torrent")),
            &download_dir,
            AddTorrentParams {
                metadata_timeout: Duration::from_secs(5),
                ..Default::default()
            },
        )
        .unwrap();
    let (status, stats) = manager.status_and_stats(&added.info_hash).unwrap();
    assert!(
        !stats.finished,
        "corrupted file must not be marked finished"
    );
    assert_ne!(status, TorrentStatus::Completed);
}

#[test]
fn resolve_events_report_metadata_and_failures() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "event.mp4", "mp4", 1.0, None);
    let fixture = create_torrent_fixture(&source_dir, &tmp.path().join("e.torrent"), None);
    let manager =
        TorrentManager::new(SessionConfig::local_test(tmp.path().join("dl"), None)).unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<AppEvent>();
    manager.spawn_resolve(
        "req-1".into(),
        TorrentInput::TorrentFile(fixture.torrent_path.clone()),
        fixture.torrent_path.to_string_lossy().to_string(),
        tmp.path().join("dl"),
        AddTorrentParams {
            metadata_timeout: Duration::from_secs(5),
            ..Default::default()
        },
        tx.clone(),
    );
    let mut resolved = false;
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(event) = rx.try_recv()
            && let AppEvent::TorrentMetadataResolved { id, files, .. } = event
        {
            assert_eq!(id, fixture.info_hash);
            assert_eq!(files.len(), 1);
            resolved = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(resolved, "expected TorrentMetadataResolved event");

    // Malformed torrent reports a failure event instead of panicking.
    let bad = tmp.path().join("bad.torrent");
    std::fs::write(&bad, b"broken").unwrap();
    manager.spawn_resolve(
        "req-2".into(),
        TorrentInput::TorrentFile(bad.clone()),
        bad.to_string_lossy().to_string(),
        tmp.path().join("dl"),
        AddTorrentParams {
            metadata_timeout: Duration::from_secs(2),
            ..Default::default()
        },
        tx,
    );
    let mut failed = false;
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(event) = rx.try_recv()
            && let AppEvent::TorrentResolveFailed {
                request_id, error, ..
            } = event
            && request_id == "req-2"
        {
            assert!(!error.is_empty());
            failed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(failed, "expected TorrentResolveFailed event");
}

#[test]
fn incomplete_download_recovers_after_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    let video = common::generate_large_video(&source_dir, "recover.mp4", 2.0);
    let original = std::fs::read(&video).unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("rec.torrent"),
        Some(16 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let download_dir = tmp.path().join("dl");

    let id = {
        let manager = TorrentManager::new(SessionConfig::local_test(
            download_dir.clone(),
            Some(([127, 0, 0, 1], 0).into()),
        ))
        .unwrap();
        let added = manager
            .add_torrent_blocking(
                &TorrentInput::TorrentFile(fixture.torrent_path.clone()),
                &download_dir,
                AddTorrentParams {
                    initial_peers: Some(vec![seeder.addr]),
                    disable_trackers: true,
                    ratelimits: librqbit::limits::LimitsConfig {
                        download_bps: std::num::NonZeroU32::new(32 * 1024),
                        upload_bps: None,
                    },
                    metadata_timeout: Duration::from_secs(5),
                },
            )
            .unwrap();
        let id = added.info_hash.clone();
        manager.select_file(&id, 0).unwrap();
        manager.start_download(&id).unwrap();
        wait_until(
            || {
                manager
                    .stats(&id)
                    .map(|s| s.progress_bytes > 0 && s.progress_bytes < s.total_bytes)
                    .unwrap_or(false)
            },
            Duration::from_secs(10),
            "partial progress before restart",
        );
        manager.pause_download(&id).unwrap();
        id
    };

    // New "process": new session over the same download directory.
    let manager2 = TorrentManager::new(SessionConfig::local_test(
        download_dir.clone(),
        Some(([127, 0, 0, 1], 0).into()),
    ))
    .unwrap();
    let added2 = manager2
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(fixture.torrent_path.clone()),
            &download_dir,
            AddTorrentParams {
                initial_peers: Some(vec![seeder.addr]),
                disable_trackers: true,
                metadata_timeout: Duration::from_secs(5),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(added2.info_hash, id);
    manager2.select_file(&id, 0).unwrap();
    manager2.start_download(&id).unwrap();
    wait_until(
        || manager2.stats(&id).map(|s| s.finished).unwrap_or(false),
        Duration::from_secs(20),
        "recovered download completion",
    );
    let output = manager2.output_path(&id, 0).unwrap();
    assert_eq!(std::fs::read(output).unwrap(), original);
    seeder.stop();
}

#[test]
fn adding_torrent_preserves_existing_unselected_files() {
    let tmp = tempfile::tempdir().unwrap();
    let fixture_dir = tmp.path().join("source");
    std::fs::create_dir_all(fixture_dir.join("Show")).unwrap();
    generate_video(&fixture_dir.join("Show"), "movie.mp4", "mp4", 1.0, None);
    let extras = fixture_dir.join("Show/extras.bin");
    std::fs::write(&extras, vec![0xABu8; 16 * 1024]).unwrap();
    let fixture = create_torrent_fixture(
        &fixture_dir,
        &tmp.path().join("preserve.torrent"),
        Some(4 * 1024),
    );
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(download_dir.join("Show")).unwrap();
    let existing = download_dir.join("Show/extras.bin");
    let marker = vec![0x5Au8; 64 * 1024];
    std::fs::write(&existing, &marker).unwrap();

    let manager =
        TorrentManager::new(SessionConfig::local_test(download_dir.clone(), None)).unwrap();
    let added = manager
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(fixture.torrent_path.clone()),
            &download_dir,
            AddTorrentParams {
                metadata_timeout: Duration::from_secs(5),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(added.info_hash, fixture.info_hash);
    assert_eq!(
        std::fs::read(&existing).unwrap(),
        marker,
        "existing unrelated/unselected file must not be resized or truncated"
    );
    manager.remove_torrent(&added.info_hash, false).unwrap();
}

#[test]
fn invalid_torrent_path_fails_without_creating_files_or_leaking_handle() {
    let tmp = tempfile::tempdir().unwrap();
    let fixture_dir = tmp.path().join("source");
    std::fs::create_dir_all(&fixture_dir).unwrap();
    std::fs::write(fixture_dir.join("CON"), b"reserved name").unwrap();
    let fixture = create_torrent_fixture(
        &fixture_dir,
        &tmp.path().join("reserved.torrent"),
        Some(1024),
    );
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&download_dir).unwrap();
    let manager =
        TorrentManager::new(SessionConfig::local_test(download_dir.clone(), None)).unwrap();
    let result = manager.add_torrent_blocking(
        &TorrentInput::TorrentFile(fixture.torrent_path.clone()),
        &download_dir,
        AddTorrentParams {
            metadata_timeout: Duration::from_secs(5),
            ..Default::default()
        },
    );
    assert!(result.is_err(), "reserved device filename must be rejected");
    assert!(
        std::fs::read_dir(&download_dir).unwrap().next().is_none(),
        "rejected torrent must not create files or directories"
    );
    let key = librqbit::api::TorrentIdOrHash::parse(&fixture.info_hash).unwrap();
    assert!(
        manager.session().session().get(key).is_none(),
        "rejected torrent must not remain registered in the session"
    );
}

#[test]
#[cfg(unix)]
fn readonly_download_directory_reports_error() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "ro.mp4", "mp4", 1.0, None);
    let fixture = create_torrent_fixture(&source_dir, &tmp.path().join("ro.torrent"), None);
    let ro_dir = tmp.path().join("readonly");
    std::fs::create_dir_all(&ro_dir).unwrap();
    let mut perms = std::fs::metadata(&ro_dir).unwrap().permissions();
    perms.set_mode(0o555);
    std::fs::set_permissions(&ro_dir, perms).unwrap();

    let manager = TorrentManager::new(SessionConfig::local_test(ro_dir.clone(), None)).unwrap();
    let result = manager.add_torrent_blocking(
        &TorrentInput::TorrentFile(fixture.torrent_path),
        &ro_dir,
        AddTorrentParams {
            metadata_timeout: Duration::from_secs(3),
            ..Default::default()
        },
    );

    let mut perms = std::fs::metadata(&ro_dir).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&ro_dir, perms).unwrap();
    if nix_is_root() {
        return;
    }
    assert!(
        result.is_err(),
        "read-only download dir should fail cleanly"
    );
}

#[cfg(unix)]
fn nix_is_root() -> bool {
    std::process::Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim() == "0")
        .unwrap_or(false)
}

#[test]
fn multiple_selected_files_download_and_unselected_stay_absent() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("source");
    let video_a = generate_video(
        &source_dir.join("Season1"),
        "episode1.mp4",
        "mp4",
        1.0,
        Some(400),
    );
    let video_b = generate_video(
        &source_dir.join("Season1"),
        "episode2.mp4",
        "mp4",
        1.0,
        Some(400),
    );
    let extras = source_dir.join("Season1/extras.bin");
    std::fs::write(&extras, vec![0x5Au8; 128 * 1024]).unwrap();
    let original_a = std::fs::read(&video_a).unwrap();
    let original_b = std::fs::read(&video_b).unwrap();

    let torrent_path = tmp.path().join("multi.torrent");
    let fixture = create_torrent_fixture(&source_dir, &torrent_path, Some(4 * 1024));
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let download_dir = tmp.path().join("downloads");
    let manager = TorrentManager::new(SessionConfig::local_test(
        download_dir.clone(),
        Some(([127, 0, 0, 1], 0).into()),
    ))
    .unwrap();
    let added = manager
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(torrent_path),
            &download_dir,
            AddTorrentParams {
                initial_peers: Some(vec![seeder.addr]),
                disable_trackers: true,
                metadata_timeout: Duration::from_secs(5),
                ..Default::default()
            },
        )
        .unwrap();
    let id = added.info_hash.clone();
    let idx_a = added
        .files
        .iter()
        .find(|f| f.relative_path.ends_with("episode1.mp4"))
        .unwrap()
        .file_index;
    let idx_b = added
        .files
        .iter()
        .find(|f| f.relative_path.ends_with("episode2.mp4"))
        .unwrap()
        .file_index;
    let idx_extras = added
        .files
        .iter()
        .find(|f| f.relative_path.ends_with("extras.bin"))
        .unwrap()
        .file_index;
    assert!(added.files.iter().all(|f| !f.selected));

    manager.select_files(&id, &[idx_a, idx_b]).unwrap();
    let mut only = manager.handle(&id).unwrap().only_files().unwrap();
    only.sort_unstable();
    let mut expected = vec![idx_a, idx_b];
    expected.sort_unstable();
    assert_eq!(only, expected);
    manager.start_download(&id).unwrap();

    wait_until(
        || manager.stats(&id).map(|s| s.finished).unwrap_or(false),
        Duration::from_secs(20),
        "multi-file download completion",
    );
    let (status, stats) = manager.status_and_stats(&id).unwrap();
    assert_eq!(status, TorrentStatus::Completed);
    assert!(stats.finished);
    let stats_raw = manager.stats(&id).unwrap();
    assert!(stats_raw.file_progress[idx_a] > 0);
    assert!(stats_raw.file_progress[idx_b] > 0);
    assert_not_fully_downloaded(
        stats_raw.file_progress[idx_extras],
        added.files[idx_extras].size,
    );
    assert_eq!(
        std::fs::read(download_dir.join("Season1/episode1.mp4")).unwrap(),
        original_a
    );
    assert_eq!(
        std::fs::read(download_dir.join("Season1/episode2.mp4")).unwrap(),
        original_b
    );
    if let Ok(bytes) = std::fs::read(download_dir.join("Season1/extras.bin")) {
        assert_ne!(
            bytes,
            std::fs::read(&extras).unwrap(),
            "unselected file must not be written in full"
        );
    }
    manager.remove_torrent(&id, false).unwrap();
    seeder.stop();
}

/// Resuming a torrent that another caller just made live must not fail: the
/// artwork fetcher and playback both unpause the same handle, and losing that
/// race used to abort the fetch ("torrent is already live").
#[test]
fn resuming_a_torrent_that_someone_else_made_live_is_not_an_error() {
    use common::create_torrent_fixture;
    use torrent_video_player::torrent::manager::TorrentManager;
    use torrent_video_player::torrent::metadata::TorrentInput;
    use torrent_video_player::torrent::session::{AddTorrentParams, SessionConfig};

    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    std::fs::create_dir_all(&source_dir).unwrap();
    std::fs::write(source_dir.join("clip.mp4"), vec![0x22u8; 96 * 1024]).unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("clip.torrent"),
        Some(16 * 1024),
    );
    let download_dir = tmp.path().join("dl");
    let manager =
        TorrentManager::new(SessionConfig::local_test(download_dir.clone(), None)).unwrap();
    let added = manager
        .add_torrent_blocking(
            &TorrentInput::TorrentFile(fixture.torrent_path.clone()),
            &download_dir,
            AddTorrentParams {
                disable_trackers: true,
                ..Default::default()
            },
        )
        .expect("add torrent");

    // Several callers unpause the same paused handle at once; exactly one wins
    // the race and the rest must still report success.
    for round in 0..5 {
        manager.pause_download(&added.info_hash).expect("pause");
        let results: Vec<_> = (0..8)
            .map(|_| {
                let manager = manager.clone();
                let id = added.info_hash.clone();
                std::thread::spawn(move || {
                    let handle = manager.handle(&id).expect("handle");
                    manager
                        .session()
                        .block_on(manager.session().unpause(&handle))
                })
            })
            .collect();
        for result in results {
            result
                .join()
                .expect("unpause thread")
                .unwrap_or_else(|error| panic!("round {round}: unpause failed: {error}"));
        }
    }
}
