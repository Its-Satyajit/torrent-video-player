mod common;

use common::{
    Seeder, create_torrent_fixture, generate_large_video, generate_mp4_moov_at_end, generate_video,
};
use librqbit::limits::LimitsConfig;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};
use torrent_video_player::core::state::{PlaybackStatus, TorrentStatus};
use torrent_video_player::playback::PlayerController;
use torrent_video_player::streaming::VideoSource;
use torrent_video_player::streaming::cancellation::Cancellation;
use torrent_video_player::streaming::stream::blocking_read;
use torrent_video_player::torrent::session::{AddTorrentParams, SessionConfig};
use torrent_video_player::torrent::{TorrentInput, TorrentManager};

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
fn incomplete_stream_reads_seek_waits_and_cancellation() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    // ~250-400 KB video with small pieces.
    let video = generate_video(&source_dir, "stream.mp4", "mp4", 2.0, Some(1200));
    let original = std::fs::read(&video).unwrap();
    assert!(
        original.len() > 100 * 1024,
        "fixture should be large enough"
    );
    let fixture =
        create_torrent_fixture(&source_dir, &tmp.path().join("s.torrent"), Some(16 * 1024));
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
                ratelimits: LimitsConfig {
                    download_bps: NonZeroU32::new(32 * 1024),
                    upload_bps: None,
                },
                metadata_timeout: Duration::from_secs(5),
            },
        )
        .unwrap();
    let id = added.info_hash.clone();
    let file_idx = added.files[0].file_index;
    let total = added.files[0].size;
    manager.select_file(&id, file_idx).unwrap();
    manager.start_download(&id).unwrap();

    // Wait for some data, then pause the download so most of the file is missing.
    wait_until(
        || {
            manager
                .stats(&id)
                .map(|s| s.progress_bytes > 0 && s.progress_bytes < s.total_bytes)
                .unwrap_or(false)
        },
        Duration::from_secs(10),
        "partial download progress",
    );
    manager.pause_download(&id).unwrap();
    let progress = manager.stats(&id).unwrap().progress_bytes;
    assert!(progress < total, "download must not be complete yet");

    let (source, len) = manager
        .open_video_source_blocking(&id, file_idx, "stream test".into())
        .unwrap();
    assert_eq!(len, original.len() as u64);

    let rt = tokio::runtime::Runtime::new().unwrap();
    // Random access on downloaded data works.
    let head = rt.block_on(async {
        tokio::time::timeout(Duration::from_secs(2), source.read_at(0, 512))
            .await
            .expect("first read should be available")
            .unwrap()
    });
    assert_eq!(&head[..], &original[..512]);
    let mid_offset = 0u64; // alias sanity
    let _ = mid_offset;
    assert_eq!(rt.block_on(source.size()).unwrap(), original.len() as u64);

    // Seeking to missing data waits instead of returning garbage or EOF.
    // librqbit prioritizes first/last pieces of a file, so pick a middle offset.
    let missing_offset = len / 2;
    let missing = rt.block_on(async {
        tokio::time::timeout(
            Duration::from_millis(400),
            source.read_at(missing_offset, 512),
        )
        .await
    });
    assert!(missing.is_err(), "read of missing piece should block");

    // Cancellation releases a blocked read quickly.
    let runtime_handle = manager.session().runtime_handle();
    let source_thread = source.clone();
    let cancellation = Cancellation::new();
    let cancel_thread = cancellation.clone();
    let handle = std::thread::spawn(move || {
        blocking_read(
            &source_thread,
            &runtime_handle,
            missing_offset,
            512,
            &cancel_thread.token(),
        )
    });
    std::thread::sleep(Duration::from_millis(200));
    let started = Instant::now();
    cancellation.cancel();
    let result = handle.join().unwrap();
    assert!(
        result.is_err(),
        "cancelled read must return an error, got {result:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(2));

    // Resume download: the previously missing read now succeeds with correct data.
    manager.start_download(&id).unwrap();
    let tail = rt.block_on(async {
        tokio::time::timeout(Duration::from_secs(15), source.read_at(missing_offset, 512))
            .await
            .expect("waiting read should resume once pieces arrive")
            .unwrap()
    });
    let expected_tail = &original[missing_offset as usize..missing_offset as usize + 512];
    assert_eq!(&tail[..], expected_tail);

    wait_until(
        || manager.stats(&id).map(|s| s.finished).unwrap_or(false),
        Duration::from_secs(15),
        "stream download completion",
    );
    assert_eq!(
        manager.status_and_stats(&id).unwrap().0,
        TorrentStatus::Completed
    );

    // Read a random offset from the completed file.
    let random = rt
        .block_on(source.read_at((len / 3).max(128), 2048))
        .unwrap();
    let off = (len / 3).max(128) as usize;
    assert_eq!(&random[..], &original[off..off + random.len()]);
    rt.block_on(source.close()).unwrap();
    seeder.stop();
}

#[test]
fn mpv_streams_torrent_before_completion_and_keeps_downloading() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    let video = generate_large_video(&source_dir, "play.mp4", 4.0);
    let original_len = std::fs::metadata(&video).unwrap().len();
    assert!(original_len > 500 * 1024, "fixture should be >500KB");
    let fixture =
        create_torrent_fixture(&source_dir, &tmp.path().join("p.torrent"), Some(32 * 1024));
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
                ratelimits: LimitsConfig {
                    download_bps: NonZeroU32::new(180 * 1024),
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

    let (source, len) = manager
        .open_video_source_blocking(&id, file_idx, "torrent mp4".into())
        .unwrap();
    let mut player = PlayerController::new();
    let registry = player.stream_registry().clone();
    let token = registry.register(source, len, manager.session().runtime_handle());
    player.ensure_headless_backend(70.0).unwrap();
    player
        .open_registered_stream(
            &token,
            len,
            "play.mp4".into(),
            Some(id.clone()),
            Some(file_idx),
        )
        .unwrap();
    player.play().unwrap();

    let deadline = Instant::now() + Duration::from_secs(20);
    let mut played_before_completion = false;
    loop {
        player.process_events();
        let stats = manager.stats(&id).unwrap();
        if matches!(
            player.state().status,
            PlaybackStatus::Playing | PlaybackStatus::Buffering
        ) && player.state().duration > 0.0
        {
            if stats.progress_bytes < stats.total_bytes {
                played_before_completion = true;
            }
            break;
        }
        if Instant::now() > deadline {
            panic!(
                "player never started: state={:?} stats={:?}",
                player.state(),
                stats
            );
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(
        played_before_completion,
        "playback should begin before the torrent download completes"
    );

    // Pausing playback does not pause the torrent download.
    player.pause().unwrap();
    let paused_progress = manager.stats(&id).unwrap().progress_bytes;
    wait_until(
        || manager.stats(&id).unwrap().progress_bytes > paused_progress,
        Duration::from_secs(10),
        "download progress while playback paused",
    );

    // Seek to a region that is likely still missing; playback should wait and resume.
    let target = player.state().duration * 0.6;
    player.seek_absolute(target).unwrap();
    assert_eq!(player.state().status, PlaybackStatus::Seeking);
    player.play().unwrap();

    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        player.process_events();
        let st = player.state();
        if matches!(
            st.status,
            PlaybackStatus::Playing | PlaybackStatus::Buffering
        ) && st.position >= target - 1.0
        {
            break;
        }
        if Instant::now() > deadline {
            panic!(
                "did not resume after seeking into missing data: {:?}",
                player.state()
            );
        }
        std::thread::sleep(Duration::from_millis(30));
    }

    // Stopping playback releases the stream and download continues independently.
    player.stop().unwrap();
    assert_eq!(player.state().status, PlaybackStatus::Idle);
    drop(player);
    // The registered token is unregistered by the controller stop when opened via controller.
    let before_stop_progress = manager.stats(&id).unwrap().progress_bytes;
    wait_until(
        || {
            let stats = manager.stats(&id).unwrap();
            stats.finished || stats.progress_bytes > before_stop_progress
        },
        Duration::from_secs(30),
        "download continuation after stopping playback",
    );
    wait_until(
        || manager.stats(&id).map(|s| s.finished).unwrap_or(false),
        Duration::from_secs(40),
        "download completion after playback stopped",
    );
    registry.unregister(&token);
    seeder.stop();
}

#[test]
fn source_trait_works_with_local_file() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("data.bin");
    let data: Vec<u8> = (0..50_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&path, &data).unwrap();
    let source = Arc::new(torrent_video_player::streaming::LocalFileSource::new(&path).unwrap())
        as Arc<dyn VideoSource>;
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        source.open().await.unwrap();
        assert_eq!(source.size().await.unwrap(), data.len() as u64);
        let chunk = source.read_at(12_345, 500).await.unwrap();
        assert_eq!(&chunk[..], &data[12_345..12_345 + 500]);
        // Read near end is truncated, not an error.
        let tail = source.read_at(data.len() as u64 - 10, 100).await.unwrap();
        assert_eq!(tail.len(), 10);
        let eof = source.read_at(data.len() as u64, 10).await.unwrap();
        assert!(eof.is_empty());
        source.close().await.unwrap();
    });
}

#[test]
fn streamed_mp4_with_moov_at_end_plays_before_completion() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    let video = generate_mp4_moov_at_end(&source_dir, "moov_end.mp4", 3.0);
    let original_len = std::fs::metadata(&video).unwrap().len();
    assert!(
        original_len > 200 * 1024,
        "fixture too small: {original_len}"
    );
    let fixture =
        create_torrent_fixture(&source_dir, &tmp.path().join("m.torrent"), Some(32 * 1024));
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
                ratelimits: LimitsConfig {
                    download_bps: NonZeroU32::new(120 * 1024),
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

    let (source, len) = manager
        .open_video_source_blocking(&id, file_idx, "moov at end".into())
        .unwrap();
    let mut player = PlayerController::new();
    let registry = player.stream_registry().clone();
    let token = registry.register(source, len, manager.session().runtime_handle());
    player.ensure_headless_backend(60.0).unwrap();
    player
        .open_registered_stream(
            &token,
            len,
            "moov_end.mp4".into(),
            Some(id.clone()),
            Some(file_idx),
        )
        .unwrap();
    player.play().unwrap();

    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        player.process_events();
        let stats = manager.stats(&id).unwrap();
        if matches!(
            player.state().status,
            PlaybackStatus::Playing | PlaybackStatus::Buffering
        ) && player.state().duration > 0.0
        {
            assert!(
                stats.progress_bytes < stats.total_bytes,
                "should have started before the download finished"
            );
            break;
        }
        if Instant::now() > deadline {
            panic!(
                "moov-at-end stream never started: state={:?} stats={:?}",
                player.state(),
                stats
            );
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    player.stop().unwrap();
    drop(player);
    registry.unregister(&token);
    drop(manager);
    seeder.stop();
}

#[test]
fn peer_disconnect_during_playback_does_not_crash() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    let video = generate_large_video(&source_dir, "disconnect.mp4", 5.0);
    let original_len = std::fs::metadata(&video).unwrap().len();
    assert!(original_len > 500 * 1024);
    let fixture =
        create_torrent_fixture(&source_dir, &tmp.path().join("d.torrent"), Some(32 * 1024));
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
                ratelimits: LimitsConfig {
                    download_bps: NonZeroU32::new(64 * 1024),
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

    let (source, len) = manager
        .open_video_source_blocking(&id, file_idx, "peer disconnect".into())
        .unwrap();
    let mut player = PlayerController::new();
    let registry = player.stream_registry().clone();
    let token = registry.register(source, len, manager.session().runtime_handle());
    player.ensure_headless_backend(60.0).unwrap();
    player
        .open_registered_stream(
            &token,
            len,
            "disconnect.mp4".into(),
            Some(id.clone()),
            Some(file_idx),
        )
        .unwrap();
    player.play().unwrap();

    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        player.process_events();
        if matches!(
            player.state().status,
            PlaybackStatus::Playing | PlaybackStatus::Buffering
        ) && player.state().duration > 0.0
        {
            break;
        }
        if Instant::now() > deadline {
            panic!("player never started: {:?}", player.state());
        }
        std::thread::sleep(Duration::from_millis(30));
    }

    // The only peer disappears mid-playback.
    seeder.stop();

    // Seek into the region that has not downloaded yet.
    if player.state().duration > 0.5 {
        let target = player.state().duration * 0.8;
        let _ = player.seek_absolute(target);
        let _ = player.play();
    }

    let settle = Instant::now() + Duration::from_secs(2);
    while Instant::now() < settle {
        player.process_events();
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(matches!(
        player.state().status,
        PlaybackStatus::Playing
            | PlaybackStatus::Buffering
            | PlaybackStatus::Seeking
            | PlaybackStatus::Paused
            | PlaybackStatus::Failed
            | PlaybackStatus::Ended
    ));
    let stats = manager.stats(&id).unwrap();
    assert!(
        !stats.finished,
        "download must still be incomplete after peer loss"
    );

    // Stopping playback releases blocked reads promptly.
    let started = Instant::now();
    player.stop().unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(player.state().status, PlaybackStatus::Idle);
    drop(player);
    registry.unregister(&token);
}
