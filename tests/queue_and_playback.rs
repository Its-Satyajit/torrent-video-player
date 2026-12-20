mod common;

use common::{Seeder, create_torrent_fixture, generate_large_video, generate_video};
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

struct Setup {
    tmp: tempfile::TempDir,
    coord: AppCoordinator,
    download_dir: std::path::PathBuf,
    data_dir: std::path::PathBuf,
    seeders: Vec<Seeder>,
}

impl Setup {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("dl");
        let coord = AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
        Self {
            tmp,
            coord,
            download_dir,
            data_dir,
            seeders: Vec::new(),
        }
    }

    fn add_torrent(&mut self, name: &str, large_secs: f32, kind_small: bool) -> String {
        let source_dir = self.tmp.path().join(format!("src-{name}"));
        if kind_small {
            generate_video(&source_dir, &format!("{name}.mp4"), "mp4", 1.0, None);
        } else {
            generate_large_video(&source_dir, &format!("{name}.mp4"), large_secs);
        }
        let fixture = create_torrent_fixture(
            &source_dir,
            &self.tmp.path().join(format!("{name}.torrent")),
            Some(32 * 1024),
        );
        let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
        let addr = seeder.addr;
        self.seeders.push(seeder);
        let peers: Vec<_> = self.seeders.iter().map(|s| s.addr).collect();
        self.coord.set_initial_peers_for_test(peers);
        self.coord.execute(Command::AddTorrent {
            reference: fixture.torrent_path.to_string_lossy().to_string(),
            download_dir: Some(self.download_dir.clone()),
        });
        let target_name = fixture.info_hash.clone();
        wait_until(
            || {
                self.coord.process_events();
                self.coord
                    .state()
                    .torrents
                    .iter()
                    .any(|t| t.info_hash == target_name && !t.files.is_empty())
            },
            Duration::from_secs(20),
            &format!("torrent {name} metadata resolve from {addr}"),
        );
        target_name
    }

    fn select_and_download(&mut self, info_hash: &str) {
        self.coord.execute(Command::SelectFile {
            torrent_id: info_hash.to_string(),
            file_index: 0,
        });
        self.coord.execute(Command::StartDownload {
            torrent_id: info_hash.to_string(),
        });
        self.coord.process_events();
    }

    fn status(&self, info_hash: &str) -> TorrentStatus {
        self.coord
            .state()
            .torrents
            .iter()
            .find(|t| t.info_hash == info_hash)
            .unwrap()
            .status
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.coord.shutdown();
        }));
        self.seeders.clear();
    }
}

#[test]
fn queue_runs_higher_priority_torrent_first_and_persists_priority() {
    let mut s = Setup::new();
    // Rate-limit so the active download stays in progress while queued ones are added.
    s.coord.state_mut().settings.max_concurrent_downloads = 1;
    s.coord.state_mut().settings.download_speed_limit_kbps = Some(32);

    let a = s.add_torrent("a", 4.0, false);
    s.select_and_download(&a);
    wait_until(
        || {
            s.coord.process_events();
            s.status(&a) == TorrentStatus::Downloading
        },
        Duration::from_secs(5),
        "first torrent downloading",
    );

    let b = s.add_torrent("b", 4.0, false);
    s.select_and_download(&b);
    let c = s.add_torrent("c", 4.0, false);
    s.select_and_download(&c);
    s.coord.process_events();
    assert_eq!(s.status(&a), TorrentStatus::Downloading);
    assert_eq!(s.status(&b), TorrentStatus::Queued);
    assert_eq!(s.status(&c), TorrentStatus::Queued);

    // Mark C (added last) as high priority.
    s.coord.execute(Command::SetTorrentPriority {
        torrent_id: c.clone(),
        priority: 1,
    });

    // Free the slot: C must start before B.
    s.coord.execute(Command::PauseDownload {
        torrent_id: a.clone(),
    });
    s.coord.process_events();
    assert_eq!(s.status(&a), TorrentStatus::Paused);
    assert_eq!(
        s.status(&c),
        TorrentStatus::Downloading,
        "high priority starts first"
    );
    assert_eq!(s.status(&b), TorrentStatus::Queued, "normal priority waits");

    // Priority is persisted in SQLite.
    let db = Database::open(&s.data_dir.join("library.sqlite3")).unwrap();
    let saved = db.list_torrents().unwrap();
    let saved_c = saved.iter().find(|t| t.info_hash == c).unwrap();
    assert_eq!(saved_c.priority, 1);
    let saved_b = saved.iter().find(|t| t.info_hash == b).unwrap();
    assert_eq!(saved_b.priority, 0);
}

#[test]
fn second_download_does_not_interfere_with_playback() {
    let mut s = Setup::new();
    s.coord.ensure_headless_player_for_test().unwrap();

    let a = s.add_torrent("play", 8.0, false);
    s.coord.execute(Command::PlayTorrent {
        torrent_id: a.clone(),
        file_index: 0,
    });
    wait_until(
        || {
            s.coord.process_events();
            let st = &s.coord.state().player;
            matches!(
                st.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && st.duration > 0.0
                && st.position > 0.2
        },
        Duration::from_secs(25),
        "first torrent playback started",
    );

    // A second download started during playback is held back: automatic
    // playback management keeps the bandwidth for the video being watched and
    // the episode that follows it.
    let b = s.add_torrent("other", 0.0, true);
    s.select_and_download(&b);
    let deadline = Instant::now() + Duration::from_secs(6);
    while Instant::now() < deadline {
        s.coord.process_events();
        std::thread::sleep(Duration::from_millis(25));
    }
    let held_back = s
        .coord
        .state()
        .torrents
        .iter()
        .find(|t| t.info_hash == b)
        .map(|t| t.stats.progress_bytes == 0 || t.status == TorrentStatus::Paused)
        .unwrap_or(false);
    let st = &s.coord.state().player;
    assert!(
        held_back,
        "an unrelated download must not compete with the video being watched"
    );
    assert_eq!(st.torrent_id.as_deref(), Some(a.as_str()));
    assert_ne!(st.status, PlaybackStatus::Failed);

    // Leaving the player gives the bandwidth back and the download proceeds.
    s.coord.execute(Command::StopPlayback);
    wait_until(
        || {
            s.coord.process_events();
            s.coord
                .state()
                .torrents
                .iter()
                .find(|t| t.info_hash == b)
                .map(|t| t.stats.progress_bytes > 0 || t.status == TorrentStatus::Completed)
                .unwrap_or(false)
        },
        Duration::from_secs(20),
        "the held-back download resumes once playback ends",
    );
}

#[test]
fn torrent_playback_resumes_when_opened_by_hand_after_restart() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_large_video(&source_dir, "restore.mp4", 8.0);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("restore.torrent"),
        Some(32 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("dl");

    let (info_hash, saved_position) = {
        let mut coord =
            AppCoordinator::new_local_test(data_dir.clone(), download_dir.clone()).unwrap();
        coord.set_initial_peers_for_test(vec![seeder.addr]);
        coord.ensure_headless_player_for_test().unwrap();
        coord.execute(Command::AddTorrent {
            reference: fixture.torrent_path.to_string_lossy().to_string(),
            download_dir: Some(download_dir.clone()),
        });
        let deadline = Instant::now() + Duration::from_secs(20);
        let info_hash = loop {
            coord.process_events();
            if let Some(view) = coord.state().torrents.iter().find(|t| !t.files.is_empty()) {
                break view.info_hash.clone();
            }
            if Instant::now() > deadline {
                panic!("torrent never resolved");
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        coord.execute(Command::PlayTorrent {
            torrent_id: info_hash.clone(),
            file_index: 0,
        });
        wait_until(
            || {
                coord.process_events();
                let p = &coord.state().player;
                matches!(
                    p.status,
                    PlaybackStatus::Playing | PlaybackStatus::Buffering
                ) && p.duration > 0.0
                    && p.position > 0.4
            },
            Duration::from_secs(25),
            "torrent playback before restart",
        );
        coord.execute(Command::PlaybackPause);
        coord.process_events();
        let saved = coord.state().player.position;
        coord.execute(Command::Shutdown);
        (info_hash, saved)
    };

    let mut coord = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();
    // The app no longer resumes on launch: it opens on Home and the torrent
    // waits. Opening it by hand (from History) resumes at the saved position.
    coord.process_events();
    std::thread::sleep(Duration::from_millis(500));
    coord.process_events();
    assert_eq!(
        coord.state().screen,
        torrent_video_player::core::state::Screen::Home,
        "the app opens on Home instead of resuming playback"
    );
    assert_eq!(coord.state().player.status, PlaybackStatus::Idle);
    let entry = coord
        .state()
        .history
        .first()
        .cloned()
        .expect("history keeps the last playback");
    coord.continue_history(&entry);
    wait_until(
        || {
            coord.process_events();
            let p = &coord.state().player;
            matches!(
                p.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && p.torrent_id.as_deref() == Some(info_hash.as_str())
                && p.duration > 0.0
                && p.position >= saved_position - 1.0
        },
        Duration::from_secs(30),
        "torrent playback resumes when opened by hand after a restart",
    );
    coord.execute(Command::Shutdown);
    seeder.stop();
}

/// A torrent with exactly one video must go resolve -> download -> playback with
/// no selection screen in between: this is the "straightforward torrent"
/// acceptance criterion for the redesign.
#[test]
fn single_video_torrent_auto_selects_and_starts_playback() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_large_video(&source_dir, "solo.mp4", 6.0);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("solo.torrent"),
        Some(32 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("dl");

    let mut coord = AppCoordinator::new_local_test(data_dir, download_dir.clone()).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();
    coord.execute(Command::AddTorrent {
        reference: fixture.torrent_path.to_string_lossy().to_string(),
        download_dir: Some(download_dir),
    });

    wait_until(
        || {
            coord.process_events();
            let p = &coord.state().player;
            matches!(
                p.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && p.torrent_id.is_some()
                && p.duration > 0.0
        },
        Duration::from_secs(30),
        "single-video torrent reaches playback without a selection step",
    );

    // The resolved torrent is downloading (not waiting for a manual choice) and
    // its only video file was selected automatically.
    let view = coord
        .state()
        .torrents
        .iter()
        .find(|t| t.info_hash == fixture.info_hash)
        .expect("resolved torrent");
    assert_ne!(
        view.status,
        TorrentStatus::AwaitingSelection,
        "a single-video torrent must not wait for manual file selection"
    );
    let videos: Vec<_> = view.files.iter().filter(|f| f.is_video).collect();
    assert_eq!(videos.len(), 1, "fixture has one video file");
    assert!(videos[0].selected, "the only video is selected");
    assert_eq!(
        coord.state().screen,
        torrent_video_player::core::state::Screen::Player,
        "playback opens without an intermediate screen"
    );

    coord.execute(Command::PlaybackPause);
    coord.execute(Command::Shutdown);
    seeder.stop();
}

/// A torrent video that finished replays from the beginning, not from the end.
#[test]
fn replaying_a_finished_torrent_video_starts_from_the_beginning() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "episode.mp4", "mp4", 5.0, Some(300));
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("episode.torrent"),
        Some(16 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let download_dir = tmp.path().join("dl");
    let mut coord =
        AppCoordinator::new_local_test(tmp.path().join("data"), download_dir.clone()).unwrap();
    coord.set_initial_peers_for_test(vec![seeder.addr]);
    coord.ensure_headless_player_for_test().unwrap();
    coord.execute(Command::AddTorrent {
        reference: fixture.torrent_path.to_string_lossy().to_string(),
        download_dir: Some(download_dir),
    });
    let info_hash = {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            coord.process_events();
            if let Some(view) = coord.state().torrents.iter().find(|t| !t.files.is_empty()) {
                break view.info_hash.clone();
            }
            assert!(Instant::now() < deadline, "torrent never resolved");
            std::thread::sleep(Duration::from_millis(25));
        }
    };
    coord.execute(Command::PlayTorrent {
        torrent_id: info_hash.clone(),
        file_index: 0,
    });
    wait_until(
        || {
            coord.process_events();
            let player = &coord.state().player;
            matches!(
                player.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && player.duration > 1.0
        },
        Duration::from_secs(20),
        "torrent playback start",
    );
    let duration = coord.state().player.duration;
    coord.execute(Command::PlaybackSeek {
        position: duration - 0.2,
    });
    wait_until(
        || {
            coord.process_events();
            coord.state().player.status == PlaybackStatus::Ended
        },
        Duration::from_secs(15),
        "torrent video reaching its end",
    );
    coord.execute(Command::PlaybackPause);
    coord.process_events();
    let entry = coord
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

    // Playing it again goes through `StreamReady`, which would otherwise resume
    // at the stored end position.
    coord.execute(Command::PlayTorrent {
        torrent_id: info_hash,
        file_index: 0,
    });
    wait_until(
        || {
            coord.process_events();
            let player = &coord.state().player;
            matches!(
                player.status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && player.position < 1.5
        },
        Duration::from_secs(20),
        "replay from the beginning",
    );
    coord.execute(Command::Shutdown);
    seeder.stop();
}
