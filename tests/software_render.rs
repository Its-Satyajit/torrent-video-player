mod common;

use std::time::{Duration, Instant};
use tempfile::TempDir;
use torrent_video_player::playback::backend::Mpv;
use torrent_video_player::playback::software_surface::{
    SoftwareRenderSurface, software_render_size,
};

#[test]
fn software_render_size_caps_long_side_and_preserves_aspect() {
    assert_eq!(software_render_size(884, 656), (884, 656));
    assert_eq!(software_render_size(1920, 1080), (960, 540));
    assert_eq!(software_render_size(1080, 1920), (540, 960));
    assert_eq!(software_render_size(0, 0), (2, 2));
}

#[test]
fn software_renderer_produces_bgra_video_frames() {
    if !common::ffmpeg_available() {
        eprintln!("skipping: ffmpeg not available");
        return;
    }
    let dir = TempDir::new().unwrap();
    let video = common::generate_video(dir.path(), "sw.mp4", "mp4", 2.0, None);
    let mpv = Mpv::new_with_wid(
        None,
        None,
        &[
            ("vo", "libmpv"),
            ("ao", "null"),
            ("hwdec", "no"),
            ("video-timing-offset", "0"),
        ],
    )
    .unwrap();
    let mut surface = SoftwareRenderSurface::new(&mpv).unwrap();
    mpv.load_path(&video).unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut rendered = None;
    while Instant::now() < deadline {
        mpv.poll_events();
        if let Some(frame) = surface.render(320, 180).unwrap() {
            let first = &frame.bgra[..4];
            let has_variation = frame
                .bgra
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[..3] != first[..3]);
            if has_variation {
                rendered = Some(frame);
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let frame = rendered.expect("software renderer did not produce a video frame");
    assert_eq!((frame.width, frame.height), (320, 180));
    assert_eq!(frame.bgra.len(), 320 * 180 * 4);
    assert!(frame.bgra.as_chunks::<4>().0.iter().all(|px| px[3] == 255));
    let first = &frame.bgra[..4];
    let has_variation = frame
        .bgra
        .as_chunks::<4>()
        .0
        .iter()
        .any(|px| px[..3] != first[..3]);
    assert!(has_variation, "rendered frame was a flat color");
    assert!(
        frame
            .bgra
            .as_chunks::<4>()
            .0
            .iter()
            .any(|px| px[..3] != [0, 0, 0])
    );
    let _image = frame.into_render_image().unwrap();
}
