//! Per-screen frame budget probe. Ignored by default; run in release with
//! `cargo test --release --test frame_budget -- --ignored --nocapture`.
//! It times `Window::draw` (layout, shaping and paint) on a synthetic large
//! dataset and seeds realistic worst cases (500 library rows, 300 results).
mod common;

use gpui::{Entity, TestAppContext, VisualTestContext};
use std::time::{Duration, Instant};
use torrent_video_player::app::{AppView, register_keybindings};
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::state::{
    DownloadStats, PlaybackStatus, Screen, TorrentFileEntry, TorrentStatus, TorrentView,
};

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx]
}

fn report(label: &str, samples: &mut [f64]) {
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    // `min` is the least-disturbed draw: unlike p50/p95 it survives a busy
    // machine (a co-tenant VM or compiler stealing cores only adds time), so it
    // is the number to compare across runs when the box is not quiet.
    println!(
        "[probe] {label:38} n={:3} min={:6.2}ms p50={:6.2}ms p95={:6.2}ms max={:6.2}ms",
        samples.len(),
        samples.first().copied().unwrap_or(0.0),
        percentile(samples, 0.50),
        percentile(samples, 0.95),
        samples.last().copied().unwrap_or(0.0)
    );
}

fn timed_draw(vcx: &mut VisualTestContext) -> f64 {
    let started = Instant::now();
    vcx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    started.elapsed().as_secs_f64() * 1000.0
}

fn open_app(tmp: &tempfile::TempDir, a11y: bool) -> (Entity<AppView>, VisualTestContext) {
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    let coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
    let mut cx = TestAppContext::single();
    cx.update(register_keybindings);
    cx.update(|cx| torrent_video_player::ui::theme::load_fonts(cx));
    let (root, vcx) =
        cx.add_window_view(move |window, cx| AppView::new(window, cx, coordinator, None, false));
    let mut vcx = vcx.clone();
    if a11y {
        vcx.update(|window, _| window.set_a11y_forced(true));
    }
    timed_draw(&mut vcx);
    (root, vcx)
}

fn seed_library(root: &Entity<AppView>, vcx: &mut VisualTestContext, total: usize) {
    root.update(vcx, |view, cx| {
        let torrents = &mut view.coordinator_mut().state_mut().torrents;
        for index in 0..total {
            torrents.push(TorrentView {
                id: format!("big-{index}"),
                info_hash: format!("{:040x}", index + 1),
                name: format!("Big Library Entry {index}"),
                source_reference: format!("magnet:?xt=urn:btih:{:040x}", index + 1),
                source_engine: None,
                download_dir: std::path::PathBuf::from("/tmp"),
                status: TorrentStatus::Completed,
                priority: 0,
                files: vec![TorrentFileEntry {
                    file_index: 0,
                    relative_path: format!("Big Library Entry {index}.mkv"),
                    size: 1024 * 1024,
                    selected: true,
                    is_video: true,
                }],
                selected_file: Some(0),
                stats: DownloadStats {
                    progress_bytes: 1024 * 1024,
                    total_bytes: 1024 * 1024,
                    ..Default::default()
                },
                error: None,
                added_at: 0,
                updated_at: 0,
            });
        }
        cx.notify();
    });
    timed_draw(vcx);
}

fn seed_results(root: &Entity<AppView>, vcx: &mut VisualTestContext, total: usize) {
    root.update(vcx, |view, cx| {
        let search = &mut view.coordinator_mut().state_mut().search;
        search.running = false;
        search.cancelled = false;
        search.last_query = Some("perf probe".to_string());
        search.show_all = true;
        search.results = (0..total)
            .map(|index| torrent_video_player::search::SearchResult {
                link: format!("magnet:?xt=urn:btih:{:040x}", index + 1),
                name: format!("Perf Probe Result {index} 1080p BluRay x265"),
                size_bytes: 1024 * (index as i64 + 1),
                seeds: 100 - index as i64,
                leech: 1,
                engine_url: "https://perf.example/".to_string(),
                desc_link: None,
                pub_date: None,
                engine: "perf".to_string(),
                engine_name: "Perf Engine".to_string(),
                extra_sources: Vec::new(),
            })
            .collect();
        search.results_visible = total.min(torrent_video_player::core::state::RESULT_PAGE_SIZE);
        cx.notify();
    });
    timed_draw(vcx);
}

fn scroll_to(vcx: &mut VisualTestContext, x: f32, y: f32, dy: f32) {
    vcx.update(|window, cx| {
        window.dispatch_event(
            gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent {
                position: gpui::point(gpui::px(x), gpui::px(y)),
                delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.0), gpui::px(dy))),
                modifiers: gpui::Modifiers::default(),
                touch_phase: gpui::TouchPhase::Moved,
            }),
            cx,
        );
    });
}

fn measure(vcx: &mut VisualTestContext, draws: usize) -> Vec<f64> {
    let mut samples = Vec::with_capacity(draws);
    for _ in 0..draws {
        samples.push(timed_draw(vcx));
    }
    samples
}

#[test]
#[ignore]
fn frame_budget_screens() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp, false);
    seed_library(&root, &mut vcx, 500);
    seed_results(&root, &mut vcx, 300);

    // Warm the font/shaping caches on every screen before timing.
    for screen in [
        Screen::Home,
        Screen::Search,
        Screen::Library,
        Screen::Downloads,
        Screen::History,
        Screen::Settings,
        Screen::TorrentDetails,
    ] {
        root.update(&mut vcx, |view, cx| {
            view.coordinator_mut().navigate(screen);
            cx.notify();
        });
        timed_draw(&mut vcx);
    }

    for screen in [
        Screen::Home,
        Screen::Search,
        Screen::Library,
        Screen::Downloads,
        Screen::History,
        Screen::Settings,
    ] {
        root.update(&mut vcx, |view, cx| {
            view.coordinator_mut().navigate(screen);
            cx.notify();
        });
        timed_draw(&mut vcx);
        let mut samples = measure(&mut vcx, 20);
        report(&format!("static {}", screen.as_str()), &mut samples);
    }

    // Scrolling the library: 20 wheel steps of 300 px, timing each frame.
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().navigate(Screen::Library);
        cx.notify();
    });
    timed_draw(&mut vcx);
    let mut samples = Vec::new();
    for _ in 0..20 {
        scroll_to(&mut vcx, 700.0, 700.0, -300.0);
        samples.push(timed_draw(&mut vcx));
    }
    report("scroll library (500 rows)", &mut samples);

    // Scrolling Discover: 20 wheel steps.
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().navigate(Screen::Search);
        cx.notify();
    });
    timed_draw(&mut vcx);
    let mut samples = Vec::new();
    for _ in 0..20 {
        scroll_to(&mut vcx, 900.0, 900.0, -400.0);
        samples.push(timed_draw(&mut vcx));
    }
    report("scroll discover (300 results)", &mut samples);

    // Hovering: pointer moves over the library rows.
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().navigate(Screen::Library);
        cx.notify();
    });
    timed_draw(&mut vcx);
    let mut samples = Vec::new();
    for step in 0..20 {
        let y = 200.0 + (step % 10) as f32 * 30.0;
        vcx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                    position: gpui::point(gpui::px(500.0), gpui::px(y)),
                    modifiers: gpui::Modifiers::default(),
                    pressed_button: None,
                }),
                cx,
            );
            window.refresh();
            window.draw(cx).clear(cx);
        });
        samples.push(timed_draw(&mut vcx));
    }
    report("hover moves library", &mut samples);

    // Hovering the settings rows.
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().navigate(Screen::Settings);
        cx.notify();
    });
    timed_draw(&mut vcx);
    let mut samples = Vec::new();
    for step in 0..20 {
        let y = 220.0 + (step % 12) as f32 * 36.0;
        vcx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                    position: gpui::point(gpui::px(500.0), gpui::px(y)),
                    modifiers: gpui::Modifiers::default(),
                    pressed_button: None,
                }),
                cx,
            );
        });
        samples.push(timed_draw(&mut vcx));
    }
    report("hover moves settings", &mut samples);

    // Hovering the home cards.
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().navigate(Screen::Home);
        cx.notify();
    });
    timed_draw(&mut vcx);
    let mut samples = Vec::new();
    for step in 0..20 {
        let (x, y) = (
            150.0 + (step % 5) as f32 * 180.0,
            300.0 + (step % 4) as f32 * 70.0,
        );
        vcx.update(|window, cx| {
            window.dispatch_event(
                gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                    position: gpui::point(gpui::px(x), gpui::px(y)),
                    modifiers: gpui::Modifiers::default(),
                    pressed_button: None,
                }),
                cx,
            );
        });
        samples.push(timed_draw(&mut vcx));
    }
    report("hover moves home", &mut samples);

    // Player chrome without video: fake a Playing state.
    root.update(&mut vcx, |view, cx| {
        view.coordinator_mut().navigate(Screen::Player);
        let player = view.coordinator_mut().state_mut();
        player.player.status = PlaybackStatus::Playing;
        player.player.position = 123.4;
        player.player.duration = 3600.0;
        player.player.source_label = Some("Perf Probe.mkv".to_string());
        cx.notify();
    });
    timed_draw(&mut vcx);
    let mut samples = measure(&mut vcx, 20);
    report("static player (no video)", &mut samples);
}

#[test]
#[ignore]
fn frame_budget_a11y() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp, true);
    seed_library(&root, &mut vcx, 500);
    seed_results(&root, &mut vcx, 300);
    for screen in [
        Screen::Home,
        Screen::Search,
        Screen::Library,
        Screen::Settings,
    ] {
        root.update(&mut vcx, |view, cx| {
            view.coordinator_mut().navigate(screen);
            cx.notify();
        });
        timed_draw(&mut vcx);
        let mut samples = measure(&mut vcx, 20);
        report(&format!("a11y-forced {}", screen.as_str()), &mut samples);
    }
    let _ = Duration::from_secs(0);
}

fn mouse_move(vcx: &mut VisualTestContext, x: f32, y: f32) {
    vcx.update(|window, cx| {
        window.dispatch_event(
            gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                position: gpui::point(gpui::px(x), gpui::px(y)),
                modifiers: gpui::Modifiers::default(),
                pressed_button: None,
            }),
            cx,
        );
    });
}

/// The interactive path a live session takes: alternates a pointer move with a
/// navigation or a click-driven state change, then draws once. The ticket-04
/// symptom (draw p50 9.5 ms in a live session) is not reproduced by drawing an
/// unchanged scene, so this probe reproduces the invalidation pattern instead.
#[test]
#[ignore]
fn frame_budget_interactive() {
    let tmp = tempfile::tempdir().unwrap();
    let (root, mut vcx) = open_app(&tmp, false);
    // A real library is small; the live session that dropped frames had 3
    // torrents and 30 media items.
    seed_library(&root, &mut vcx, 30);
    seed_results(&root, &mut vcx, 300);

    let screens = [
        Screen::Home,
        Screen::Library,
        Screen::Settings,
        Screen::Downloads,
        Screen::Search,
        Screen::History,
        Screen::SearchPlugins,
    ];
    let mut per_screen: Vec<(Screen, Vec<f64>)> =
        screens.iter().map(|screen| (*screen, Vec::new())).collect();
    let mut mixed = Vec::new();
    for round in 0..9 {
        for (slot, screen) in screens.iter().enumerate() {
            mouse_move(
                &mut vcx,
                120.0 + (round as f32) * 37.0,
                140.0 + (slot as f32) * 23.0,
            );
            root.update(&mut vcx, |view, cx| {
                view.coordinator_mut().navigate(*screen);
                cx.notify();
            });
            let elapsed = timed_draw(&mut vcx);
            per_screen[slot].1.push(elapsed);
            mixed.push(elapsed);
            // A hover frame straight after the navigation frame, the way a
            // moving pointer produces it.
            mouse_move(
                &mut vcx,
                220.0 + (slot as f32) * 41.0,
                180.0 + (round as f32) * 29.0,
            );
            let hover = timed_draw(&mut vcx);
            per_screen[slot].1.push(hover);
            mixed.push(hover);
        }
    }
    for (screen, samples) in &mut per_screen {
        report(&format!("interactive {}", screen.as_str()), samples);
    }
    report("interactive nav+hover mix", &mut mixed);
}
