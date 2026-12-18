mod common;

use common::{ffmpeg_encoder_available, generate_large_video, generate_video};
use std::time::{Duration, Instant};
use torrent_video_player::core::state::PlaybackStatus;
use torrent_video_player::playback::Mpv;
use torrent_video_player::playback::PlayerController;

fn pump_player(
    player: &mut PlayerController,
    timeout: Duration,
    mut ready: impl FnMut(&PlayerController) -> bool,
) {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        player.process_events();
        if ready(player) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out; state={:?}", player.state());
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
            matches!(
                p.state().status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            ) && p.state().duration > 0.0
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
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=320x240:rate=24",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440",
            "-t",
            "1.5",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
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
        matches!(
            p.state().status,
            PlaybackStatus::Playing | PlaybackStatus::Buffering
        ) && p.state().duration > 0.0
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
        matches!(
            p.state().status,
            PlaybackStatus::Playing | PlaybackStatus::Buffering
        ) && p.state().duration > 0.0
    });
}

fn opens_and_reports_duration(path: &std::path::Path) {
    let mut player = PlayerController::new();
    player.ensure_headless_backend(60.0).unwrap();
    player.open_local(path).unwrap();
    player.play().unwrap();
    pump_player(&mut player, Duration::from_secs(15), |p| {
        matches!(
            p.state().status,
            PlaybackStatus::Playing | PlaybackStatus::Buffering
        ) && p.state().duration > 0.0
    });
    assert!(
        player.state().duration > 0.3,
        "duration was {}",
        player.state().duration
    );
    player.stop().unwrap();
    player.shutdown();
}

#[test]
fn mkv_hevc_plays_if_available() {
    if !ffmpeg_encoder_available("libx265") {
        eprintln!("skipping: ffmpeg has no libx265 encoder");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let path = generate_video(tmp.path(), "hevc.mkv", "mkv-hevc", 1.5, None);
    opens_and_reports_duration(&path);
}

#[test]
fn webm_av1_plays_if_available() {
    if !ffmpeg_encoder_available("libsvtav1") && !ffmpeg_encoder_available("libaom-av1") {
        eprintln!("skipping: ffmpeg has no AV1 encoder");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let path = generate_video(tmp.path(), "av1.webm", "webm-av1", 1.5, None);
    opens_and_reports_duration(&path);
}

#[test]
fn high_bitrate_large_video_plays() {
    let tmp = tempfile::tempdir().unwrap();
    let path = generate_large_video(tmp.path(), "large.mp4", 4.0);
    let size = std::fs::metadata(&path).unwrap().len();
    assert!(size > 400 * 1024, "large fixture was only {size} bytes");
    opens_and_reports_duration(&path);
}

#[test]
fn broken_container_fails_cleanly() {
    let tmp = tempfile::tempdir().unwrap();
    // MP4 without faststart: moov atom lives at the end, truncating it breaks the container.
    let path = tmp.path().join("broken.mp4");
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=320x240:rate=24",
            "-t",
            "1.5",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    let len = std::fs::metadata(&path).unwrap().len();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(len / 2).unwrap();

    let mut player = PlayerController::new();
    player.ensure_headless_backend(50.0).unwrap();
    player.open_local(&path).unwrap();
    player.play().unwrap();
    pump_player(&mut player, Duration::from_secs(8), |p| {
        p.state().status == PlaybackStatus::Failed
    });
    assert!(player.state().error.is_some());
}

#[test]
fn open_without_backend_returns_error() {
    let tmp = tempfile::tempdir().unwrap();
    let video = generate_video(tmp.path(), "x.mp4", "mp4", 0.5, None);
    let mut player = PlayerController::new();
    let err = player.open_local(&video).unwrap_err();
    assert!(err.to_string().contains("not initialized"));
    let err = player
        .open_registered_stream("token", 10, "x".into(), None, None)
        .unwrap_err();
    assert!(err.to_string().contains("not initialized"));
}

#[test]
fn player_speed_audio_and_subtitle_controls_via_libmpv() {
    let tmp = tempfile::tempdir().unwrap();
    let mp4 = generate_video(tmp.path(), "tracks.mp4", "mp4", 2.0, None);
    let mut player = PlayerController::new();
    player.ensure_headless_backend(80.0).unwrap();
    player.open_local(&mp4).unwrap();
    player.play().unwrap();
    pump_player(&mut player, Duration::from_secs(8), |p| {
        p.state().duration > 0.0
            && matches!(
                p.state().status,
                PlaybackStatus::Playing | PlaybackStatus::Buffering
            )
    });

    // The generated fixture has one audio track (sine) and no subtitles.
    assert_eq!(
        player.state().audio_tracks.len(),
        1,
        "state={:?}",
        player.state()
    );
    assert!(player.state().subtitle_tracks.is_empty());
    let audio_id = player.state().audio_tracks[0].id;

    // Speed changes are applied and reported.
    player.set_speed(1.5).unwrap();
    assert_eq!(player.state().speed, 1.5);
    player.set_speed(99.0).unwrap();
    assert_eq!(player.state().speed, 4.0);
    let start = std::time::Instant::now();
    let initial_pos = player.state().position;
    pump_player(&mut player, Duration::from_secs(5), |p| {
        p.state().position > initial_pos + 0.1
    });
    assert!(start.elapsed() < Duration::from_secs(5));

    // Audio track selection succeeds for the reported track.
    player.select_audio_track(audio_id).unwrap();
    assert!(player.state().audio_tracks.iter().any(|t| t.selected));

    // Disabling subtitles with no subtitle track present is a no-op success.
    player.select_subtitle_track(None).unwrap();
    assert!(player.state().subtitle_tracks.is_empty());

    // Stop resets the speed and clears the track lists.
    player.stop().unwrap();
    assert_eq!(player.state().speed, 1.0);
    assert!(player.state().audio_tracks.is_empty());
}
