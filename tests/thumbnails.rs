mod common;

use common::{Seeder, create_torrent_fixture, generate_video};
use std::time::{Duration, Instant};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::core::state::TorrentStatus;
use torrent_video_player::library::thumbnails::{generate_thumbnail, local_thumbnail_path};

const PNG_MAGIC: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn wait_until(mut condition: impl FnMut() -> bool, timeout: Duration, what: &str) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if condition() {
            return;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    panic!("timed out waiting for {what}");
}

#[test]
fn generate_thumbnail_creates_png_and_keeps_existing_output() {
    let tmp = tempfile::tempdir().unwrap();
    let video = generate_video(tmp.path(), "thumb.mp4", "mp4", 1.5, None);
    let output = tmp.path().join("thumbs").join("thumb.png");

    generate_thumbnail(&video, &output).unwrap();
    let bytes = std::fs::read(&output).unwrap();
    assert!(bytes.len() > 500, "thumbnail too small: {}", bytes.len());
    assert_eq!(&bytes[..8], PNG_MAGIC, "output should be a PNG");

    // Existing output is left alone (idempotent skip).
    std::fs::write(&output, b"keep-existing").unwrap();
    generate_thumbnail(&video, &output).unwrap();
    assert_eq!(std::fs::read(&output).unwrap(), b"keep-existing");
}

#[test]
fn generate_thumbnail_fails_cleanly_for_bad_input() {
    let tmp = tempfile::tempdir().unwrap();
    let bogus = tmp.path().join("not-a-video.mp4");
    std::fs::write(&bogus, b"garbage bytes").unwrap();
    let output = tmp.path().join("bad.png");
    assert!(generate_thumbnail(&bogus, &output).is_err());
    assert!(!output.exists());

    let missing = tmp.path().join("missing.mp4");
    assert!(generate_thumbnail(&missing, &output).is_err());
    assert!(!output.exists());
}

#[test]
fn opening_local_file_generates_thumbnail_asynchronously() {
    let tmp = tempfile::tempdir().unwrap();
    let video = generate_video(tmp.path(), "local.mp4", "mp4", 1.5, None);
    let mut coordinator =
        AppCoordinator::new_local_test(tmp.path().join("data"), tmp.path().join("dl")).unwrap();
    coordinator.play_local_for_test(video.clone());

    wait_until(
        || {
            coordinator.process_events();
            coordinator.thumbnail_for_local(&video).is_some()
        },
        Duration::from_secs(10),
        "local thumbnail generation",
    );
    let thumb = coordinator.thumbnail_for_local(&video).unwrap();
    assert_eq!(
        thumb,
        local_thumbnail_path(&tmp.path().join("data").join("thumbnails"), &video)
    );
    let bytes = std::fs::read(&thumb).unwrap();
    assert_eq!(&bytes[..8], PNG_MAGIC);
    coordinator.shutdown();
}

#[test]
fn completed_torrent_generates_thumbnail() {
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("src");
    generate_video(&source_dir, "movie.mp4", "mp4", 1.0, None);
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("movie.torrent"),
        Some(16 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);

    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("dl");
    let mut coordinator = AppCoordinator::new_local_test(data_dir, download_dir.clone()).unwrap();
    // This test verifies post-completion thumbnail generation; keep the file.
    coordinator.state_mut().settings.keep_downloaded_files = true;
    coordinator.set_initial_peers_for_test(vec![seeder.addr]);
    coordinator.execute(Command::AddTorrent {
        reference: fixture.torrent_path.to_string_lossy().to_string(),
        download_dir: Some(download_dir),
    });

    let deadline = Instant::now() + Duration::from_secs(20);
    let info_hash = loop {
        coordinator.process_events();
        if let Some(view) = coordinator
            .state()
            .torrents
            .iter()
            .find(|t| !t.files.is_empty())
        {
            break view.info_hash.clone();
        }
        if Instant::now() > deadline {
            panic!("torrent never resolved");
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    coordinator.execute(Command::SelectFile {
        torrent_id: info_hash.clone(),
        file_index: 0,
    });
    coordinator.execute(Command::StartDownload {
        torrent_id: info_hash.clone(),
    });

    wait_until(
        || {
            coordinator.process_events();
            coordinator
                .state()
                .torrents
                .iter()
                .any(|t| t.info_hash == info_hash && t.status == TorrentStatus::Completed)
                && coordinator.thumbnail_for_torrent(&info_hash, 0).is_some()
        },
        Duration::from_secs(25),
        "completed torrent thumbnail",
    );
    let thumb = coordinator.thumbnail_for_torrent(&info_hash, 0).unwrap();
    let bytes = std::fs::read(&thumb).unwrap();
    assert_eq!(&bytes[..8], PNG_MAGIC);
    coordinator.shutdown();
    seeder.stop();
}
