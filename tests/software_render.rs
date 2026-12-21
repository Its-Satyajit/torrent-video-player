mod common;

use std::time::{Duration, Instant};
use tempfile::TempDir;
use torrent_video_player::playback::backend::Mpv;
use torrent_video_player::playback::software_surface::{
    SoftwareRenderSurface, software_render_size,
};
use torrent_video_player::playback::wake::WakeSignal;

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
    let bad = frame
        .bgra
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter(|(_, px)| px[3] != 255)
        .collect::<Vec<_>>();
    assert!(
        bad.is_empty(),
        "non-opaque alpha at {} of {} pixels, first {:?} (alpha values {:?})",
        bad.len(),
        frame.bgra.len() / 4,
        bad.first(),
        frame
            .bgra
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[3] != 255)
            .take(8)
            .map(|px| px[3])
            .collect::<Vec<_>>()
    );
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

#[test]
fn software_renderer_wakes_the_foreground_signal_for_new_frames() {
    if !common::ffmpeg_available() {
        eprintln!("skipping: ffmpeg not available");
        return;
    }
    let dir = TempDir::new().unwrap();
    let video = common::generate_video(dir.path(), "wake.mp4", "mp4", 2.0, None);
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
    let surface = SoftwareRenderSurface::new(&mpv).unwrap();
    let (waker, mut signal) = WakeSignal::new();
    surface.set_waker(waker);
    mpv.load_path(&video).unwrap();

    // mpv's render update callback wakes the signal once frames are ready.
    assert!(
        wait_or_timeout(&mut signal, Duration::from_secs(5)),
        "mpv should wake the foreground signal when a video frame is ready"
    );

    // Asking for a redraw also wakes it.
    surface.request_redraw();
    assert!(
        wait_or_timeout(&mut signal, Duration::from_secs(1)),
        "request_redraw should wake the foreground signal"
    );
}

fn wait_or_timeout(signal: &mut WakeSignal, timeout: Duration) -> bool {
    let (tx, rx) = futures::channel::oneshot::channel::<()>();
    std::thread::spawn(move || {
        std::thread::sleep(timeout);
        let _ = tx.send(());
    });
    futures::executor::block_on(async {
        let wait = std::pin::pin!(signal.wait());
        match futures::future::select(wait, rx).await {
            futures::future::Either::Left((woke, _)) => woke,
            futures::future::Either::Right(_) => false,
        }
    })
}

#[test]
fn software_renderer_produces_bgra_for_odd_and_aligned_widths() {
    if !common::ffmpeg_available() {
        eprintln!("skipping: ffmpeg not available");
        return;
    }
    let dir = TempDir::new().unwrap();
    let video = common::generate_video(dir.path(), "sizes.mp4", "mp4", 2.0, None);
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

    // 320 (64-byte aligned rows → direct BGRA path when allocator aligns) and
    // 318 (odd-aligned rows → bgr0 scratch + pack path).
    for (width, height) in [(320u32, 180u32), (318, 180)] {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut rendered = None;
        while Instant::now() < deadline {
            mpv.poll_events();
            if let Some(frame) = surface.render(width, height).unwrap()
                && let chunks = frame.bgra.as_chunks::<4>().0
            {
                let first = [chunks[0][0], chunks[0][1], chunks[0][2]];
                if chunks.iter().any(|px| [px[0], px[1], px[2]] != first) {
                    rendered = Some(frame);
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let frame = rendered.expect("no frame with picture content rendered");
        assert_eq!((frame.width, frame.height), (width, height));
        assert_eq!(frame.bgra.len(), width as usize * height as usize * 4);
        assert!(
            frame.bgra.as_chunks::<4>().0.iter().all(|px| px[3] == 255),
            "alpha must be opaque for {width}x{height}"
        );
        let _image = frame.into_render_image().unwrap();
    }
}
