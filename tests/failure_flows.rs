mod common;

use common::{Seeder, create_torrent_fixture, generate_large_video, generate_video};
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::core::state::{PlaybackStatus, TorrentStatus};
use torrent_video_player::torrent::TorrentManager;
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

#[test]
fn removing_torrent_during_playback_stops_cleanly_and_keeps_files() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    let video = generate_large_video(&source_dir, "episode.mp4", 5.0);
    assert!(std::fs::metadata(&video).unwrap().len() > 500 * 1024);
    let fixture =
        create_torrent_fixture(&source_dir, &tmp.path().join("f.torrent"), Some(32 * 1024));
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);

    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("dl");
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir.clone()).unwrap();
    coordinator.set_initial_peers_for_test(vec![seeder.addr]);
    coordinator.ensure_headless_player_for_test().unwrap();
    // Keep the download partial while playback starts.
    coordinator.state_mut().settings.download_speed_limit_kbps = Some(128);

    coordinator.execute(Command::AddTorrent {
        reference: fixture.torrent_path.to_string_lossy().to_string(),
        download_dir: Some(download_dir.clone()),
    });

    let deadline = Instant::now() + Duration::from_secs(20);
    let (torrent_id, file_index, relative_path) = loop {
        coordinator.process_events();
        if let Some(view) = coordinator
            .state()
            .torrents
            .iter()
            .find(|t| !t.files.is_empty() && t.status != TorrentStatus::Failed)
            && let Some(file) = view.files.iter().find(|f| f.is_video)
        {
            break (view.id.clone(), file.file_index, file.relative_path.clone());
        }
        if Instant::now() > deadline {
            panic!("torrent never resolved: {:?}", coordinator.state().torrents);
        }
        std::thread::sleep(Duration::from_millis(25));
    };

    coordinator.execute(Command::PlayTorrent {
        torrent_id: torrent_id.clone(),
        file_index,
    });

    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        coordinator.process_events();
        let st = &coordinator.state().player;
        if matches!(
            st.status,
            PlaybackStatus::Playing | PlaybackStatus::Buffering
        ) && st.duration > 0.0
        {
            break;
        }
        if Instant::now() > deadline {
            panic!(
                "playback never started: player={:?} torrents={:?}",
                coordinator.state().player,
                coordinator.state().torrents
            );
        }
        std::thread::sleep(Duration::from_millis(30));
    }

    let downloaded_path = download_dir.join(&relative_path);
    wait_until(
        || downloaded_path.exists(),
        Duration::from_secs(5),
        "downloaded file to exist on disk",
    );
    let partial_len = std::fs::metadata(&downloaded_path).unwrap().len();

    coordinator.execute(Command::RemoveTorrent {
        torrent_id: torrent_id.clone(),
        delete_files: false,
    });
    coordinator.process_events();

    assert_eq!(coordinator.state().player.status, PlaybackStatus::Idle);
    assert!(
        coordinator
            .state()
            .torrents
            .iter()
            .all(|t| t.id != torrent_id),
        "torrent should be removed from state"
    );
    assert!(
        coordinator.state().notification.is_some(),
        "removal should report a notice"
    );
    assert!(
        downloaded_path.exists(),
        "removal without delete_files must keep downloaded data"
    );
    assert_eq!(
        std::fs::metadata(&downloaded_path).unwrap().len(),
        partial_len
    );

    coordinator.shutdown();
    seeder.stop();
}

#[test]
fn no_peers_metadata_resolution_times_out_cleanly() {
    let tmp = tempfile::tempdir().unwrap();
    let download_dir = tmp.path().join("dl");
    let manager = TorrentManager::new(SessionConfig::local_test(
        download_dir.clone(),
        Some(([127, 0, 0, 1], 0).into()),
    ))
    .unwrap();
    let magnet = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=NoPeers&tr=http://127.0.0.1:1/announce";
    let started = Instant::now();
    let result = manager.add_torrent_blocking(
        &TorrentInput::Magnet(magnet.to_string()),
        &download_dir,
        AddTorrentParams {
            disable_trackers: false,
            metadata_timeout: Duration::from_millis(600),
            ..Default::default()
        },
    );
    let err = match result {
        Ok(_) => panic!("no peers and unreachable tracker must fail cleanly"),
        Err(e) => e,
    };
    let msg = err.to_string().to_lowercase();
    assert!(
        msg.contains("timed out") || msg.contains("failed to add torrent"),
        "unexpected error: {msg}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "timeout took too long: {:?}",
        started.elapsed()
    );
}

#[test]
fn interrupted_download_without_graceful_pause_recovers() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    let video = generate_video(&source_dir, "abrupt.mp4", "mp4", 2.0, Some(1200));
    let original = std::fs::read(&video).unwrap();
    assert!(original.len() > 100 * 1024);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("abrupt.torrent"),
        Some(16 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let download_dir = tmp.path().join("dl");

    {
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
            "partial progress before abrupt drop",
        );
        // Drop without pausing or calling shutdown, like a terminated process.
    }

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
                metadata_timeout: Duration::from_secs(5),
                ..Default::default()
            },
        )
        .unwrap();
    let id = added.info_hash.clone();
    manager.select_file(&id, 0).unwrap();
    manager.start_download(&id).unwrap();
    wait_until(
        || manager.stats(&id).map(|s| s.finished).unwrap_or(false),
        Duration::from_secs(20),
        "download completion after abrupt drop",
    );
    let output = manager.output_path(&id, 0).unwrap();
    assert_eq!(std::fs::read(output).unwrap(), original);
    seeder.stop();
}

#[test]
fn blocked_output_path_reports_storage_error_cleanly() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "blocked.mp4", "mp4", 1.0, None);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("blocked.torrent"),
        Some(8 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let download_dir = tmp.path().join("dl");
    std::fs::create_dir_all(&download_dir).unwrap();
    // Occupy the output path with a directory before the torrent is added.
    std::fs::create_dir(download_dir.join("blocked.mp4")).unwrap();

    let manager = TorrentManager::new(SessionConfig::local_test(
        download_dir.clone(),
        Some(([127, 0, 0, 1], 0).into()),
    ))
    .unwrap();
    let add_result = manager.add_torrent_blocking(
        &TorrentInput::TorrentFile(fixture.torrent_path.clone()),
        &download_dir,
        AddTorrentParams {
            initial_peers: Some(vec![seeder.addr]),
            disable_trackers: true,
            metadata_timeout: Duration::from_secs(5),
            ..Default::default()
        },
    );
    match add_result {
        Err(e) => {
            // Storage error surfaced as a normal error, no panic.
            assert!(!e.to_string().is_empty());
        }
        Ok(added) => {
            let id = added.info_hash.clone();
            manager.select_file(&id, 0).unwrap();
            manager.start_download(&id).unwrap();
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut surfaced_error = false;
            loop {
                let (status, view) = manager.status_and_stats(&id).unwrap();
                if view.error.is_some() || status == TorrentStatus::Failed {
                    surfaced_error = true;
                    break;
                }
                assert!(
                    !manager.stats(&id).map(|s| s.finished).unwrap_or(false),
                    "blocked output path must not report completion"
                );
                if Instant::now() > deadline {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            assert!(
                surfaced_error,
                "blocked output path must surface a storage error instead of stalling silently"
            );
            let _ = manager.remove_torrent(&id, false);
        }
    }
    seeder.stop();
}

#[test]
fn resume_recovers_failed_torrent_with_errored_handle() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    let video = generate_video(&source_dir, "blocked.mp4", "mp4", 1.0, None);
    let original = std::fs::read(&video).unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("blocked.torrent"),
        Some(8 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let download_dir = tmp.path().join("dl");
    std::fs::create_dir_all(&download_dir).unwrap();
    // Occupy the output path with a directory so the engine enters its fatal
    // error state when the download starts.
    std::fs::create_dir(download_dir.join("blocked.mp4")).unwrap();

    let data_dir = tmp.path().join("data");
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir.clone()).unwrap();
    // This test exercises download/resume, not automatic cleanup.
    coordinator.state_mut().settings.keep_downloaded_files = true;
    coordinator.set_initial_peers_for_test(vec![seeder.addr]);
    coordinator.execute(Command::AddTorrent {
        reference: fixture.torrent_path.to_string_lossy().to_string(),
        download_dir: Some(download_dir.clone()),
    });

    let deadline = Instant::now() + Duration::from_secs(20);
    let torrent_id = loop {
        coordinator.process_events();
        if let Some(view) = coordinator
            .state()
            .torrents
            .iter()
            .find(|t| !t.files.is_empty() && t.status != TorrentStatus::Failed)
        {
            let id = view.id.clone();
            let file_index = view.files.iter().find(|f| f.is_video).unwrap().file_index;
            coordinator.execute(Command::SelectFile {
                torrent_id: id.clone(),
                file_index,
            });
            coordinator.execute(Command::StartDownload {
                torrent_id: id.clone(),
            });
            break id;
        }
        assert!(Instant::now() < deadline, "torrent never resolved");
        std::thread::sleep(Duration::from_millis(25));
    };

    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        coordinator.process_events();
        if let Some(view) = coordinator.state().torrent(&torrent_id)
            && view.status == TorrentStatus::Failed
        {
            assert!(
                view.error.is_some(),
                "failed torrent should expose an error"
            );
            break;
        }
        assert!(Instant::now() < deadline, "torrent never failed");
        std::thread::sleep(Duration::from_millis(25));
    }

    // Remove the obstacle, then use the same Resume action the Home screen
    // offers for failed downloads.
    std::fs::remove_dir(download_dir.join("blocked.mp4")).unwrap();
    coordinator.execute(Command::ResumeDownload {
        torrent_id: torrent_id.clone(),
    });

    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        coordinator.process_events();
        if let Some(view) = coordinator.state().torrent(&torrent_id) {
            if view.status == TorrentStatus::Completed {
                break;
            }
            if view.status == TorrentStatus::Failed {
                panic!("resume did not recover: {:?}", view.error);
            }
        }
        assert!(Instant::now() < deadline, "resume did not complete");
        std::thread::sleep(Duration::from_millis(25));
    }
    let output = download_dir.join("blocked.mp4");
    assert_eq!(std::fs::read(output).unwrap(), original);
    coordinator.shutdown();
    seeder.stop();
}
