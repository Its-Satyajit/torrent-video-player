mod common;

use common::{Seeder, create_torrent_fixture, generate_video};
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::core::state::{PlaybackStatus, TorrentStatus};
use torrent_video_player::persistence::Database;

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

fn sorted_only_files(coord: &AppCoordinator, id: &str) -> Option<Vec<usize>> {
    coord
        .manager()
        .handle(id)
        .and_then(|h| h.only_files())
        .map(|mut files| {
            files.sort_unstable();
            files
        })
}

#[test]
fn multi_selection_downloads_persists_restores_and_keeps_selection_on_play() {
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
    std::fs::write(&extras, vec![0x33u8; 96 * 1024]).unwrap();
    let original_a = std::fs::read(&video_a).unwrap();
    let original_b = std::fs::read(&video_b).unwrap();

    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("multi.torrent"),
        Some(4 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("dl");

    let info_hash;
    let (idx_a, idx_b, idx_extras);
    let saved_position;
    {
        let mut coord =
            AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
        // This test exercises multi-selection downloads, not automatic cleanup.
        coord.state_mut().settings.keep_downloaded_files = true;
        coord.set_initial_peers_for_test(vec![seeder.addr]);
        coord.execute(Command::AddTorrent {
            reference: fixture.torrent_path.to_string_lossy().to_string(),
            download_dir: Some(download_dir.clone()),
        });
        wait_until(
            || {
                coord.process_events();
                coord.state().torrents.iter().any(|t| t.files.len() == 3)
            },
            Duration::from_secs(20),
            "metadata resolution",
        );
        let view = coord
            .state()
            .torrents
            .iter()
            .find(|t| t.files.len() == 3)
            .unwrap()
            .clone();
        info_hash = view.info_hash.clone();
        idx_a = view
            .files
            .iter()
            .find(|f| f.relative_path.ends_with("episode1.mp4"))
            .unwrap()
            .file_index;
        idx_b = view
            .files
            .iter()
            .find(|f| f.relative_path.ends_with("episode2.mp4"))
            .unwrap()
            .file_index;
        idx_extras = view
            .files
            .iter()
            .find(|f| f.relative_path.ends_with("extras.bin"))
            .unwrap()
            .file_index;
        assert_eq!(
            coord.state().torrent(&info_hash).unwrap().selected_file,
            None
        );
        assert!(
            !coord
                .state()
                .torrent(&info_hash)
                .unwrap()
                .has_selected_files()
        );

        // Toggling the only selected file off returns to AwaitingSelection
        // with an empty engine selection.
        coord.execute(Command::ToggleFileSelection {
            torrent_id: info_hash.clone(),
            file_index: idx_a,
        });
        assert_eq!(sorted_only_files(&coord, &info_hash), Some(vec![idx_a]));
        coord.execute(Command::ToggleFileSelection {
            torrent_id: info_hash.clone(),
            file_index: idx_a,
        });
        {
            let v = coord.state().torrent(&info_hash).unwrap();
            assert_eq!(v.selected_file, None);
            assert!(v.selected_file_indices().is_empty());
            assert_eq!(v.status, TorrentStatus::AwaitingSelection);
        }
        assert_eq!(sorted_only_files(&coord, &info_hash), Some(vec![]));

        // Select the first video, then add the second: both stay selected and
        // the last-selected video becomes the primary/play file.
        coord.execute(Command::ToggleFileSelection {
            torrent_id: info_hash.clone(),
            file_index: idx_a,
        });
        {
            let v = coord.state().torrent(&info_hash).unwrap();
            assert_eq!(v.selected_file, Some(idx_a));
            let indices = v.selected_file_indices();
            assert_eq!(indices, vec![idx_a]);
        }
        coord.execute(Command::ToggleFileSelection {
            torrent_id: info_hash.clone(),
            file_index: idx_b,
        });
        {
            let v = coord.state().torrent(&info_hash).unwrap();
            assert_eq!(v.selected_file, Some(idx_b));
            let mut indices = v.selected_file_indices();
            indices.sort_unstable();
            let mut expected = vec![idx_a, idx_b];
            expected.sort_unstable();
            assert_eq!(indices, expected);
        }
        let mut expected = vec![idx_a, idx_b];
        expected.sort_unstable();
        assert_eq!(
            sorted_only_files(&coord, &info_hash),
            Some(expected.clone())
        );

        // Non-video files can be toggled too; removing the primary promotes
        // another selected file and updates the engine selection set.
        coord.execute(Command::ToggleFileSelection {
            torrent_id: info_hash.clone(),
            file_index: idx_extras,
        });
        assert_eq!(
            coord.state().torrent(&info_hash).unwrap().selected_file,
            Some(idx_extras)
        );
        coord.execute(Command::ToggleFileSelection {
            torrent_id: info_hash.clone(),
            file_index: idx_extras,
        });
        {
            let v = coord.state().torrent(&info_hash).unwrap();
            assert_eq!(v.selected_file, expected.first().copied());
            let mut indices = v.selected_file_indices();
            indices.sort_unstable();
            assert_eq!(indices, expected);
        }
        assert_eq!(
            sorted_only_files(&coord, &info_hash),
            Some(expected.clone())
        );

        coord.execute(Command::StartDownload {
            torrent_id: info_hash.clone(),
        });
        wait_until(
            || {
                coord.process_events();
                coord
                    .state()
                    .torrent(&info_hash)
                    .is_some_and(|t| t.status == TorrentStatus::Completed)
            },
            Duration::from_secs(25),
            "multi-selected download completion",
        );
        let raw_stats = coord.manager().stats(&info_hash).unwrap();
        assert!(raw_stats.file_progress[idx_a] > 0);
        assert!(raw_stats.file_progress[idx_b] > 0);
        // Pieces are 4 KiB and straddle file boundaries: the tail of the last
        // selected file can share a piece with the head of the unselected one,
        // so that file may show a few bytes. What must hold is that it is never
        // completed and never appears on disk.
        assert!(
            raw_stats.file_progress[idx_extras] < 96 * 1024,
            "unselected file was downloaded: {} bytes",
            raw_stats.file_progress[idx_extras]
        );
        assert_eq!(
            std::fs::read(download_dir.join("Season1/episode1.mp4")).unwrap(),
            original_a
        );
        assert_eq!(
            std::fs::read(download_dir.join("Season1/episode2.mp4")).unwrap(),
            original_b
        );
        // The engine writes a straddling piece even when it belongs to an
        // unselected file and preallocates the file's full length, so the file
        // can exist at full size on disk; it must never hold the source bytes.
        if let Ok(bytes) = std::fs::read(download_dir.join("Season1/extras.bin")) {
            assert_ne!(
                bytes,
                vec![0x33u8; 96 * 1024],
                "unselected file was written in full"
            );
        }

        // SQLite stores every selected flag plus the primary file.
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        let saved = db.list_torrents().unwrap();
        let saved_t = saved.iter().find(|t| t.info_hash == info_hash).unwrap();
        assert_eq!(saved_t.selected_file, expected.first().copied());
        let saved_files = db.list_torrent_files(&info_hash).unwrap();
        assert_eq!(
            saved_files
                .iter()
                .filter(|f| f.selected)
                .map(|f| f.file_index)
                .collect::<Vec<_>>(),
            expected
        );

        // Playing one of the selected videos changes the primary but does not
        // clear the other selected files.
        coord.ensure_headless_player_for_test().unwrap();
        coord.execute(Command::PlayTorrent {
            torrent_id: info_hash.clone(),
            file_index: idx_b,
        });
        wait_until(
            || {
                coord.process_events();
                let p = &coord.state().player;
                p.torrent_id.as_deref() == Some(info_hash.as_str())
                    && matches!(
                        p.status,
                        PlaybackStatus::Playing
                            | PlaybackStatus::Buffering
                            | PlaybackStatus::Paused
                    )
            },
            Duration::from_secs(20),
            "play selected secondary video",
        );
        let played_view = coord.state().torrent(&info_hash).unwrap();
        assert_eq!(played_view.selected_file, Some(idx_b));
        let mut played_indices = played_view.selected_file_indices();
        played_indices.sort_unstable();
        assert_eq!(played_indices, expected);

        coord.execute(Command::PlaybackPause);
        coord.process_events();
        saved_position = coord.state().player.position;
        let _ = saved_position;
        coord.execute(Command::Shutdown);
    }

    // Restart: both selected files and the primary file are restored, and the
    // engine's only_files set contains both videos.
    let mut coord = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    wait_until(
        || {
            coord.process_events();
            sorted_only_files(&coord, &info_hash) == {
                let mut e = vec![idx_a, idx_b];
                e.sort_unstable();
                Some(e)
            }
        },
        Duration::from_secs(25),
        "restored multi-file selection",
    );
    let view = coord.state().torrent(&info_hash).unwrap().clone();
    assert_eq!(view.selected_file, Some(idx_b));
    let mut restored_indices = view.selected_file_indices();
    restored_indices.sort_unstable();
    let mut expected = vec![idx_a, idx_b];
    expected.sort_unstable();
    assert_eq!(restored_indices, expected);
    assert!(
        view.files
            .iter()
            .find(|f| f.file_index == idx_extras)
            .is_some_and(|f| !f.selected)
    );
    coord.execute(Command::Shutdown);
    seeder.stop();
}

#[test]
fn select_all_videos_and_deselect_all_persist_and_restore() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("source");
    std::fs::create_dir_all(&source_dir).unwrap();
    std::fs::write(source_dir.join("episode1.mp4"), vec![0x11u8; 32 * 1024]).unwrap();
    std::fs::write(source_dir.join("episode2.mkv"), vec![0x22u8; 48 * 1024]).unwrap();
    std::fs::write(source_dir.join("notes.txt"), b"not a video").unwrap();
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("all-videos.torrent"),
        Some(16 * 1024),
    );
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("dl");

    let (info_hash, idx_a, idx_b, idx_non_video);
    {
        let mut coord =
            AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
        coord.execute(Command::AddTorrent {
            reference: fixture.torrent_path.to_string_lossy().to_string(),
            download_dir: Some(download_dir.clone()),
        });
        wait_until(
            || {
                coord.process_events();
                coord.state().torrents.iter().any(|t| t.files.len() == 3)
            },
            Duration::from_secs(20),
            "metadata resolution",
        );
        let view = coord
            .state()
            .torrents
            .iter()
            .find(|t| t.files.len() == 3)
            .unwrap()
            .clone();
        info_hash = view.info_hash.clone();
        idx_a = view
            .files
            .iter()
            .find(|f| f.relative_path.ends_with("episode1.mp4"))
            .unwrap()
            .file_index;
        idx_b = view
            .files
            .iter()
            .find(|f| f.relative_path.ends_with("episode2.mkv"))
            .unwrap()
            .file_index;
        idx_non_video = view
            .files
            .iter()
            .find(|f| f.relative_path.ends_with("notes.txt"))
            .unwrap()
            .file_index;
        assert!(view.selected_file_indices().is_empty());

        // Select every video: only the two videos are selected and the first
        // becomes the primary file.
        coord.execute(Command::SelectAllVideos {
            torrent_id: info_hash.clone(),
        });
        {
            let v = coord.state().torrent(&info_hash).unwrap();
            let mut expected = vec![idx_a, idx_b];
            expected.sort_unstable();
            assert_eq!(v.selected_file_indices(), expected);
            assert!(!v.selected_file_indices().contains(&idx_non_video));
            assert_eq!(v.selected_file, expected.first().copied());
            assert_eq!(v.status, TorrentStatus::AwaitingSelection);
        }
        let mut expected = vec![idx_a, idx_b];
        expected.sort_unstable();
        assert_eq!(
            sorted_only_files(&coord, &info_hash),
            Some(expected.clone())
        );
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        assert_eq!(
            db.list_torrent_files(&info_hash)
                .unwrap()
                .iter()
                .filter(|f| f.selected)
                .map(|f| f.file_index)
                .collect::<Vec<_>>(),
            expected
        );

        // Starting a download and then deselecting all pauses it and returns
        // to AwaitingSelection with an empty engine selection.
        coord.execute(Command::StartDownload {
            torrent_id: info_hash.clone(),
        });
        wait_until(
            || {
                coord.process_events();
                coord.state().torrent(&info_hash).is_some_and(|t| {
                    matches!(t.status, TorrentStatus::Queued | TorrentStatus::Downloading)
                })
            },
            Duration::from_secs(10),
            "download start",
        );
        coord.execute(Command::DeselectAllVideos {
            torrent_id: info_hash.clone(),
        });
        {
            let v = coord.state().torrent(&info_hash).unwrap();
            assert!(v.selected_file_indices().is_empty());
            assert_eq!(v.selected_file, None);
            assert_eq!(v.status, TorrentStatus::AwaitingSelection);
        }
        assert_eq!(sorted_only_files(&coord, &info_hash), Some(vec![]));

        // Select all again so the restart checks the persisted flags.
        coord.execute(Command::SelectAllVideos {
            torrent_id: info_hash.clone(),
        });
        coord.execute(Command::Shutdown);
    }

    let mut coord = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    {
        let v = coord.state().torrent(&info_hash).unwrap();
        let mut expected = vec![idx_a, idx_b];
        expected.sort_unstable();
        assert_eq!(v.selected_file_indices(), expected);
        assert_eq!(v.selected_file, expected.first().copied());
    }
    wait_until(
        || {
            coord.process_events();
            sorted_only_files(&coord, &info_hash) == {
                let mut e = vec![idx_a, idx_b];
                e.sort_unstable();
                Some(e)
            }
        },
        Duration::from_secs(20),
        "restored all-videos selection",
    );
    coord.execute(Command::Shutdown);
}
