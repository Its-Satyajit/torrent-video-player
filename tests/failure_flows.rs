mod common;

use common::{create_torrent_fixture, generate_large_video, Seeder};
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::core::state::{PlaybackStatus, TorrentStatus};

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
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("f.torrent"),
        Some(32 * 1024),
    );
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
        {
            if let Some(file) = view.files.iter().find(|f| f.is_video) {
                break (view.id.clone(), file.file_index, file.relative_path.clone());
            }
        }
        if Instant::now() > deadline {
            panic!(
                "torrent never resolved: {:?}",
                coordinator.state().torrents
            );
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
        coordinator.state().torrents.iter().all(|t| t.id != torrent_id),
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
