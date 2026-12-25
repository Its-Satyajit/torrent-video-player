mod common;

use common::{create_torrent_fixture, generate_video};
use std::sync::Arc;
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::core::state::{
    AppSettings, DownloadStats, PlaybackStatus, TorrentFileEntry, TorrentStatus, TorrentView,
    now_unix,
};
use torrent_video_player::library::LibraryManager;
use torrent_video_player::persistence::Database;
use torrent_video_player::playback::events::PropertyValue;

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
    assert_eq!(
        db.schema_version().unwrap(),
        torrent_video_player::persistence::migrations::LATEST_VERSION
    );
    db.set_setting("volume", "42").unwrap();
    assert_eq!(db.get_setting("volume").unwrap().as_deref(), Some("42"));

    let db = Arc::new(db);
    let library = LibraryManager::new(Some(db.clone()));
    let settings = AppSettings {
        download_dir: tmp.path().join("downloads"),
        max_concurrent_downloads: 2,
        download_speed_limit_kbps: Some(512),
        resume_downloads_on_start: false,
        volume: 42.0,
        ..Default::default()
    };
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
        source_engine: Some("Demo Engine".into()),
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
    assert_eq!(torrents[0].source_engine.as_deref(), Some("Demo Engine"));
    // A later save without a source keeps the recorded one.
    let mut without_engine = view.clone();
    without_engine.source_engine = None;
    library.save_torrent(&without_engine).unwrap();
    assert_eq!(
        db.list_torrents().unwrap()[0].source_engine.as_deref(),
        Some("Demo Engine"),
        "the plugin attribution survives a source-less save"
    );
    assert_eq!(torrents[0].selected_file, Some(0));
    let files = db.list_torrent_files(&view.info_hash).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].relative_path, "Show/ep1.mp4");
    assert!(files[0].is_video);

    db.update_torrent_status(&view.info_hash, "paused", Some(0), now_unix())
        .unwrap();
    assert_eq!(db.list_torrents().unwrap()[0].status, "paused");
    db.set_torrent_priority(&view.info_hash, 2, now_unix())
        .unwrap();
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
    db.record_playback(
        Some("b".repeat(40).as_str()),
        Some(1),
        "Torrent ep1",
        None,
        5.0,
        60.0,
    )
    .unwrap();
    db.record_playback(
        Some("b".repeat(40).as_str()),
        Some(1),
        "Torrent ep1",
        None,
        7.0,
        60.0,
    )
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

    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    coordinator
        .player_mut()
        .ensure_headless_backend(70.0)
        .unwrap();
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
    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    let history = coordinator.state().history.clone();
    assert!(!history.is_empty(), "history should survive restart");
    let entry = history
        .iter()
        .find(|h| h.title.contains("resume.mp4"))
        .expect("history entry for local file")
        .clone();
    assert!((entry.position - saved_position).abs() < 1.0);
    assert_eq!(
        entry.source_path.as_deref(),
        Some(video.to_string_lossy().as_ref())
    );

    coordinator
        .player_mut()
        .ensure_headless_backend(70.0)
        .unwrap();
    coordinator.continue_history(&entry);
    wait_until(
        || {
            coordinator.process_events();
            let p = &coordinator.state().player;
            matches!(
                p.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering | PlaybackStatus::Paused
            ) && p.position >= saved_position - 0.8
        },
        Duration::from_secs(10),
        "restored playback position",
    );
    coordinator.execute(Command::PlaybackPause);
    assert!(coordinator.state().player.position >= saved_position - 0.8);
    coordinator.execute(Command::Shutdown);
}

#[test]
fn the_app_starts_on_home_and_never_resumes_playback_by_itself() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let video = generate_video(tmp.path(), "noautorestore.mp4", "mp4", 6.0, None);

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
                matches!(
                    p.status,
                    PlaybackStatus::Playing | PlaybackStatus::Buffering
                ) && p.position >= 1.0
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

    // Session 2: the app opens on Home with no playback, whatever the playback
    // preference says, and the position is still in the history to resume by
    // hand.
    for restore_setting in [true, false] {
        let mut coordinator =
            AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
        let mut settings = coordinator.state().settings.clone();
        settings.restore_playback_position = restore_setting;
        settings.autoplay_on_open = true;
        coordinator.execute(Command::SaveSettings { settings });
        coordinator.ensure_headless_player_for_test().unwrap();
        coordinator.process_events();
        std::thread::sleep(Duration::from_millis(400));
        coordinator.process_events();
        assert_eq!(
            coordinator.state().screen,
            torrent_video_player::core::state::Screen::Home,
            "the app opens on Home"
        );
        assert_eq!(
            coordinator.state().player.status,
            PlaybackStatus::Idle,
            "nothing plays by itself on launch"
        );
        let entry = coordinator
            .state()
            .history
            .first()
            .cloned()
            .expect("history keeps the last playback");
        assert!(
            entry.position >= saved_position - 0.8,
            "the saved position survives: {} vs {saved_position}",
            entry.position
        );

        // Opening it by hand still resumes where it left off. mpv reports a
        // first-frame position while the file is loading, before the pending
        // resume seek is applied, so wait for the position to actually land
        // near the saved one instead of accepting any playing state.
        coordinator.continue_history(&entry);
        let resumed_target = (saved_position - 0.2).max(0.5);
        wait_until(
            || {
                coordinator.process_events();
                let p = &coordinator.state().player;
                matches!(
                    p.status,
                    PlaybackStatus::Playing | PlaybackStatus::Buffering | PlaybackStatus::Paused
                ) && p.position >= resumed_target
            },
            Duration::from_secs(10),
            "resumed playback after opening by hand",
        );
        coordinator.execute(Command::Shutdown);
    }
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
        let settings = AppSettings {
            download_dir: download_dir.clone(),
            max_concurrent_downloads: 1,
            ..Default::default()
        };
        library.save_settings(&settings).unwrap();
        for (i, fixture) in fixtures.iter().enumerate() {
            let view = TorrentView {
                id: fixture.info_hash.clone(),
                info_hash: fixture.info_hash.clone(),
                name: format!("Restored {i}"),
                source_reference: fixture.torrent_path.to_string_lossy().to_string(),
                source_engine: None,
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

    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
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
    assert_eq!(
        active, 1,
        "only one torrent should run at max_concurrency=1"
    );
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
            source_reference: tmp
                .path()
                .join("gone.torrent")
                .to_string_lossy()
                .to_string(),
            source_engine: None,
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
    let t = coordinator
        .state()
        .torrent("c".repeat(40).as_str())
        .unwrap();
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
    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    coordinator
        .player_mut()
        .ensure_headless_backend(70.0)
        .unwrap();
    coordinator.execute(Command::OpenLocalFile { path: video });
    wait_until(
        || {
            coordinator.process_events();
            coordinator.state().player.duration > 0.0
                && matches!(
                    coordinator.state().player.status,
                    PlaybackStatus::Playing | PlaybackStatus::Buffering
                )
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
    settings.auto_download_management = false;
    settings.low_priority_download_limit_kbps = Some(750);
    // Simulate a stale settings draft volume: saving unrelated settings must
    // not reset the live volume set from the player controls.
    settings.volume = 70.0;
    coordinator.execute(Command::SaveSettings {
        settings: settings.clone(),
    });
    assert_eq!(coordinator.state().settings.max_concurrent_downloads, 5);
    assert!((coordinator.state().player.volume - 25.0).abs() < 0.5);
    assert!((coordinator.state().settings.volume - 25.0).abs() < 0.5);
    // Persisted across restart.
    coordinator.execute(Command::Shutdown);
    drop(coordinator);
    let coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    assert_eq!(coordinator.state().settings.max_concurrent_downloads, 5);
    assert_eq!(
        coordinator.state().settings.download_speed_limit_kbps,
        Some(2048)
    );
    assert!((coordinator.state().settings.volume - 25.0).abs() < 0.5);
}

#[test]
fn app_event_types_are_constructible() {
    // Compile-level sanity for event/state conversions used by the UI.
    let _ = PropertyValue::Flag(true);
}

#[test]
fn upgrading_v2_database_to_latest_preserves_rows() {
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
CREATE UNIQUE INDEX idx_playback_history_torrent_file
    ON playback_history(torrent_id, file_index);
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
    assert_eq!(
        db.schema_version().unwrap(),
        torrent_video_player::persistence::migrations::LATEST_VERSION
    );
    let torrents = db.list_torrents().unwrap();
    assert_eq!(torrents.len(), 1);
    assert_eq!(torrents[0].torrent_name, "Old torrent");
    assert_eq!(
        torrents[0].source_engine, None,
        "rows that predate the column have no plugin attribution"
    );
    assert_eq!(torrents[0].priority, 0);
    db.set_torrent_priority(&torrents[0].info_hash, 3, 2000)
        .unwrap();
    assert_eq!(db.list_torrents().unwrap()[0].priority, 3);
    let tid = "b".repeat(40);
    db.record_playback_with_fallback(
        Some(&tid),
        Some(0),
        "Old history",
        None,
        Some("/tmp/fallback.mp4"),
        12.0,
        60.0,
    )
    .unwrap();
    let history = db.list_history(10).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(
        history[0].fallback_path.as_deref(),
        Some("/tmp/fallback.mp4")
    );
}

#[test]
fn resume_downloads_on_start_false_keeps_restored_torrents_paused() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&download_dir).unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "movie.mp4", "mp4", 1.0, None);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("movie.torrent"),
        Some(16 * 1024),
    );
    let view = TorrentView {
        id: fixture.info_hash.clone(),
        info_hash: fixture.info_hash.clone(),
        name: "No auto resume".into(),
        source_reference: fixture.torrent_path.to_string_lossy().to_string(),
        source_engine: None,
        download_dir: download_dir.clone(),
        status: TorrentStatus::Queued,
        priority: 0,
        files: vec![TorrentFileEntry {
            file_index: 0,
            relative_path: fixture.files[0].0.to_string_lossy().to_string(),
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
    {
        let db = Arc::new(Database::open(&data_dir.join("library.sqlite3")).unwrap());
        let library = LibraryManager::new(Some(db));
        let settings = AppSettings {
            download_dir: download_dir.clone(),
            resume_downloads_on_start: false,
            max_concurrent_downloads: 2,
            ..Default::default()
        };
        library.save_settings(&settings).unwrap();
        library.save_torrent(&view).unwrap();
    }

    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    wait_until(
        || {
            coordinator.process_events();
            let state = coordinator.state();
            state.torrents.len() == 1
                && state.torrents.iter().all(|t| {
                    coordinator.manager().handle(&t.id).is_some()
                        && t.status == TorrentStatus::Paused
                })
        },
        Duration::from_secs(10),
        "restored queued torrent pauses when auto-resume is disabled",
    );
    for _ in 0..5 {
        std::thread::sleep(Duration::from_millis(80));
        coordinator.process_events();
    }
    assert_eq!(
        coordinator.state().torrents[0].status,
        TorrentStatus::Paused,
        "queued torrent must not start when resume_downloads_on_start=false"
    );
    coordinator.execute(Command::Shutdown);
    drop(coordinator);

    // Saved Downloading also restores paused.
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.update_torrent_status(&fixture.info_hash, "downloading", Some(0), now_unix())
            .unwrap();
    }
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    wait_until(
        || {
            coordinator.process_events();
            let state = coordinator.state();
            state.torrents.len() == 1
                && coordinator
                    .manager()
                    .handle(&state.torrents[0].id)
                    .is_some()
                && state.torrents[0].status == TorrentStatus::Paused
        },
        Duration::from_secs(10),
        "downloading torrent restores paused when auto-resume is disabled",
    );
    coordinator.execute(Command::Shutdown);
}

#[test]
fn resume_after_failed_restore_retries_source_instead_of_sticking_queued() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&download_dir).unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "recover.mp4", "mp4", 1.0, None);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("recover.torrent"),
        Some(16 * 1024),
    );
    let missing_source = tmp.path().join("missing.torrent");
    {
        let db = Arc::new(Database::open(&data_dir.join("library.sqlite3")).unwrap());
        let library = LibraryManager::new(Some(db));
        let settings = AppSettings {
            download_dir: download_dir.clone(),
            ..Default::default()
        };
        library.save_settings(&settings).unwrap();
        let view = TorrentView {
            id: fixture.info_hash.clone(),
            info_hash: fixture.info_hash.clone(),
            name: "Recover me".into(),
            source_reference: missing_source.to_string_lossy().to_string(),
            source_engine: None,
            download_dir: download_dir.clone(),
            status: TorrentStatus::Paused,
            priority: 0,
            files: vec![TorrentFileEntry {
                file_index: 0,
                relative_path: fixture.files[0].0.to_string_lossy().to_string(),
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
    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    wait_until(
        || {
            coordinator.process_events();
            coordinator
                .state()
                .torrent(&fixture.info_hash)
                .is_some_and(|t| t.status == TorrentStatus::Failed)
        },
        Duration::from_secs(5),
        "missing source marks torrent failed",
    );
    std::fs::copy(&fixture.torrent_path, &missing_source).unwrap();
    coordinator.execute(Command::ResumeDownload {
        torrent_id: fixture.info_hash.clone(),
    });
    wait_until(
        || {
            coordinator.process_events();
            let Some(view) = coordinator.state().torrent(&fixture.info_hash) else {
                return false;
            };
            coordinator.manager().handle(&fixture.info_hash).is_some()
                && matches!(
                    view.status,
                    TorrentStatus::Queued | TorrentStatus::Downloading | TorrentStatus::Completed
                )
        },
        Duration::from_secs(10),
        "failed torrent resumes after source is restored",
    );
    let view = coordinator.state().torrent(&fixture.info_hash).unwrap();
    assert!(
        matches!(
            view.status,
            TorrentStatus::Queued | TorrentStatus::Downloading | TorrentStatus::Completed
        ),
        "resume must not leave the torrent stuck in {:?}",
        view.status
    );
    assert!(view.error.is_none());
    coordinator.execute(Command::Shutdown);
}

#[test]
fn history_fallback_plays_removed_torrent_file() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let video = generate_video(tmp.path(), "removed movie.mp4", "mp4", 4.0, None);
    let torrent_id = "d".repeat(40);
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.record_playback_with_fallback(
            Some(&torrent_id),
            Some(0),
            "Removed movie",
            None,
            Some(&video.to_string_lossy()),
            1.0,
            4.0,
        )
        .unwrap();
    }
    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    let entry = coordinator
        .state()
        .history
        .iter()
        .find(|h| h.torrent_id.as_deref() == Some(torrent_id.as_str()))
        .cloned()
        .expect("torrent history entry loaded");
    assert_eq!(
        entry.fallback_path.as_deref(),
        Some(video.to_string_lossy().as_ref())
    );
    assert!(
        coordinator.local_entries().is_empty(),
        "torrent fallback must not be duplicated in Local files"
    );
    coordinator.ensure_headless_player_for_test().unwrap();
    coordinator.continue_history(&entry);
    wait_until(
        || {
            coordinator.process_events();
            let p = &coordinator.state().player;
            matches!(
                p.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering | PlaybackStatus::Paused
            ) && p.position >= 0.8
        },
        Duration::from_secs(10),
        "history fallback playback",
    );
    assert_eq!(
        coordinator.state().screen,
        torrent_video_player::core::state::Screen::Player
    );
    coordinator.execute(Command::PlaybackPause);
    coordinator.execute(Command::Shutdown);
}

#[test]
fn dropping_coordinator_persists_playback_position_without_shutdown_command() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let video = generate_video(tmp.path(), "drop-save.mp4", "mp4", 5.0, None);
    {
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
                matches!(
                    p.status,
                    PlaybackStatus::Playing | PlaybackStatus::Buffering
                ) && p.position >= 0.4
            },
            Duration::from_secs(8),
            "playback before drop",
        );
        // Drop without Command::Shutdown; Drop must still persist position.
    }
    let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
    let history = db.list_history(10).unwrap();
    let entry = history
        .iter()
        .find(|h| h.title.contains("drop-save.mp4"))
        .expect("history entry saved on drop");
    assert!(
        entry.position >= 0.3,
        "drop should persist latest position, got {}",
        entry.position
    );
}

#[test]
fn remove_during_metadata_resolution_cancels_and_cleans_late_handle() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&download_dir).unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "cancel.mp4", "mp4", 1.0, None);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("cancel.torrent"),
        Some(16 * 1024),
    );
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir.clone()).unwrap();
    coordinator.execute(Command::AddTorrent {
        reference: fixture.torrent_path.to_string_lossy().to_string(),
        download_dir: Some(download_dir.clone()),
    });
    assert_eq!(coordinator.state().torrents.len(), 1);
    let provisional = coordinator.state().torrents[0].id.clone();
    assert!(provisional.starts_with("req-"));
    coordinator.execute(Command::RemoveTorrent {
        torrent_id: provisional,
        delete_files: false,
    });
    assert!(coordinator.state().torrents.is_empty());
    // Let the background resolution complete and verify its late handle is
    // cleaned up instead of remaining in the session/manager.
    let key = librqbit::api::TorrentIdOrHash::parse(&fixture.info_hash).unwrap();
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(50));
        coordinator.process_events();
        if coordinator.manager().ids().is_empty()
            && coordinator.manager().session().session().get(key).is_none()
        {
            // Keep looping a little to ensure no handle appears late.
        }
    }
    assert!(coordinator.state().torrents.is_empty());
    assert!(
        coordinator.manager().ids().is_empty(),
        "late resolution must not leave a registered handle"
    );
    assert!(
        coordinator.manager().session().session().get(key).is_none(),
        "late resolution must not leave a session handle"
    );
    let notification = coordinator
        .state()
        .notification
        .as_ref()
        .expect("cancel notification");
    assert!(!notification.is_error);
    assert!(notification.message.to_lowercase().contains("cancel"));
    coordinator.execute(Command::Shutdown);
}

#[test]
fn history_entries_can_be_removed_individually_and_cleared() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.record_playback(
            Some(&"e".repeat(40)),
            Some(0),
            "First torrent video",
            None,
            5.0,
            60.0,
        )
        .unwrap();
        db.record_playback(
            None,
            None,
            "Local clip",
            Some("/tmp/local clip.mp4"),
            10.0,
            90.0,
        )
        .unwrap();
    }
    let mut coordinator = AppCoordinator::new_local_test(data_dir.clone(), download_dir).unwrap();
    assert_eq!(coordinator.state().history.len(), 2);
    let first = coordinator
        .state()
        .history
        .iter()
        .find(|entry| entry.title == "First torrent video")
        .cloned()
        .expect("first history entry");
    coordinator.execute(Command::RemoveHistoryEntry { id: first.id });
    assert_eq!(coordinator.state().history.len(), 1);
    assert!(coordinator.state().history.iter().all(|e| e.id != first.id));
    // Persisted in SQLite.
    let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
    assert_eq!(db.list_history(10).unwrap().len(), 1);

    coordinator.execute(Command::ClearHistory);
    assert!(coordinator.state().history.is_empty());
    assert!(db.list_history(10).unwrap().is_empty());
    // Clearing again is harmless.
    coordinator.execute(Command::ClearHistory);
    assert!(coordinator.state().history.is_empty());
}

/// Backup and restore move the library database, plugins, posters and torrent
/// state in one file, and restore keeps a pre-restore snapshot.
#[test]
fn library_backup_and_restore_round_trip() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&data_dir).unwrap();
    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();

    let engines = data_dir.join("search").join("nova3").join("engines");
    std::fs::create_dir_all(&engines).unwrap();
    std::fs::write(
        engines.join("demo.py"),
        b"# VERSION: 1.0\nclass demo:\n    pass\n",
    )
    .unwrap();
    let artwork = data_dir.join("artwork");
    std::fs::create_dir_all(&artwork).unwrap();
    std::fs::write(artwork.join("poster.jpg"), b"poster-bytes").unwrap();

    // A path without our extension gets one appended.
    let requested = tmp.path().join("manual");
    coordinator.execute(Command::BackupCreate {
        path: requested.to_string_lossy().to_string(),
    });
    wait_until(
        || {
            coordinator.process_events();
            !coordinator.state().backup_creating
        },
        Duration::from_secs(15),
        "backup finished",
    );
    let backup_file = tmp.path().join("manual.tvpbackup");
    assert!(backup_file.is_file(), "backup written: {backup_file:?}");
    let notice = coordinator
        .state()
        .notification
        .clone()
        .expect("backup notice");
    assert!(!notice.is_error, "{notice:?}");
    assert!(notice.message.contains("Backup saved"), "{notice:?}");

    // Change the data, then restore the snapshot.
    std::fs::write(engines.join("demo.py"), b"tampered").unwrap();
    coordinator.execute(Command::BackupRestore {
        path: backup_file.to_string_lossy().to_string(),
    });
    wait_until(
        || {
            coordinator.process_events();
            !coordinator.state().backup_restoring
        },
        Duration::from_secs(15),
        "restore finished",
    );
    let notice = coordinator
        .state()
        .notification
        .clone()
        .expect("restore notice");
    assert!(!notice.is_error, "{notice:?}");
    assert!(
        notice.message.contains("Restart"),
        "restore asks for a restart: {notice:?}"
    );
    assert_eq!(
        std::fs::read(engines.join("demo.py")).unwrap(),
        b"# VERSION: 1.0\nclass demo:\n    pass\n"
    );
    assert_eq!(
        std::fs::read(artwork.join("poster.jpg")).unwrap(),
        b"poster-bytes"
    );
    let safety = std::fs::read_dir(tmp.path())
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .find(|name| name.starts_with("pre-restore-") && name.ends_with(".tvpbackup"));
    assert!(
        safety.is_some(),
        "pre-restore snapshot written next to the file"
    );
    let restored = Database::open(&data_dir.join("library.sqlite3")).unwrap();
    assert_eq!(
        restored.schema_version().unwrap(),
        torrent_video_player::persistence::migrations::LATEST_VERSION
    );
}

/// Restoring a foreign file fails with a message and leaves the data alone.
#[test]
fn restoring_a_foreign_file_is_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&data_dir).unwrap();
    let mut coordinator = AppCoordinator::new_local_test(data_dir.clone(), download_dir).unwrap();
    let not_a_backup = tmp.path().join("random.tvpbackup");
    std::fs::write(&not_a_backup, b"not a zip at all").unwrap();

    coordinator.execute(Command::BackupRestore {
        path: not_a_backup.to_string_lossy().to_string(),
    });
    wait_until(
        || {
            coordinator.process_events();
            !coordinator.state().backup_restoring
        },
        Duration::from_secs(15),
        "restore failure reported",
    );
    let notice = coordinator
        .state()
        .notification
        .clone()
        .expect("error notice");
    assert!(notice.is_error, "{notice:?}");
    assert!(notice.message.contains("Restore failed"), "{notice:?}");
    assert!(
        !tmp.path().join("pre-restore-1.tvpbackup").exists(),
        "a rejected file never triggers a pre-restore snapshot"
    );
}

/// Replaying a finished video starts over instead of resuming at the credits.
#[test]
fn replaying_a_finished_local_video_starts_from_the_beginning() {
    let tmp = tempfile::tempdir().unwrap();
    let video = generate_video(tmp.path(), "finished.mp4", "mp4", 5.0, None);
    let mut coordinator =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("downloads"))
            .unwrap();
    coordinator.ensure_headless_player_for_test().unwrap();
    coordinator.execute(Command::OpenLocalFile { path: video });
    wait_until(
        || {
            coordinator.process_events();
            let player = &coordinator.state().player;
            matches!(
                player.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && player.duration > 1.0
        },
        Duration::from_secs(10),
        "local playback start",
    );
    let duration = coordinator.state().player.duration;
    coordinator.execute(Command::PlaybackSeek {
        position: duration - 0.2,
    });
    wait_until(
        || {
            coordinator.process_events();
            coordinator.state().player.status == PlaybackStatus::Ended
        },
        Duration::from_secs(10),
        "video reaching its end",
    );
    coordinator.execute(Command::PlaybackPause);
    coordinator.process_events();

    let entry = coordinator
        .state()
        .history
        .first()
        .cloned()
        .expect("the finished video is in history");
    assert!(
        entry.duration > 0.0 && entry.position >= entry.duration - 0.5,
        "history stores the end position: {} of {}",
        entry.position,
        entry.duration
    );

    coordinator.continue_history(&entry);
    wait_until(
        || {
            coordinator.process_events();
            let player = &coordinator.state().player;
            matches!(
                player.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && player.position < 1.5
        },
        Duration::from_secs(10),
        "replay from the beginning",
    );
    coordinator.execute(Command::Shutdown);
}

#[test]
fn saved_default_search_category_applies_after_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::create_dir_all(&download_dir).unwrap();

    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    let mut settings = coordinator.state().settings.clone();
    settings.search_default_category = "tv".to_string();
    coordinator.execute(Command::SaveSettings { settings });
    coordinator.process_events();
    assert_eq!(coordinator.state().settings.search_default_category, "tv");
    assert!(
        coordinator
            .state()
            .notification
            .as_ref()
            .is_some_and(|notice| !notice.is_error),
        "saving a valid category should report success"
    );
    coordinator.execute(Command::Shutdown);
    drop(coordinator);

    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        assert_eq!(
            db.get_setting("search_default_category")
                .unwrap()
                .as_deref(),
            Some("tv")
        );
    }

    let mut restarted =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    assert_eq!(
        restarted.state().settings.search_default_category,
        "tv",
        "the saved category must load back into settings"
    );
    assert_eq!(
        restarted.state().search.category,
        "tv",
        "Discover must start on the saved category after restart"
    );
    assert!(
        restarted.state().notification.is_none(),
        "a supported saved category must not raise a startup notice"
    );
    restarted.execute(Command::Shutdown);
}

#[test]
fn unsupported_search_category_is_reported_repaired_and_rejected() {
    use torrent_video_player::core::state::AppSettings;

    // Manager boundary: loading a legacy unsupported value reports it, repairs
    // the stored value, and rejects saving another unsupported value.
    let tmp = tempfile::tempdir().unwrap();
    let manager_data = tmp.path().join("manager-data");
    std::fs::create_dir_all(&manager_data).unwrap();
    {
        let db = Database::open(&manager_data.join("library.sqlite3")).unwrap();
        db.set_setting("search_default_category", "books").unwrap();
        let library = LibraryManager::new(Some(Arc::new(db)));
        let (loaded, issues) = library.load_settings_report();
        assert_eq!(loaded.search_default_category, "all");
        assert_eq!(
            issues.len(),
            1,
            "one notice for the repaired value: {issues:?}"
        );
        assert!(
            issues[0].contains("books") && issues[0].contains("Discover"),
            "unexpected load notice: {}",
            issues[0]
        );
        let repaired = Database::open(&manager_data.join("library.sqlite3")).unwrap();
        assert_eq!(
            repaired
                .get_setting("search_default_category")
                .unwrap()
                .as_deref(),
            Some("all"),
            "the unsupported persisted value is repaired to All"
        );
        let error = library
            .save_settings(&AppSettings {
                search_default_category: "games".to_string(),
                ..Default::default()
            })
            .expect_err("unsupported category must not be saved");
        assert!(
            error.to_string().contains("games")
                && error.to_string().contains("not offered by Discover"),
            "unexpected save error: {error}"
        );
    }

    // Coordinator startup: legacy value raises a visible notice, normalizes
    // Discover to All and repairs the database.
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::create_dir_all(&download_dir).unwrap();
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.set_setting("search_default_category", "books").unwrap();
    }
    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    assert_eq!(coordinator.state().search.category, "all");
    assert_eq!(coordinator.state().settings.search_default_category, "all");
    let notice = coordinator
        .state()
        .notification
        .clone()
        .expect("legacy category must be reported at startup");
    assert!(notice.is_error);
    assert!(
        notice.message.contains("books")
            && notice.message.contains("Discover")
            && notice.message.contains("reset to All"),
        "unexpected startup notice: {}",
        notice.message
    );
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        assert_eq!(
            db.get_setting("search_default_category")
                .unwrap()
                .as_deref(),
            Some("all")
        );
    }

    // Saving an unsupported category is rejected: previous state, discover
    // selection and stored preference stay untouched.
    let mut invalid = coordinator.state().settings.clone();
    invalid.search_default_category = "games".to_string();
    coordinator.execute(Command::SaveSettings { settings: invalid });
    coordinator.process_events();
    assert_eq!(coordinator.state().settings.search_default_category, "all");
    assert_eq!(coordinator.state().search.category, "all");
    let save_notice = coordinator
        .state()
        .notification
        .clone()
        .expect("rejected save must show an error");
    assert!(save_notice.is_error);
    assert!(
        save_notice.message.contains("games")
            && save_notice.message.contains("TV Shows")
            && save_notice.message.contains("not offered by Discover"),
        "unexpected save notice: {}",
        save_notice.message
    );
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        assert_eq!(
            db.get_setting("search_default_category")
                .unwrap()
                .as_deref(),
            Some("all")
        );
    }
    coordinator.execute(Command::Shutdown);
    drop(coordinator);

    // After the repair, the next restart is clean.
    let mut clean = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    assert_eq!(clean.state().search.category, "all");
    assert!(clean.state().notification.is_none());
    clean.execute(Command::Shutdown);
}

#[test]
fn clear_library_command_removes_persisted_media_history_and_torrents_but_keeps_files() {
    use torrent_video_player::media::MediaFile;
    use torrent_video_player::media::inspect::Inspection;
    use torrent_video_player::media::kinds::MediaRules;
    use torrent_video_player::media::model::MediaItem;

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&data_dir).unwrap();
    let keep = tmp.path().join("keep-me.mp4");
    std::fs::write(&keep, b"video bytes").unwrap();

    let info_hash = "a".repeat(40);
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.save_torrent(
            &info_hash,
            &format!("magnet:?xt=urn:btih:{info_hash}"),
            None,
            "One.Piece.E001.mp4",
            &download_dir.to_string_lossy(),
            "Completed",
            Some(0),
            0,
            &[(0, "One.Piece.E001.mp4".into(), 1234, true, true)],
            1,
            1,
        )
        .unwrap();
        db.record_playback(
            Some(&info_hash),
            Some(0),
            "One Piece Episode 1",
            Some(&keep.to_string_lossy()),
            5.0,
            30.0,
        )
        .unwrap();
        let inspection = Inspection::from_files(
            &info_hash,
            "One.Piece.S01.1080p",
            &[MediaFile::new(0, "One.Piece.S01E01.mp4", 1234)],
            &MediaRules::default(),
        );
        let item = MediaItem::from_inspection(&inspection, &info_hash)
            .into_iter()
            .next()
            .expect("one media item");
        db.save_media_item(&item).unwrap();
    }

    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    assert!(!coordinator.state().media_items.is_empty());
    assert!(!coordinator.state().history.is_empty());
    assert!(!coordinator.state().torrents.is_empty());

    coordinator.execute(Command::ClearLibrary);
    assert!(coordinator.state().media_items.is_empty());
    assert!(coordinator.state().history.is_empty());
    assert!(coordinator.state().torrents.is_empty());
    assert!(keep.exists(), "downloaded/local files must be left on disk");
    drop(coordinator);

    let reloaded = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    assert!(reloaded.state().media_items.is_empty());
    assert!(reloaded.state().history.is_empty());
    assert!(reloaded.state().torrents.is_empty());
    assert!(keep.exists());
}

fn library_item(hash: &str, path: &str) -> torrent_video_player::media::model::MediaItem {
    use torrent_video_player::media::MediaFile;
    use torrent_video_player::media::inspect::Inspection;
    use torrent_video_player::media::kinds::MediaRules;
    use torrent_video_player::media::model::MediaItem;
    let inspection = Inspection::from_files(
        hash,
        "Source.Movie.2021.1080p",
        &[MediaFile::new(0, path, 2_000)],
        &MediaRules::default(),
    );
    MediaItem::from_inspection(&inspection, hash).remove(0)
}

fn restorable_torrent(hash: &str, reference: &str) -> TorrentView {
    TorrentView {
        id: hash.to_string(),
        info_hash: hash.to_string(),
        name: "Source.Movie.2021.1080p".to_string(),
        source_reference: reference.to_string(),
        source_engine: Some("demo".to_string()),
        download_dir: std::path::PathBuf::from("/tmp"),
        status: TorrentStatus::Completed,
        priority: 0,
        files: vec![TorrentFileEntry {
            file_index: 0,
            relative_path: "Source.Movie.2021.1080p.mkv".to_string(),
            size: 2_000,
            selected: true,
            is_video: true,
        }],
        selected_file: Some(0),
        stats: DownloadStats::default(),
        error: None,
        added_at: 10,
        updated_at: 10,
    }
}

#[test]
fn library_item_source_survives_restart_and_backfills_from_a_restored_torrent() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let restorable_hash = "e".repeat(40);
    let legacy_hash = "f".repeat(40);
    let reference = format!("magnet:?xt=urn:btih:{restorable_hash}");
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        let mut item = library_item(&restorable_hash, "Source.Movie.2021.1080p.mkv");
        item.attach_origin(&reference, Some("demo"));
        db.save_media_item(&item).unwrap();
        // An item written before origins existed has no key at all.
        let legacy = library_item(&legacy_hash, "Legacy.Movie.2021.1080p.mkv");
        db.save_media_item(&legacy).unwrap();
    }

    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    let restorable = coordinator
        .state()
        .media_items
        .iter()
        .find(|item| item.info_hash == restorable_hash)
        .cloned()
        .expect("restorable item loaded");
    assert_eq!(restorable.origin_reference(), Some(reference.as_str()));
    assert_eq!(
        restorable.origin.as_ref().unwrap().engine.as_deref(),
        Some("demo")
    );
    let legacy = coordinator
        .state()
        .media_items
        .iter()
        .find(|item| item.info_hash == legacy_hash)
        .cloned()
        .expect("legacy item loaded");
    assert!(
        legacy.origin.is_none(),
        "an item with no restored torrent must not invent a source"
    );

    // A restored torrent with the same infohash gives the legacy item a source,
    // and the backfill is written back so it survives the next restart.
    coordinator.state_mut().upsert_torrent(restorable_torrent(
        &legacy_hash,
        "https://example.test/movie.torrent",
    ));
    coordinator.load_media_library();
    let backfilled = coordinator
        .state()
        .media_items
        .iter()
        .find(|item| item.info_hash == legacy_hash)
        .cloned()
        .expect("backfilled item");
    assert_eq!(
        backfilled.origin_reference(),
        Some("https://example.test/movie.torrent")
    );

    let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
    let persisted = db.load_media_items().unwrap();
    let reloaded = persisted
        .iter()
        .find(|item| item.info_hash == legacy_hash)
        .expect("legacy item persisted");
    assert_eq!(
        reloaded.origin_reference(),
        Some("https://example.test/movie.torrent")
    );
    coordinator.execute(Command::Shutdown);
}

#[test]
fn restoring_a_library_item_re_adds_its_source_and_downloads_only_that_file() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&download_dir).unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "Show.S01E01.mp4", "mp4", 1.0, None);
    generate_video(&source_dir, "Show.S01E02.mp4", "mp4", 1.0, None);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("show.torrent"),
        Some(16 * 1024),
    );
    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    coordinator.execute(Command::AddTorrent {
        reference: fixture.torrent_path.to_string_lossy().to_string(),
        download_dir: Some(download_dir.clone()),
    });
    wait_until(
        || {
            coordinator.process_events();
            coordinator.state().media_items.len() == 2
        },
        Duration::from_secs(20),
        "media items registered from the torrent fixture",
    );

    let items = coordinator.state().media_items.clone();
    assert!(
        items
            .iter()
            .all(|item| item.origin_reference()
                == Some(fixture.torrent_path.to_string_lossy().as_ref())),
        "every item must remember the reference it was added with"
    );
    let episode_two = items
        .iter()
        .find(|item| item.video.relative_path.contains("E02"))
        .cloned()
        .expect("second episode item");
    let torrent_id = coordinator.state().torrents[0].id.clone();

    coordinator.execute(Command::RemoveTorrent {
        torrent_id,
        delete_files: false,
    });
    assert!(coordinator.state().torrents.is_empty());
    let survivor = coordinator
        .state()
        .media_items
        .iter()
        .find(|item| item.id == episode_two.id)
        .cloned()
        .expect("removing the torrent keeps the library item");
    assert_eq!(survivor.origin, episode_two.origin);

    coordinator.execute(Command::RestoreMediaSource {
        item_id: episode_two.id.clone(),
    });
    wait_until(
        || {
            coordinator.process_events();
            coordinator.state().torrents.iter().any(|t| {
                t.info_hash == episode_two.info_hash
                    && !t.files.is_empty()
                    && t.selected_file == Some(episode_two.video.torrent_file_index)
            })
        },
        Duration::from_secs(20),
        "restored torrent with the stored file selected",
    );
    let restored = coordinator
        .state()
        .torrents
        .iter()
        .find(|t| t.info_hash == episode_two.info_hash)
        .cloned()
        .expect("restored torrent");
    assert_eq!(
        restored.source_reference,
        fixture.torrent_path.to_string_lossy()
    );
    let selected: Vec<usize> = restored
        .files
        .iter()
        .filter(|file| file.selected)
        .map(|file| file.file_index)
        .collect();
    assert_eq!(
        selected,
        vec![episode_two.video.torrent_file_index],
        "a restore must download only the item that was asked for"
    );
    assert!(matches!(
        restored.status,
        TorrentStatus::Downloading | TorrentStatus::Queued | TorrentStatus::Completed
    ));
    coordinator.execute(Command::Shutdown);
}

#[test]
fn restoring_an_item_without_a_source_reports_it_and_adds_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let hash = "9".repeat(40);
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.save_media_item(&library_item(&hash, "Orphan.Movie.2021.1080p.mkv"))
            .unwrap();
    }
    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    let item_id = coordinator
        .state()
        .media_items
        .iter()
        .find(|item| item.info_hash == hash)
        .map(|item| item.id.clone())
        .expect("orphan item loaded");
    coordinator.execute(Command::RestoreMediaSource { item_id });
    coordinator.process_events();
    let notification = coordinator
        .state()
        .notification
        .as_ref()
        .expect("a refusal is reported to the user");
    assert!(notification.is_error);
    assert!(notification.message.contains("Source unavailable"));
    assert!(
        coordinator.state().torrents.is_empty(),
        "a refusal must never add a torrent"
    );
    coordinator.execute(Command::Shutdown);
}

#[test]
fn removing_a_history_entry_leaves_the_library_item_restorable() {
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    std::fs::create_dir_all(&download_dir).unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "History.Movie.mp4", "mp4", 1.0, None);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("history.torrent"),
        Some(16 * 1024),
    );
    let mut item = library_item(&fixture.info_hash, "History.Movie.mp4");
    // A local `.torrent` keeps the test offline; magnets are covered by the
    // duplicate-reuse path and need a peer to resolve.
    let reference = fixture.torrent_path.to_string_lossy().to_string();
    item.attach_origin(&reference, None);
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.save_media_item(&item).unwrap();
        db.record_playback_with_fallback(
            Some(&fixture.info_hash),
            Some(0),
            "History Movie",
            None,
            None,
            3.0,
            60.0,
        )
        .unwrap();
    }
    let mut coordinator =
        AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
    let history_id = coordinator
        .state()
        .history
        .iter()
        .find(|entry| entry.torrent_id.as_deref() == Some(fixture.info_hash.as_str()))
        .map(|entry| entry.id)
        .expect("history entry loaded");
    coordinator.execute(Command::RemoveHistoryEntry { id: history_id });
    assert!(
        coordinator
            .state()
            .history
            .iter()
            .all(|entry| entry.torrent_id.as_deref() != Some(fixture.info_hash.as_str())),
        "the history entry is gone"
    );
    let kept = coordinator
        .state()
        .media_items
        .iter()
        .find(|candidate| candidate.id == item.id)
        .cloned()
        .expect("the library item survives history removal");
    assert_eq!(
        kept.origin_reference(),
        Some(reference.as_str()),
        "the item can still restore itself"
    );

    coordinator.execute(Command::RestoreMediaSource { item_id: kept.id });
    wait_until(
        || {
            coordinator.process_events();
            coordinator
                .state()
                .torrents
                .iter()
                .any(|t| t.info_hash == fixture.info_hash && !t.files.is_empty())
        },
        Duration::from_secs(20),
        "torrent re-added from the stored magnet after history removal",
    );
    coordinator.execute(Command::Shutdown);
}
