mod common;

use common::generate_video;
use std::time::{Duration, Instant};
use torrent_video_player::core::state::PlaybackStatus;
use torrent_video_player::playback::Mpv;
use torrent_video_player::playback::PlayerController;

fn pump_player(player: &mut PlayerController, timeout: Duration, mut ready: impl FnMut(&PlayerController) -> bool) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        player.process_events();
        if ready(player) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!(
        "timed out; state={:?}",
        player.state()
    );
}

#[test]
fn playback_pause_seek_volume_and_stop_for_mp4_and_mkv() {
    let tmp = tempfile::tempdir().unwrap();
    let mp4 = generate_video(tmp.path(), "test.mp4", "mp4", 2.5, None);
    let mkv = generate_video(tmp.path(), "test.mkv", "mkv", 2.5, None);

    for path in [&mp4, &mkv] {
        let mut player = PlayerController::new();
        player.ensure_headless_backend(80.0).unwrap();
        player.open_local(path).unwrap();
        assert_eq!(player.state().status, PlaybackStatus::Opening);
        player.play().unwrap();

        pump_player(&mut player, Duration::from_secs(8), |p| {
            matches!(p.state().status, PlaybackStatus::Playing | PlaybackStatus::Buffering)
                && p.state().duration > 0.0
        });
        assert!(player.state().duration > 1.0);
        assert!(matches!(
            player.state().status,
            PlaybackStatus::Playing | PlaybackStatus::Buffering
        ));

        // Position advances.
        let start = Instant::now();
        let initial_pos = player.state().position;
        pump_player(&mut player, Duration::from_secs(5), |p| {
            p.state().position > initial_pos + 0.1
        });
        assert!(start.elapsed() < Duration::from_secs(5));

        // Pause and verify state is Paused and position stops moving.
        player.pause().unwrap();
        pump_player(&mut player, Duration::from_secs(3), |p| {
            p.state().status == PlaybackStatus::Paused
        });
        let paused_pos = player.state().position;
        std::thread::sleep(Duration::from_millis(250));
        player.process_events();
        assert_eq!(player.state().status, PlaybackStatus::Paused);
        assert!((player.state().position - paused_pos).abs() < 0.4);

        // Seek works (including backward and forward).
        player.seek_absolute(1.0).unwrap();
        assert_eq!(player.state().status, PlaybackStatus::Seeking);
        pump_player(&mut player, Duration::from_secs(5), |p| {
            p.state().status == PlaybackStatus::Paused && (p.state().position - 1.0).abs() < 0.5
        });

        // Volume and mute.
        player.set_volume(35.0).unwrap();
        assert!((player.state().volume - 35.0).abs() < 0.5);
        player.toggle_mute().unwrap();
        assert!(player.state().muted);
        player.toggle_mute().unwrap();
        assert!(!player.state().muted);

        // Resume from seek and seek into the end.
        player.play().unwrap();
        pump_player(&mut player, Duration::from_secs(4), |p| {
            p.state().status == PlaybackStatus::Playing
        });
        player.seek_absolute(player.state().duration - 0.2).unwrap();
        pump_player(&mut player, Duration::from_secs(6), |p| {
            p.state().status == PlaybackStatus::Ended
        });

        // Stop resets state.
        player.stop().unwrap();
        assert_eq!(player.state().status, PlaybackStatus::Idle);
        player.shutdown();
        assert!(!player.has_backend());
    }
}

#[test]
fn unsupported_and_missing_files_fail_cleanly() {
    let tmp = tempfile::tempdir().unwrap();
    let bogus = tmp.path().join("bogus.mp4");
    std::fs::write(&bogus, b"this is definitely not a video file").unwrap();

    let mut player = PlayerController::new();
    player.ensure_headless_backend(50.0).unwrap();
    player.open_local(&bogus).unwrap();
    player.play().unwrap();
    pump_player(&mut player, Duration::from_secs(6), |p| {
        p.state().status == PlaybackStatus::Failed
    });
    assert!(player.state().error.is_some());

    let missing = tmp.path().join("does-not-exist.mp4");
    let err = player.open_local(&missing).unwrap_err();
    assert!(err.to_string().contains("file not found"));
    assert_eq!(player.state().status, PlaybackStatus::Failed);
}

#[test]
fn video_formats_and_metadata_at_end() {
    let tmp = tempfile::tempdir().unwrap();
    // MP4 without faststart places moov metadata at the end of the file.
    let path = tmp.path().join("moov-at-end.mp4");
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-hide_banner", "-loglevel", "error", "-y",
            "-f", "lavfi", "-i", "testsrc=size=320x240:rate=24",
            "-f", "lavfi", "-i", "sine=frequency=440",
            "-t", "1.5",
            "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
            "-c:a", "aac", "-shortest",
        ])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());

    let mut player = PlayerController::new();
    player.ensure_headless_backend(60.0).unwrap();
    player.open_local(&path).unwrap();
    player.play().unwrap();
    pump_player(&mut player, Duration::from_secs(8), |p| {
        matches!(p.state().status, PlaybackStatus::Playing | PlaybackStatus::Buffering)
            && p.state().duration > 0.0
    });
    assert!(player.state().duration > 0.5);
}

#[test]
fn mpv_instance_exposes_clean_shutdown() {
    let mpv = Mpv::new_headless(&[]).unwrap();
    assert!(Mpv::client_api_version() > 0);
    drop(mpv);

    // A second instance can be created after the first is destroyed.
    let mpv2 = Mpv::new_headless(&[]).unwrap();
    assert!(mpv2.get_property_flag("pause").is_some());
}

#[test]
fn webm_vp9_if_available() {
    let tmp = tempfile::tempdir().unwrap();
    let path = generate_video(tmp.path(), "test.webm", "webm", 1.0, None);
    let mut player = PlayerController::new();
    player.ensure_headless_backend(60.0).unwrap();
    player.open_local(&path).unwrap();
    player.play().unwrap();
    pump_player(&mut player, Duration::from_secs(8), |p| {
        matches!(p.state().status, PlaybackStatus::Playing | PlaybackStatus::Buffering)
            && p.state().duration > 0.0
    });
}
