mod common;

use common::{create_torrent_fixture, generate_video};
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::core::state::{
    now_unix, AppSettings, DownloadStats, PlaybackStatus, TorrentFileEntry, TorrentStatus,
    TorrentView,
};
use torrent_video_player::library::LibraryManager;
use torrent_video_player::persistence::Database;
use torrent_video_player::playback::events::PropertyValue;
use std::sync::Arc;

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
fn database_migrations_settings_torrents_and_history() {
    let tmp = tempfile::tempdir().unwrap();
    let db_path = tmp.path().join("state/library.sqlite3");
    let db = Database::open(&db_path).unwrap();
    assert_eq!(db.schema_version().unwrap(), 3);
    db.set_setting("volume", "42").unwrap();
    assert_eq!(db.get_setting("volume").unwrap().as_deref(), Some("42"));

    let db = Arc::new(db);
    let library = LibraryManager::new(Some(db.clone()));
    let mut settings = AppSettings::default();
    settings.download_dir = tmp.path().join("downloads");
    settings.max_concurrent_downloads = 2;
    settings.download_speed_limit_kbps = Some(512);
    settings.resume_downloads_on_start = false;
    settings.volume = 42.0;
    library.save_settings(&settings).unwrap();
    let loaded = library.load_settings();
    assert_eq!(loaded.download_dir, settings.download_dir);
    assert_eq!(loaded.max_concurrent_downloads, 2);
    assert_eq!(loaded.download_speed_limit_kbps, Some(512));
    assert!(!loaded.resume_downloads_on_start);
    assert_eq!(loaded.volume, 42.0);

    let view = TorrentView {
        id: "a".repeat(40),
        info_hash: "a".repeat(40),
        name: "Test Torrent".into(),
        source_reference: "/tmp/test.torrent".into(),
        download_dir: settings.download_dir.clone(),
        status: TorrentStatus::Downloading,
        priority: 0,
        files: vec![TorrentFileEntry {
            file_index: 0,
            relative_path: "Show/ep1.mp4".into(),
            size: 1234,
            selected: true,
            is_video: true,
        }],
        selected_file: Some(0),
        stats: DownloadStats {
            total_bytes: 1234,
            ..Default::default()
        },
        error: None,
        added_at: now_unix(),
        updated_at: now_unix(),
    };
    library.save_torrent(&view).unwrap();
    let torrents = db.list_torrents().unwrap();
    assert_eq!(torrents.len(), 1);
    assert_eq!(torrents[0].torrent_name, "Test Torrent");
    assert_eq!(torrents[0].selected_file, Some(0));
    let files = db.list_torrent_files(&view.info_hash).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].relative_path, "Show/ep1.mp4");
    assert!(files[0].is_video);

    db.update_torrent_status(&view.info_hash, "paused", Some(0), now_unix())
        .unwrap();
    assert_eq!(db.list_torrents().unwrap()[0].status, "paused");
    db.set_torrent_priority(&view.info_hash, 2, now_unix()).unwrap();
    assert_eq!(db.list_torrents().unwrap()[0].priority, 2);
    // Upserting the view writes its own priority value.
    library.save_torrent(&view).unwrap();
    assert_eq!(db.list_torrents().unwrap()[0].priority, 0);

    // History upsert for local file (source_path conflict update).
    let t1 = db
        .record_playback(None, None, "local.mp4", Some("/tmp/local.mp4"), 10.0, 100.0)
        .unwrap();
    let t2 = db
        .record_playback(None, None, "local.mp4", Some("/tmp/local.mp4"), 25.0, 100.0)
        .unwrap();
    assert!(t2 >= t1);
    let history = db.list_history(10).unwrap();
    assert_eq!(history.len(), 1);
    assert!((history[0].position - 25.0).abs() < 0.01);

    // History upsert for torrent file.
    db.record_playback(Some("b".repeat(40).as_str()), Some(1), "Torrent ep1", None, 5.0, 60.0)
        .unwrap();
    db.record_playback(Some("b".repeat(40).as_str()), Some(1), "Torrent ep1", None, 7.0, 60.0)
        .unwrap();
    let found = db
        .find_history_for_torrent_file(&"b".repeat(40), 1)
        .unwrap()
        .unwrap();
    assert!((found.position - 7.0).abs() < 0.01);

    library.remove_torrent(&view.info_hash).unwrap();
    assert!(db.list_torrents().unwrap().is_empty());
    // Removing a torrent should not wipe history.
    assert!(!db.list_history(10).unwrap().is_empty());
}

#[test]
fn local_playback_position_persists_and_restores_across_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let video = generate_video(tmp.path(), "resume.mp4", "mp4", 4.0, None);

    let mut coordinator = AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    coordinator.player_mut().ensure_headless_backend(70.0).unwrap();
    coordinator.execute(Command::OpenLocalFile {
        path: video.clone(),
    });
    wait_until(
        || {
            coordinator.process_events();
            matches!(
                coordinator.state().player.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            )
        },
        Duration::from_secs(8),
        "local playback start",
    );
    wait_until(
        || {
            coordinator.process_events();
            coordinator.state().player.position >= 1.2
        },
        Duration::from_secs(8),
        "playback position advance",
    );
    coordinator.execute(Command::PlaybackPause);
    let saved_position = coordinator.state().player.position;
    assert!(saved_position >= 1.0);
    coordinator.execute(Command::Shutdown);
    drop(coordinator);

    // Restart with the same data dir: history must be loaded from SQLite.
    let mut coordinator = AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    let history = coordinator.state().history.clone();
    assert!(!history.is_empty(), "history should survive restart");
    let entry = history
        .iter()
        .find(|h| h.title.contains("resume.mp4"))
        .expect("history entry for local file")
        .clone();
    assert!((entry.position - saved_position).abs() < 1.0);
    assert_eq!(entry.source_path.as_deref(), Some(video.to_string_lossy().as_ref()));

    coordinator.player_mut().ensure_headless_backend(70.0).unwrap();
    coordinator.continue_history(&entry);
    wait_until(
        || {
            coordinator.process_events();
            let p = &coordinator.state().player;
            matches!(p.status, PlaybackStatus::Playing | PlaybackStatus::Buffering | PlaybackStatus::Paused)
                && p.position >= saved_position - 0.8
        },
        Duration::from_secs(10),
        "restored playback position",
    );
    coordinator.execute(Command::PlaybackPause);
    assert!(coordinator.state().player.position >= saved_position - 0.8);
    coordinator.execute(Command::Shutdown);
}

#[test]
fn last_playback_restores_on_start_and_honours_preferences() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let video = generate_video(tmp.path(), "autorestore.mp4", "mp4", 6.0, None);

    // Session 1: play, advance, pause and shut down.
    let saved_position = {
        let mut coordinator =
            AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
        coordinator.ensure_headless_player_for_test().unwrap();
        coordinator.execute(Command::OpenLocalFile {
            path: video.clone(),
        });
        wait_until(
            || {
                coordinator.process_events();
                let p = &coordinator.state().player;
                matches!(p.status, PlaybackStatus::Playing | PlaybackStatus::Buffering)
                    && p.position >= 1.0
            },
            Duration::from_secs(10),
            "initial playback before restart",
        );
        coordinator.execute(Command::PlaybackPause);
        coordinator.process_events();
        let saved = coordinator.state().player.position;
        coordinator.execute(Command::Shutdown);
        saved
    };

    // Session 2: default preferences restore the video and play it.
    {
        let mut coordinator =
            AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
        coordinator.ensure_headless_player_for_test().unwrap();
        assert!(coordinator.restore_last_playback_on_start());
        wait_until(
            || {
                coordinator.process_events();
                let p = &coordinator.state().player;
                matches!(p.status, PlaybackStatus::Playing | PlaybackStatus::Buffering)
                    && p.position >= saved_position - 0.8
            },
            Duration::from_secs(10),
            "restored playback after restart",
        );
        assert_eq!(coordinator.state().screen, torrent_video_player::core::state::Screen::Player);
        coordinator.execute(Command::PlaybackPause);
        coordinator.execute(Command::Shutdown);
    }

    // Session 3: autoplay disabled restores paused at the saved position.
    {
        let mut coordinator =
            AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
        let mut settings = coordinator.state().settings.clone();
        settings.autoplay_on_open = false;
        coordinator.execute(Command::SaveSettings { settings });
        let entry_position = coordinator
            .state()
            .history
            .first()
            .map(|h| h.position)
            .unwrap_or(saved_position);
        coordinator.ensure_headless_player_for_test().unwrap();
        assert!(coordinator.restore_last_playback_on_start());
        wait_until(
            || {
                coordinator.process_events();
                let p = &coordinator.state().player;
                p.status == PlaybackStatus::Paused && p.position >= entry_position - 0.8
            },
            Duration::from_secs(10),
            "paused restored playback",
        );
        let pos = coordinator.state().player.position;
        std::thread::sleep(Duration::from_millis(300));
        coordinator.process_events();
        assert_eq!(coordinator.state().player.status, PlaybackStatus::Paused);
        assert!(
            (coordinator.state().player.position - pos).abs() < 0.4,
            "paused restored playback should not advance"
        );
        coordinator.execute(Command::Shutdown);
    }

    // Session 4: restore preference disabled does nothing.
    {
        let mut coordinator =
            AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
        let mut settings = coordinator.state().settings.clone();
        settings.restore_playback_position = false;
        settings.autoplay_on_open = true;
        coordinator.execute(Command::SaveSettings { settings });
        coordinator.ensure_headless_player_for_test().unwrap();
        assert!(!coordinator.restore_last_playback_on_start());
        coordinator.process_events();
        assert_eq!(coordinator.state().player.status, PlaybackStatus::Idle);
        coordinator.execute(Command::Shutdown);
    }
}

#[test]
fn missing_local_file_is_handled_without_crashing() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    coordinator.player_mut().ensure_headless_backend(60.0).unwrap();
    coordinator.execute(Command::OpenLocalFile {
        path: tmp.path().join("missing.mp4"),
    });
    coordinator.process_events();
    let p = &coordinator.state().player;
    assert_eq!(p.status, PlaybackStatus::Failed);
    assert!(p.error.as_deref().unwrap_or("").contains("file not found"));
    assert!(coordinator.state().notification.is_some());
}

#[test]
fn torrent_state_and_queue_restore_on_startup() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&download_dir).unwrap();

    let mut fixtures = Vec::new();
    for i in 0..2 {
        let source_dir = tmp.path().join(format!("src{i}"));
        generate_video(&source_dir, &format!("movie{i}.mp4"), "mp4", 1.0, None);
        let fixture = create_torrent_fixture(
            &source_dir,
            &tmp.path().join(format!("t{i}.torrent")),
            Some(16 * 1024),
        );
        fixtures.push(fixture);
    }

    // Seed the database with settings + two torrents saved as Queued.
    {
        let db = Arc::new(Database::open(&data_dir.join("library.sqlite3")).unwrap());
        let library = LibraryManager::new(Some(db));
        let mut settings = AppSettings::default();
        settings.download_dir = download_dir.clone();
        settings.max_concurrent_downloads = 1;
        library.save_settings(&settings).unwrap();
        for (i, fixture) in fixtures.iter().enumerate() {
            let view = TorrentView {
                id: fixture.info_hash.clone(),
                info_hash: fixture.info_hash.clone(),
                name: format!("Restored {i}"),
                source_reference: fixture.torrent_path.to_string_lossy().to_string(),
                download_dir: download_dir.clone(),
                status: TorrentStatus::Queued,
                priority: i as i64,
                files: vec![TorrentFileEntry {
                    file_index: 0,
                    relative_path: format!("src{i}/movie{i}.mp4"),
                    size: fixture.files[0].1,
                    selected: true,
                    is_video: true,
                }],
                selected_file: Some(0),
                stats: DownloadStats::default(),
                error: None,
                added_at: now_unix(),
                updated_at: now_unix(),
            };
            library.save_torrent(&view).unwrap();
        }
    }

    let mut coordinator = AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    wait_until(
        || {
            coordinator.process_events();
            let state = coordinator.state();
            state.torrents.len() == 2
                && state
                    .torrents
                    .iter()
                    .all(|t| t.status != TorrentStatus::ResolvingMetadata)
                && state
                    .torrents
                    .iter()
                    .filter(|t| t.status == TorrentStatus::Downloading)
                    .count()
                    == 1
        },
        Duration::from_secs(10),
        "torrent metadata restoration and queue start",
    );
    let state = coordinator.state();
    assert_eq!(state.settings.max_concurrent_downloads, 1);
    let active = state
        .torrents
        .iter()
        .filter(|t| t.status == TorrentStatus::Downloading)
        .count();
    let queued = state
        .torrents
        .iter()
        .filter(|t| t.status == TorrentStatus::Queued)
        .count();
    assert_eq!(active, 1, "only one torrent should run at max_concurrency=1");
    assert_eq!(queued, 1, "second torrent should remain queued");
    for (i, fixture) in fixtures.iter().enumerate() {
        let t = state
            .torrents
            .iter()
            .find(|t| t.info_hash == fixture.info_hash)
            .unwrap();
        assert_eq!(t.priority, i as i64, "priority should survive restart");
        assert_eq!(t.selected_file, Some(0));
        assert_eq!(t.files.len(), 1);
        assert!(t.files[0].is_video);
    }

    // Removing the active torrent should promote the queued one.
    let active_id = state
        .torrents
        .iter()
        .find(|t| t.status == TorrentStatus::Downloading)
        .unwrap()
        .id
        .clone();
    coordinator.execute(Command::RemoveTorrent {
        torrent_id: active_id,
        delete_files: false,
    });
    wait_until(
        || {
            coordinator.process_events();
            coordinator
                .state()
                .torrents
                .iter()
                .any(|t| t.status == TorrentStatus::Downloading)
        },
        Duration::from_secs(5),
        "queued torrent promoted",
    );
    assert_eq!(coordinator.state().torrents.len(), 1);
    coordinator.execute(Command::Shutdown);
}

#[test]
fn failed_startup_restore_marks_torrent_failed_without_crash() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    {
        let db = Arc::new(Database::open(&data_dir.join("library.sqlite3")).unwrap());
        let library = LibraryManager::new(Some(db));
        let view = TorrentView {
            id: "c".repeat(40),
            info_hash: "c".repeat(40),
            name: "Missing source".into(),
            source_reference: tmp.path().join("gone.torrent").to_string_lossy().to_string(),
            download_dir: download_dir.clone(),
            status: TorrentStatus::Paused,
            priority: 0,
            files: vec![],
            selected_file: None,
            stats: DownloadStats::default(),
            error: None,
            added_at: now_unix(),
            updated_at: now_unix(),
        };
        library.save_torrent(&view).unwrap();
    }
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    coordinator.process_events();
    let t = coordinator.state().torrent("c".repeat(40).as_str()).unwrap();
    assert_eq!(t.status, TorrentStatus::Failed);
    assert!(t.error.is_some());
    coordinator.execute(Command::Shutdown);
}

#[test]
fn corrupted_database_open_does_not_crash_startup() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    std::fs::create_dir_all(&data_dir).unwrap();
    // Write garbage to the sqlite file so opening fails.
    std::fs::write(data_dir.join("library.sqlite3"), b"not a sqlite database").unwrap();
    let coordinator = AppCoordinator::new_local_test(data_dir, tmp.path().join("dl")).unwrap();
    // Local test coordinator tolerates a bad DB by running without persistence.
    assert!(coordinator.state().history.is_empty());
    drop(coordinator);
}

#[test]
fn playback_state_and_settings_commands() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let video = generate_video(tmp.path(), "controls.mp4", "mp4", 3.0, None);
    let mut coordinator = AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    coordinator.player_mut().ensure_headless_backend(70.0).unwrap();
    coordinator.execute(Command::OpenLocalFile { path: video });
    wait_until(
        || {
            coordinator.process_events();
            coordinator.state().player.duration > 0.0
                && matches!(coordinator.state().player.status, PlaybackStatus::Playing | PlaybackStatus::Buffering)
        },
        Duration::from_secs(8),
        "controls video playback",
    );
    coordinator.execute(Command::PlaybackPause);
    wait_until(
        || {
            coordinator.process_events();
            coordinator.state().player.status == PlaybackStatus::Paused
        },
        Duration::from_secs(3),
        "paused state",
    );
    coordinator.execute(Command::PlaybackSeek { position: 1.0 });
    coordinator.process_events();
    wait_until(
        || {
            coordinator.process_events();
            coordinator.state().player.status == PlaybackStatus::Paused
                && (coordinator.state().player.position - 1.0).abs() < 0.6
        },
        Duration::from_secs(5),
        "seek via command",
    );
    coordinator.execute(Command::SetVolume { volume: 25.0 });
    assert!((coordinator.state().player.volume - 25.0).abs() < 0.5);
    coordinator.execute(Command::ToggleMute);
    assert!(coordinator.state().player.muted);
    coordinator.execute(Command::ToggleMute);
    assert!(!coordinator.state().player.muted);

    let mut settings = coordinator.state().settings.clone();
    settings.max_concurrent_downloads = 5;
    settings.download_speed_limit_kbps = Some(2048);
    coordinator.execute(Command::SaveSettings {
        settings: settings.clone(),
    });
    assert_eq!(coordinator.state().settings.max_concurrent_downloads, 5);
    // Persisted across restart.
    coordinator.execute(Command::Shutdown);
    drop(coordinator);
    let coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    assert_eq!(coordinator.state().settings.max_concurrent_downloads, 5);
    assert_eq!(coordinator.state().settings.download_speed_limit_kbps, Some(2048));
}

#[test]
fn app_event_types_are_constructible() {
    // Compile-level sanity for event/state conversions used by the UI.
    let _ = PropertyValue::Flag(true);
}

#[test]
fn upgrading_v2_database_to_v3_preserves_rows() {
    let tmp = tempfile::tempdir().unwrap();
    let db_path = tmp.path().join("state/library.sqlite3");
    std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            r#"
CREATE TABLE torrents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    info_hash TEXT NOT NULL UNIQUE,
    source_reference TEXT NOT NULL,
    torrent_name TEXT NOT NULL,
    download_directory TEXT NOT NULL,
    status TEXT NOT NULL,
    selected_file INTEGER,
    added_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE TABLE torrent_files (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    torrent_id INTEGER NOT NULL REFERENCES torrents(id) ON DELETE CASCADE,
    file_index INTEGER NOT NULL,
    relative_path TEXT NOT NULL,
    file_size INTEGER NOT NULL,
    selected INTEGER NOT NULL DEFAULT 0,
    is_video INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE playback_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    torrent_id TEXT,
    file_index INTEGER,
    title TEXT NOT NULL,
    source_path TEXT,
    position REAL NOT NULL DEFAULT 0,
    duration REAL NOT NULL DEFAULT 0,
    last_played_at INTEGER NOT NULL
);
CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE UNIQUE INDEX idx_playback_history_source
    ON playback_history(source_path);
INSERT INTO torrents(info_hash, source_reference, torrent_name, download_directory, status, selected_file, added_at, updated_at)
VALUES ('aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', '/tmp/a.torrent', 'Old torrent', '/tmp/dl', 'paused', 0, 1000, 1000);
PRAGMA user_version = 2;
"#,
        )
        .unwrap();
    }

    let db = Database::open(&db_path).unwrap();
    assert_eq!(db.schema_version().unwrap(), 3);
    let torrents = db.list_torrents().unwrap();
    assert_eq!(torrents.len(), 1);
    assert_eq!(torrents[0].torrent_name, "Old torrent");
    assert_eq!(torrents[0].priority, 0);
    db.set_torrent_priority(&torrents[0].info_hash, 3, 2000).unwrap();
    assert_eq!(db.list_torrents().unwrap()[0].priority, 3);
}
