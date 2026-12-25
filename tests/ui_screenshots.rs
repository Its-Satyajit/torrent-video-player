//! Renders the real UI offscreen into PNG files so the pixels can be reviewed,
//! and diffs them against a stored baseline so a regression fails the run.
//!
//! Ignored by default because it writes screenshots under `target/ui-screens/`
//! and the player screens need ffmpeg:
//!
//! ```text
//! cargo test --test ui_screenshots -- --ignored --nocapture
//! ```
//!
//! The first run seeds the baseline; later runs compare against it and fail with
//! the changed-pixel share and the area that moved. `TVP_UPDATE_SCREENSHOTS=1`
//! accepts the current pixels as the new baseline. Baselines live in
//! `target/ui-screens/baseline/` because anti-aliasing differs between drivers;
//! point `TVP_UI_BASELINE_DIR` elsewhere to keep them in version control.
//!
//! The comparison itself is covered by `pixel_diff_detects_changes_and_ignores_noise`,
//! which runs in the normal (non-ignored) suite.

mod common;

use gpui::{AnyWindowHandle, AppContext, Entity, HeadlessAppContext};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use torrent_video_player::app::{AppView, register_keybindings};
use torrent_video_player::assets::Assets;
use torrent_video_player::coordinator::AppCoordinator;
use torrent_video_player::core::commands::Command;
use torrent_video_player::core::state::{PlaybackStatus, ResultInspection, Screen};
use torrent_video_player::debug::actions;
use torrent_video_player::media::MediaFile;
use torrent_video_player::media::inspect::Inspection;
use torrent_video_player::media::kinds::MediaRules;
use torrent_video_player::persistence::Database;
use torrent_video_player::search::SearchResult;

const SHOW_HASH: &str = "1111111111111111111111111111111111111111";

struct Harness {
    // Declared first so the entity is dropped before the context that owns it,
    // otherwise gpui reports a leaked handle at shutdown.
    root: Entity<AppView>,
    window: AnyWindowHandle,
    cx: HeadlessAppContext,
}

impl Harness {
    fn new(data_dir: PathBuf, download_dir: PathBuf) -> Self {
        let coordinator = AppCoordinator::new_local_test(data_dir, download_dir).unwrap();
        let platform = gpui_ce_platform::current_platform(true);
        let mut cx =
            HeadlessAppContext::with_platform(platform.text_system(), Arc::new(Assets), || {
                gpui_ce_platform::current_headless_renderer()
            });
        cx.update(register_keybindings);
        let built: Rc<RefCell<Option<Entity<AppView>>>> = Rc::new(RefCell::new(None));
        let slot = built.clone();
        let window = cx
            .open_window(
                gpui::size(gpui::px(1280.0), gpui::px(800.0)),
                |window, cx| {
                    let entity = cx.new(|cx| AppView::new(window, cx, coordinator, None, false));
                    *slot.borrow_mut() = Some(entity.clone());
                    entity
                },
            )
            .expect("open app window");
        let root = built.borrow().clone().expect("app entity");
        let window: AnyWindowHandle = window.into();
        Self { root, window, cx }
    }

    fn update(&mut self, f: impl FnOnce(&mut AppView, &mut gpui::Context<AppView>)) {
        let root = self.root.clone();
        self.cx.update(|cx| {
            root.update(cx, |view, cx| {
                f(view, cx);
                cx.notify();
            })
        });
    }

    fn read<R>(&mut self, f: impl FnOnce(&AppView) -> R) -> R {
        let root = self.root.clone();
        self.cx.update(|cx| root.read_with(cx, |view, _| f(view)))
    }

    /// Process coordinator events and render one frame.
    fn pump(&mut self) {
        let root = self.root.clone();
        self.cx.update(|cx| {
            root.update(cx, |view, cx| {
                view.coordinator_mut().process_events();
                view.tick_player_ui_for_test(cx);
                cx.notify();
            })
        });
        self.frame();
    }

    fn frame(&mut self) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                actions::ensure_frame(window, cx)
            })
            .expect("draw frame");
    }

    /// Shrinks the window to a narrow, tall viewport so the compact layouts
    /// (stacked browser chrome, single-column grids) get the same pixel gate.
    fn resize(&mut self, width: f32, height: f32) {
        let window = self.window;
        self.cx
            .update_window(window, |_, window, cx| {
                window.resize(gpui::size(gpui::px(width), gpui::px(height)));
                window.bounds_changed(cx);
            })
            .expect("resize window");
        self.frame();
    }

    /// Writes a PNG into `dir` without comparing it to the shared baseline.
    fn shot_to(&mut self, dir: &Path, name: &str) {
        self.frame();
        let image = self
            .cx
            .capture_screenshot(self.window)
            .unwrap_or_else(|error| panic!("capture {name}: {error}"));
        let path = dir.join(format!("{name}.png"));
        image.save(&path).expect("save screenshot");
        println!(
            "screenshot {} ({}x{})",
            path.display(),
            image.width(),
            image.height()
        );
    }

    fn shot(&mut self, name: &str) {
        self.frame();
        let image = self
            .cx
            .capture_screenshot(self.window)
            .unwrap_or_else(|error| panic!("capture {name}: {error}"));
        let path = out_dir().join(format!("{name}.png"));
        image.save(&path).expect("save screenshot");
        println!(
            "screenshot {} ({}x{})",
            path.display(),
            image.width(),
            image.height()
        );
        check_against_baseline(name, &image);
    }
}

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ui-screens");
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn baseline_dir() -> PathBuf {
    let dir = std::env::var_os("TVP_UI_BASELINE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| out_dir().join("baseline"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The palette is one process-wide value, so two scenes rendering at the same
/// time would flip each other's colours mid-frame (a "dark" baseline could
/// capture light pixels). Every screenshot test holds this for its whole run.
fn screenshot_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A per-channel difference at or below this is anti-aliasing or dithering
/// noise, not a layout or colour change.
const CHANNEL_TOLERANCE: u8 = 8;
/// Share of pixels allowed to differ before the run fails.
const MAX_DIFF_RATIO: f64 = 0.002;

struct PixelDiff {
    changed: usize,
    total: usize,
    /// Inclusive-exclusive bounds `(x0, y0, x1, y1)` of the changed area.
    bounds: Option<(u32, u32, u32, u32)>,
}

impl PixelDiff {
    fn ratio(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.changed as f64 / self.total as f64
        }
    }
}

/// Counts differing pixels and returns the box that contains them all.
fn diff_images(expected: &image::RgbaImage, actual: &image::RgbaImage) -> PixelDiff {
    let total = expected.pixels().len();
    let mut changed = 0;
    let mut x0 = u32::MAX;
    let mut y0 = u32::MAX;
    let mut x1 = 0;
    let mut y1 = 0;
    for y in 0..expected.height() {
        for x in 0..expected.width() {
            let left = expected.get_pixel(x, y).0;
            let right = actual.get_pixel(x, y).0;
            let differs = left
                .iter()
                .zip(right.iter())
                .any(|(a, b)| a.abs_diff(*b) > CHANNEL_TOLERANCE);
            if differs {
                changed += 1;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    PixelDiff {
        changed,
        total,
        bounds: (changed > 0).then_some((x0, y0, x1, y1)),
    }
}

/// Paints every differing pixel magenta so the moved area is obvious by eye.
fn diff_image(expected: &image::RgbaImage, actual: &image::RgbaImage) -> image::RgbaImage {
    let mut out = image::RgbaImage::from_pixel(
        expected.width(),
        expected.height(),
        image::Rgba([0, 0, 0, 255]),
    );
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        let left = expected.get_pixel(x, y).0;
        let right = actual.get_pixel(x, y).0;
        let differs = left
            .iter()
            .zip(right.iter())
            .any(|(a, b)| a.abs_diff(*b) > CHANNEL_TOLERANCE);
        *pixel = if differs {
            image::Rgba([255, 0, 255, 255])
        } else {
            image::Rgba([0, 0, 0, 255])
        };
    }
    out
}

fn check_against_baseline(name: &str, image: &image::RgbaImage) {
    let baseline_path = baseline_dir().join(format!("{name}.png"));
    let update = std::env::var_os("TVP_UPDATE_SCREENSHOTS").is_some_and(|v| v != "0");
    if update || !baseline_path.exists() {
        image.save(&baseline_path).expect("save baseline");
        let verb = if update { "updated" } else { "seeded" };
        println!("{verb} baseline {}", baseline_path.display());
        return;
    }
    let expected = image::open(&baseline_path)
        .unwrap_or_else(|error| panic!("open baseline {}: {error}", baseline_path.display()))
        .to_rgba8();
    assert_eq!(
        (expected.width(), expected.height()),
        (image.width(), image.height()),
        "{name}: window size changed, re-seed with TVP_UPDATE_SCREENSHOTS=1"
    );
    let diff = diff_images(&expected, image);
    if diff.ratio() <= MAX_DIFF_RATIO {
        println!(
            "{name}: matches baseline ({:.3}% of pixels differ)",
            diff.ratio() * 100.0
        );
        return;
    }
    let diff_path = out_dir().join("diff").join(format!("{name}.png"));
    std::fs::create_dir_all(diff_path.parent().unwrap()).unwrap();
    diff_image(&expected, image)
        .save(&diff_path)
        .expect("save diff image");
    let (x0, y0, x1, y1) = diff.bounds.expect("changed pixels have bounds");
    panic!(
        "{name}: {:.2}% of pixels changed (limit {:.2}%), area x {x0}..{x1} y {y0}..{y1}; \
         see {} against {} (accept with TVP_UPDATE_SCREENSHOTS=1)",
        diff.ratio() * 100.0,
        MAX_DIFF_RATIO * 100.0,
        diff_path.display(),
        baseline_path.display()
    );
}

#[test]
fn pixel_diff_detects_changes_and_ignores_noise() {
    let solid =
        |value: u8| image::RgbaImage::from_pixel(20, 10, image::Rgba([value, value, value, 255]));
    let baseline = solid(16);

    let noise = image::RgbaImage::from_fn(20, 10, |x, _| {
        let base = 16u8;
        image::Rgba([base.wrapping_add((x % 3) as u8), base, base, 255])
    });
    let quiet = diff_images(&baseline, &noise);
    assert_eq!(quiet.changed, 0, "8/255 steps are noise, not a change");
    assert_eq!(quiet.bounds, None);

    let mut moved = baseline.clone();
    moved.put_pixel(4, 2, image::Rgba([200, 40, 40, 255]));
    moved.put_pixel(6, 5, image::Rgba([200, 40, 40, 255]));
    let loud = diff_images(&baseline, &moved);
    assert_eq!(loud.changed, 2);
    assert_eq!(loud.bounds, Some((4, 2, 7, 6)));
    assert!(loud.ratio() > MAX_DIFF_RATIO);

    let painted = diff_image(&baseline, &moved).to_vec();
    assert_eq!(painted.len(), 20 * 10 * 4);
    assert_eq!(&painted[0..4], &[0, 0, 0, 255]);
}

fn seeded_library(data_dir: &Path, download_dir: &Path) {
    let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
    // The first torrent is laid out in folders so the details screen has a real
    // tree to render in `04-torrent-details`.
    let show_files: Vec<(usize, String, u64, bool, bool)> = [
        (0, "My.Show.S01/Season 1/My.Show.S01E01.1080p.mkv"),
        (1, "My.Show.S01/Season 1/My.Show.S01E02.1080p.mkv"),
        (2, "My.Show.S01/Season 2/My.Show.S01E03.1080p.mkv"),
        (3, "My.Show.S01/Notes.txt"),
    ]
    .into_iter()
    .map(|(index, path)| (index, path.to_string(), 1_048_576, index < 3, index < 3))
    .collect();
    db.save_torrent(
        SHOW_HASH,
        &format!("magnet:?xt=urn:btih:{SHOW_HASH}"),
        Some("Demo Engine"),
        "My.Show.S01E01.1080p.mkv",
        download_dir.to_str().unwrap(),
        "completed",
        Some(0),
        0,
        &show_files,
        1_700_000_000,
        1_700_000_000,
    )
    .unwrap();
    db.record_playback(
        Some(SHOW_HASH),
        Some(0),
        "My.Show.S01E01.1080p.mkv",
        None,
        30.0,
        1400.0,
    )
    .unwrap();
    let others = [
        (
            "2222222222222222222222222222222222222222",
            "My.Show.S01E02.1080p.mkv",
        ),
        (
            "3333333333333333333333333333333333333333",
            "Another.Movie.2021.1080p.mkv",
        ),
    ];
    for (hash, file) in others {
        db.save_torrent(
            hash,
            &format!("magnet:?xt=urn:btih:{hash}"),
            None,
            file,
            download_dir.to_str().unwrap(),
            "completed",
            Some(0),
            0,
            &[(0, file.to_string(), 1_048_576, true, true)],
            1_700_000_000,
            1_700_000_000,
        )
        .unwrap();
        db.record_playback(Some(hash), Some(0), file, None, 30.0, 1400.0)
            .unwrap();
    }
}

#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_library_downloads_details_and_discover() {
    let _serial = screenshot_lock();
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let mut harness = Harness::new(data_dir, download_dir);

    harness.shot("01-home");
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::Library));
    harness.shot("02-library");
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::Downloads));
    harness.shot("03-downloads");
    harness.update(|view, _| view.coordinator_mut().select_torrent(SHOW_HASH.to_string()));
    // The details fixture must really carry the folder tree, otherwise the shot
    // would silently go back to a flat list.
    assert_eq!(
        harness.read(|view| view
            .coordinator()
            .state()
            .torrent(SHOW_HASH)
            .unwrap()
            .files
            .len()),
        4
    );
    harness.shot("04-torrent-details");

    // The Discover screen only renders results once a source exists.
    let plugin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plugins/discover.py");
    harness.update(|view, _| {
        view.coordinator_mut()
            .execute(Command::SearchInstallPluginFromFile { path: plugin })
    });
    wait_for(&mut harness, "test plugin installed", |harness| {
        harness.read(|view| {
            view.coordinator()
                .search_plugins()
                .iter()
                .any(|plugin| plugin.last_error.is_none() && plugin.name == "Discover Test Engine")
        })
    });

    // Discover with two infohashes for the same release (duplicate warning).
    let hash_a = "a".repeat(40);
    let hash_b = "b".repeat(40);
    let make_result = |hash: &str, engine: &str, seeds: i64| SearchResult {
        link: format!("magnet:?xt=urn:btih:{hash}&dn=Demo.Movie.2020.1080p"),
        name: "Demo.Movie.2020.1080p".into(),
        size_bytes: 2_147_483_648,
        seeds,
        leech: 4,
        engine_url: "https://example.org/".into(),
        desc_link: None,
        pub_date: None,
        engine: engine.into(),
        engine_name: engine.into(),
        extra_sources: Vec::new(),
    };
    let confirmed = |hash: &str| {
        let files = vec![MediaFile::new(
            0,
            "Demo.Movie.2020.1080p.mkv",
            2_147_483_648,
        )];
        ResultInspection::Confirmed(std::sync::Arc::new(Inspection::from_files(
            hash,
            "Demo.Movie.2020.1080p",
            &files,
            &MediaRules::default(),
        )))
    };
    harness.update(|view, _| {
        let state = view.coordinator_mut().state_mut();
        state.search.results = vec![
            make_result(&hash_a, "Demo Engine", 42),
            make_result(&hash_b, "Other Engine", 17),
        ];
        state.search.inspections = HashMap::from([
            (format!("btih:{hash_a}"), confirmed(&hash_a)),
            (format!("btih:{hash_b}"), confirmed(&hash_b)),
        ]);
        state.search.results_visible = 10;
        view.coordinator_mut().navigate(Screen::Search);
    });
    harness.shot("05-discover-duplicates");

    harness.update(|view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown)
    });
}

#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_compact_layouts() {
    let _serial = screenshot_lock();
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let mut harness = Harness::new(data_dir, download_dir);
    harness.resize(600.0, 900.0);

    harness.update(|view, _| view.coordinator_mut().navigate(Screen::Library));
    harness.shot("09-library-compact");

    // Discover needs a source and results before it renders the compact
    // toolbar with cards under it.
    let plugin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plugins/discover.py");
    harness.update(|view, _| {
        view.coordinator_mut()
            .execute(Command::SearchInstallPluginFromFile { path: plugin })
    });
    wait_for(&mut harness, "test plugin installed", |harness| {
        harness.read(|view| {
            view.coordinator()
                .search_plugins()
                .iter()
                .any(|plugin| plugin.last_error.is_none() && plugin.name == "Discover Test Engine")
        })
    });
    let hash = "c".repeat(40);
    harness.update(|view, _| {
        let state = view.coordinator_mut().state_mut();
        state.search.results = vec![SearchResult {
            link: format!("magnet:?xt=urn:btih:{hash}&dn=Compact.Movie.2021.1080p"),
            name: "Compact.Movie.2021.1080p".into(),
            size_bytes: 1_073_741_824,
            seeds: 31,
            leech: 2,
            engine_url: "https://example.org/".into(),
            desc_link: None,
            pub_date: None,
            engine: "Demo Engine".into(),
            engine_name: "Demo Engine".into(),
            extra_sources: Vec::new(),
        }];
        state.search.inspections = HashMap::from([(
            format!("btih:{hash}"),
            ResultInspection::Confirmed(std::sync::Arc::new(Inspection::from_files(
                &hash,
                "Compact.Movie.2021.1080p",
                &[MediaFile::new(
                    0,
                    "Compact.Movie.2021.1080p.mkv",
                    1_073_741_824,
                )],
                &MediaRules::default(),
            ))),
        )]);
        state.search.results_visible = 10;
        view.coordinator_mut().navigate(Screen::Search);
    });
    harness.shot("10-discover-compact");

    // The smallest window verified: the app declares no minimum size, so this
    // is the floor the redesign is checked at (spec §16.2).
    harness.resize(520.0, 700.0);
    harness.shot("28-discover-smallest");

    harness.update(|view, _| {
        view.coordinator_mut()
            .execute(torrent_video_player::core::commands::Command::Shutdown)
    });
}

#[test]
#[ignore = "writes screenshots and needs ffmpeg; run explicitly"]
fn render_player_with_episode_controls_and_end_card() {
    let _serial = screenshot_lock();
    use common::{Seeder, create_torrent_fixture, generate_video};

    if !common::ffmpeg_available() {
        eprintln!("skipping: ffmpeg unavailable");
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let source_dir = tmp.path().join("source");
    let season = source_dir.join("Season 1");
    generate_video(&season, "Show.S01E01.mp4", "mp4", 30.0, Some(400));
    generate_video(&season, "Show.S01E02.mp4", "mp4", 30.0, Some(400));
    let fixture = create_torrent_fixture(
        &source_dir,
        &tmp.path().join("show.torrent"),
        Some(32 * 1024),
    );
    let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
    let download_dir = tmp.path().join("downloads");
    let mut harness = Harness::new(tmp.path().join("data"), download_dir.clone());

    let torrent_path = fixture.torrent_path.to_string_lossy().to_string();
    harness.update(|view, _| {
        view.coordinator_mut()
            .ensure_headless_player_for_test()
            .unwrap();
        view.coordinator_mut()
            .set_initial_peers_for_test(vec![seeder.addr]);
        view.coordinator_mut().execute(Command::AddTorrent {
            reference: torrent_path,
            download_dir: Some(download_dir),
        });
    });
    wait_for(&mut harness, "metadata", |harness| {
        harness.read(|view| {
            view.coordinator()
                .state()
                .torrents
                .iter()
                .any(|torrent| torrent.files.len() == 2)
        })
    });
    let (torrent_id, first) = harness.read(|view| {
        let state = view.coordinator().state();
        let torrent = state
            .torrents
            .iter()
            .find(|torrent| torrent.files.len() == 2)
            .unwrap();
        let index = torrent
            .files
            .iter()
            .find(|file| file.relative_path.ends_with("S01E01.mp4"))
            .unwrap()
            .file_index;
        (torrent.info_hash.clone(), index)
    });
    harness.update(|view, _| {
        view.coordinator_mut().execute(Command::PlayTorrent {
            torrent_id,
            file_index: first,
        });
    });
    wait_for(&mut harness, "playback", |harness| {
        harness.read(|view| {
            let player = &view.coordinator().state().player;
            player.status == PlaybackStatus::Playing && player.position > 1.0
        })
    });
    harness.shot("06-player-episodes");

    let handle = harness.window;
    harness
        .cx
        .update_window(handle, |_, window, cx| {
            actions::click_element(window, cx, "player.episodes").expect("episodes click");
        })
        .unwrap();
    harness.shot("07-player-episodes-menu");
    harness
        .cx
        .update_window(handle, |_, window, cx| {
            actions::press_key(window, cx, "escape").ok();
        })
        .unwrap();

    // Run to the end so the end card shows.
    let duration = harness.read(|view| view.coordinator().state().player.duration);
    harness.update(|view, _| {
        view.coordinator_mut().execute(Command::PlaybackSeek {
            position: (duration - 0.3).max(0.0),
        })
    });
    wait_for(&mut harness, "end of episode", |harness| {
        harness.read(|view| view.coordinator().state().player.status == PlaybackStatus::Ended)
    });
    for _ in 0..20 {
        harness.pump();
        std::thread::sleep(Duration::from_millis(15));
    }
    harness.shot("08-player-end-card");

    harness.update(|view, _| view.coordinator_mut().execute(Command::Shutdown));
    seeder.stop();
}

fn wait_for(harness: &mut Harness, what: &str, mut done: impl FnMut(&mut Harness) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        harness.pump();
        if done(harness) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Settings has no other baseline scene, and its page is the heaviest one to
/// lay out (ticket 06), so a layout change there would otherwise go unseen.
#[test]
#[ignore]
fn render_settings_layout() {
    let _serial = screenshot_lock();
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let mut harness = Harness::new(data_dir, download_dir);
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::Settings));
    harness.shot("11-settings");

    harness.resize(600.0, 900.0);
    harness.shot("12-settings-compact");
}

/// Writes one Discover result row per inspection state into the coordinator so a
/// state-colour change cannot land without a pixel to review.
fn seed_discover_states(harness: &mut Harness) {
    use torrent_video_player::core::state::ResultInspection;

    let plugin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plugins/discover.py");
    harness.update(|view, _| {
        view.coordinator_mut()
            .execute(Command::SearchInstallPluginFromFile { path: plugin })
    });
    wait_for(harness, "test plugin installed", |harness| {
        harness.read(|view| {
            view.coordinator()
                .search_plugins()
                .iter()
                .any(|plugin| plugin.last_error.is_none() && plugin.name == "Discover Test Engine")
        })
    });

    let states: [(&str, &str, i64, i64); 6] = [
        ("a", "Confirmed.Show.2020.1080p", 4_294_967_296, 1_204),
        ("b", "Queued.Show.2019.720p", 1_073_741_824, 87),
        ("c", "Checking.Show.2018.2160p", 8_589_934_592, 12),
        ("d", "Deferred.Show.2017.1080p", 734_003_200, 15),
        ("e", "NoVideo.Show.2016.mkv", 512_000_000, 20),
        ("f", "Unavailable.Show.2015.1080p", 0, 25),
    ];
    harness.update(|view, _| {
        let state = view.coordinator_mut().state_mut();
        state.search.results = states
            .iter()
            .map(|(hash, name, size, seeds)| SearchResult {
                link: format!("magnet:?xt=urn:btih:{}&dn={name}", hash.repeat(40)),
                name: name.to_string(),
                size_bytes: *size,
                seeds: *seeds,
                leech: *seeds / 8,
                engine_url: "https://example.org/".into(),
                desc_link: Some(format!("https://example.org/{hash}")),
                pub_date: None,
                engine: "discover".into(),
                engine_name: "Discover Test Engine".into(),
                extra_sources: Vec::new(),
            })
            .collect();
        let rules = MediaRules::default();
        let inspection = |hash: &str| {
            std::sync::Arc::new(Inspection::from_files(
                &hash.repeat(40),
                "Fixture",
                &[MediaFile::new(0, "Fixture.1080p.mkv", 1_048_576)],
                &rules,
            ))
        };
        state.search.inspections = HashMap::from([
            (
                format!("btih:{}", "a".repeat(40)),
                ResultInspection::Confirmed(inspection("a")),
            ),
            (
                format!("btih:{}", "b".repeat(40)),
                ResultInspection::Pending,
            ),
            (
                format!("btih:{}", "c".repeat(40)),
                ResultInspection::Resolving,
            ),
            (
                format!("btih:{}", "d".repeat(40)),
                ResultInspection::Deferred,
            ),
            (
                format!("btih:{}", "e".repeat(40)),
                ResultInspection::NoVideo(inspection("e")),
            ),
            (
                format!("btih:{}", "f".repeat(40)),
                ResultInspection::Unavailable("metadata timeout".to_string()),
            ),
        ]);
        // Show every state, including the rows the default video-only filter
        // would hide (no video, unavailable, not checked).
        state.search.show_all = true;
        state.search.results_visible = 10;
        state.search.inspect_total = 0;
        state.search.inspect_done = 0;
        view.coordinator_mut().navigate(Screen::Search);
    });
}

/// Every Discover inspection state in both themes: the state chips carry the
/// one-to-one state mapping (spec §7.7/§8.3) and are theme-coloured, so a
/// change there must show up in the pixel gate.
#[test]
#[ignore]
fn render_discover_states_in_both_themes() {
    let _serial = screenshot_lock();
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let mut harness = Harness::new(data_dir, download_dir);
    // Tall enough that every state row is visible in one shot.
    harness.resize(1280.0, 1000.0);
    seed_discover_states(&mut harness);
    harness.shot("16-discover-states");

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
    db.set_setting("theme", "dark").unwrap();
    let mut harness = Harness::new(data_dir, download_dir);
    harness.resize(1280.0, 1000.0);
    seed_discover_states(&mut harness);
    harness.shot("17-discover-states-dark");
}

/// One Downloads row per engine state so the state-to-badge mapping (spec
/// §8.6) is pinned by pixels in both themes.
fn seed_download_states(harness: &mut Harness) {
    use torrent_video_player::core::state::{
        DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView,
    };

    let statuses = [
        (
            TorrentStatus::Downloading,
            "Downloading.Show.2020.1080p.mkv",
            42,
        ),
        (
            TorrentStatus::ResolvingMetadata,
            "Resolving.Show.2019.720p.mkv",
            0,
        ),
        (TorrentStatus::Queued, "Queued.Show.2018.2160p.mkv", 0),
        (
            TorrentStatus::AwaitingSelection,
            "Awaiting.Show.2017.mkv",
            0,
        ),
        (TorrentStatus::Paused, "Paused.Show.2016.1080p.mkv", 63),
        (TorrentStatus::Failed, "Failed.Show.2015.1080p.mkv", 8),
        (
            TorrentStatus::Completed,
            "Completed.Show.2014.1080p.mkv",
            100,
        ),
    ];
    harness.update(|view, _| {
        let state = view.coordinator_mut().state_mut();
        state.torrents = statuses
            .iter()
            .enumerate()
            .map(|(index, (status, name, percent))| TorrentView {
                id: format!("state-{index}"),
                info_hash: format!("{:040x}", index + 1),
                name: name.to_string(),
                source_reference: format!("magnet:?xt=urn:btih:{:040x}", index + 1),
                source_engine: Some("Demo Engine".to_string()),
                download_dir: std::path::PathBuf::from("/tmp/downloads"),
                status: *status,
                priority: 5,
                files: vec![TorrentFileEntry {
                    file_index: 0,
                    relative_path: name.to_string(),
                    size: 2_147_483_648,
                    selected: true,
                    is_video: true,
                }],
                selected_file: Some(0),
                stats: DownloadStats {
                    progress_bytes: 2_147_483_648 / 100 * *percent,
                    total_bytes: 2_147_483_648,
                    download_bps: if *status == TorrentStatus::Downloading {
                        4_718_592
                    } else {
                        0
                    },
                    upload_bps: if *status == TorrentStatus::Downloading {
                        131_072
                    } else {
                        0
                    },
                    peers: 7,
                    peers_known: 12,
                    finished: *status == TorrentStatus::Completed,
                    engine_state: "fixture".to_string(),
                    error: if *status == TorrentStatus::Failed {
                        Some("tracker refused the connection".to_string())
                    } else {
                        None
                    },
                },
                error: if *status == TorrentStatus::Failed {
                    Some("tracker refused the connection".to_string())
                } else {
                    None
                },
                added_at: 1_700_000_000,
                updated_at: 1_700_000_000 + index as i64,
            })
            .collect();
        view.coordinator_mut().navigate(Screen::Downloads);
    });
}

#[test]
#[ignore]
fn render_download_states_in_both_themes() {
    let _serial = screenshot_lock();
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let mut harness = Harness::new(data_dir, download_dir);
    // Tall enough that every state row is in one frame.
    harness.resize(1280.0, 1700.0);
    seed_download_states(&mut harness);
    harness.shot("18-download-states");

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
    db.set_setting("theme", "dark").unwrap();
    let mut harness = Harness::new(data_dir, download_dir);
    harness.resize(1280.0, 1700.0);
    seed_download_states(&mut harness);
    harness.shot("19-download-states-dark");
}

/// Plugins: the three real plugin states (enabled, disabled, load error) must
/// stay visually separate, so each gets a row in this scene.
#[test]
#[ignore]
fn render_plugin_states() {
    use torrent_video_player::persistence::search_plugins::SavedSearchPlugin;

    // The plugin list is the on-disk engine set overlaid with saved metadata, so
    // one plugin file per state plus a saved row is what makes the three states
    // real.
    let write_engines = |data_dir: &Path| {
        let fixture = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plugins/discover.py"),
        )
        .unwrap();
        let engines_dir = data_dir.join("search/nova3/engines");
        std::fs::create_dir_all(&engines_dir).unwrap();
        for engine in ["enabledsrc", "disabledsrc", "brokensrc"] {
            std::fs::write(engines_dir.join(format!("{engine}.py")), &fixture).unwrap();
        }
    };

    let _serial = screenshot_lock();
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    write_engines(&data_dir);
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        for (engine, name, enabled, error) in [
            ("enabledsrc", "Enabled Source", true, None),
            ("disabledsrc", "Disabled Source", false, None),
            (
                "brokensrc",
                "Broken Source",
                true,
                Some("SyntaxError: invalid syntax (line 12)"),
            ),
        ] {
            db.save_search_plugin(&SavedSearchPlugin {
                engine: engine.to_string(),
                name: name.to_string(),
                site_url: "https://example.org".to_string(),
                categories: "movies tv".to_string(),
                version: Some("1.2.0".to_string()),
                author: Some("Example".to_string()),
                source_url: Some(format!("https://example.org/{engine}.py")),
                enabled,
                installed_at: 1_700_000_000,
                updated_at: 1_700_000_000,
                last_error: error.map(str::to_string),
            })
            .unwrap();
        }
    }
    let mut harness = Harness::new(data_dir, download_dir);
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::SearchPlugins));
    // Tall enough that the plugin rows below the install form are in frame.
    harness.resize(1280.0, 1500.0);
    harness.shot("22-plugins");

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    write_engines(&data_dir);
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        db.set_setting("theme", "dark").unwrap();
        for (engine, name, enabled, error) in [
            ("enabledsrc", "Enabled Source", true, None),
            ("disabledsrc", "Disabled Source", false, None),
            (
                "brokensrc",
                "Broken Source",
                true,
                Some("SyntaxError: invalid syntax (line 12)"),
            ),
        ] {
            db.save_search_plugin(&SavedSearchPlugin {
                engine: engine.to_string(),
                name: name.to_string(),
                site_url: "https://example.org".to_string(),
                categories: "movies tv".to_string(),
                version: Some("1.2.0".to_string()),
                author: Some("Example".to_string()),
                source_url: Some(format!("https://example.org/{engine}.py")),
                enabled,
                installed_at: 1_700_000_000,
                updated_at: 1_700_000_000,
                last_error: error.map(str::to_string),
            })
            .unwrap();
        }
    }
    let mut harness = Harness::new(data_dir, download_dir);
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::SearchPlugins));
    harness.resize(1280.0, 1500.0);
    harness.shot("23-plugins-dark");
}

/// History has no other baseline scene; it is the page whose rows carry
/// artwork, a filename, a played-date line and progress together.
#[test]
#[ignore]
fn render_history_screens() {
    let _serial = screenshot_lock();
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let mut harness = Harness::new(data_dir, download_dir);
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::History));
    harness.shot("20-history");

    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
    db.set_setting("theme", "dark").unwrap();
    let mut harness = Harness::new(data_dir, download_dir);
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::History));
    harness.shot("21-history-dark");
}

/// Stage 6 checks the long-title and missing-artwork states, both dialogs that
/// overlay a page, and a wide window, none of which earlier scenes covered.
#[test]
#[ignore]
fn render_long_titles_dialogs_and_wide_window() {
    let _serial = screenshot_lock();
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    {
        let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
        let long_name = "The.Extraordinarily.Long.Release.Name.That.Keeps.Going.And.Going.                         Director's.Cut.Remastered.2024.2160p.HDR.TrueHD.Atmos.7.1.x265-GROUP.mkv";
        for (index, hash) in ["4444444444444444444444444444444444444444".to_string()]
            .into_iter()
            .enumerate()
        {
            db.save_torrent(
                &hash,
                &format!("magnet:?xt=urn:btih:{hash}"),
                Some("A Source With A Very Long Display Name Indeed"),
                long_name,
                download_dir.to_str().unwrap(),
                "downloading",
                Some(0),
                5,
                &[(0, long_name.to_string(), 8_589_934_592, true, true)],
                1_700_000_000,
                1_700_000_000 + index as i64,
            )
            .unwrap();
        }
    }
    let mut harness = Harness::new(data_dir, download_dir);
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::Library));
    harness.shot("24-library-long-titles");

    // A dialog over the page: the Add Video flow in the light theme.
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::Home));
    harness
        .cx
        .update_window(harness.window, |_, window, cx| {
            actions::click_element(window, cx, "shell.add_video").expect("open add video");
        })
        .unwrap();
    harness.shot("25-add-video-dialog");
    harness
        .cx
        .update_window(harness.window, |_, window, cx| {
            actions::press_key(window, cx, "escape").ok();
        })
        .unwrap();

    // The destructive confirmation over History (seeded playback history).
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::History));
    harness
        .cx
        .update_window(harness.window, |_, window, cx| {
            actions::click_element(window, cx, "history.clear").expect("open confirmation");
        })
        .unwrap();
    harness.shot("26-confirm-dialog");

    // A wide window: the media grids must keep their column rhythm.
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let mut harness = Harness::new(data_dir, download_dir);
    harness.resize(1800.0, 1000.0);
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::Library));
    harness.shot("27-library-wide");
}

/// Dark-theme baselines: the palette is independent of the platform appearance,
/// so the redesign needs a scene that forces the dark tokens.
#[test]
#[ignore]
fn render_dark_theme() {
    let _serial = screenshot_lock();
    let tmp = tempfile::tempdir().unwrap();
    let data_dir = tmp.path().join("data");
    let download_dir = tmp.path().join("downloads");
    seeded_library(&data_dir, &download_dir);
    let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
    db.set_setting("theme", "dark").unwrap();
    let mut harness = Harness::new(data_dir, download_dir);
    harness.shot("13-home-dark");
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::Library));
    harness.shot("14-library-dark");
    harness.update(|view, _| view.coordinator_mut().navigate(Screen::Settings));
    harness.shot("15-settings-dark");
}

/// Stage A shell evidence: the same Home screen at the four reference window
/// sizes the shell redesign is reviewed at, in both themes. Written to
/// `target/ui-screens/stage-a/` without a baseline diff.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_shell_stage_a() {
    let _serial = screenshot_lock();
    let dir = out_dir().join("stage-a");
    std::fs::create_dir_all(&dir).unwrap();
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        for (label, width, height) in [
            ("1280x800", 1280.0f32, 800.0f32),
            ("1440x900", 1440.0, 900.0),
            ("1800x1000", 1800.0, 1000.0),
            ("600x700", 600.0, 700.0),
        ] {
            harness.resize(width, height);
            harness.shot_to(&dir, &format!("home-{theme}-{label}"));
        }
        // Collapsed icon rail: all destinations stay reachable at 64 px.
        harness.resize(1440.0, 900.0);
        harness.update(|view, cx| {
            view.toggle_sidebar_collapsed_for_test(cx);
        });
        harness.shot_to(&dir, &format!("home-collapsed-{theme}-1440x900"));
        harness.update(|view, cx| {
            view.toggle_sidebar_collapsed_for_test(cx);
        });
        // Compact drawer: the hamburger opens the rail as an overlay panel.
        harness.resize(600.0, 700.0);
        harness.update(|view, cx| {
            view.toggle_compact_nav_for_test(cx);
        });
        harness.shot_to(&dir, &format!("drawer-{theme}-600x700"));
    }
}

/// Adds two in-progress transfers so the Home screen shows its Active
/// downloads rail alongside the Continue watching hero.
fn seed_active_downloads(harness: &mut Harness) {
    use torrent_video_player::core::state::{
        DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView,
    };

    let rows = [
        (
            "active-0",
            "Downloading.Show.2020.1080p.mkv",
            TorrentStatus::Downloading,
            42,
            4_718_592,
        ),
        (
            "active-1",
            "Paused.Show.2016.1080p.mkv",
            TorrentStatus::Paused,
            63,
            0,
        ),
        (
            "active-2",
            "Queued.Show.2019.1080p.mkv",
            TorrentStatus::Queued,
            0,
            0,
        ),
        (
            "active-3",
            "Failed.Show.2015.1080p.mkv",
            TorrentStatus::Failed,
            8,
            0,
        ),
        (
            "active-4",
            "Resolving.Show.2018.1080p.mkv",
            TorrentStatus::ResolvingMetadata,
            0,
            0,
        ),
    ];
    harness.update(|view, _| {
        let state = view.coordinator_mut().state_mut();
        let existing = state.torrents.clone();
        state.torrents = rows
            .iter()
            .enumerate()
            .map(|(index, (id, name, status, percent, bps))| TorrentView {
                id: id.to_string(),
                info_hash: format!("{:040x}", 90 + index),
                name: name.to_string(),
                source_reference: format!("magnet:?xt=urn:btih:{:040x}", 90 + index),
                source_engine: Some("Demo Engine".to_string()),
                download_dir: std::path::PathBuf::from("/tmp/downloads"),
                status: *status,
                priority: 5,
                files: vec![TorrentFileEntry {
                    file_index: 0,
                    relative_path: name.to_string(),
                    size: 2_147_483_648,
                    selected: true,
                    is_video: true,
                }],
                selected_file: Some(0),
                stats: DownloadStats {
                    progress_bytes: 2_147_483_648 / 100 * *percent,
                    total_bytes: 2_147_483_648,
                    download_bps: *bps,
                    upload_bps: 131_072,
                    peers: 7,
                    peers_known: 12,
                    finished: false,
                    engine_state: "fixture".to_string(),
                    error: None,
                },
                error: None,
                added_at: 1_700_000_000,
                updated_at: 1_700_000_000 + index as i64,
            })
            .collect();
        state.torrents.extend(existing);
    });
}

/// Stage C evidence: the redesigned Home screen at the four reference window
/// sizes in both themes, with a Continue watching entry, two active downloads
/// and a Recently watched shelf.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_home_stage_c() {
    let _serial = screenshot_lock();
    let dir = out_dir().join("stage-c");
    std::fs::create_dir_all(&dir).unwrap();
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        seed_active_downloads(&mut harness);
        for (label, width, height) in [
            ("1280x800", 1280.0f32, 800.0f32),
            ("1440x900", 1440.0, 900.0),
            ("1800x1000", 1800.0, 1000.0),
            ("600x700", 600.0, 700.0),
        ] {
            harness.resize(width, height);
            harness.shot_to(&dir, &format!("home-{theme}-{label}"));
        }
    }
    // Fallback hero: a library with no watch history yet.
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        harness.update(|view, cx| {
            use torrent_video_player::media::MediaFile;
            use torrent_video_player::media::inspect::Inspection;
            use torrent_video_player::media::kinds::MediaRules;
            use torrent_video_player::media::model::MediaItem;
            let hash = "d".repeat(40);
            let inspection = Inspection::from_files(
                &hash,
                "Detached.Movie.2021",
                &[MediaFile::new(0, "Detached.Movie.2021.mkv", 2_000)],
                &MediaRules::default(),
            );
            let mut item = MediaItem::from_inspection(&inspection, &hash).remove(0);
            item.attach_origin(&format!("magnet:?xt=urn:btih:{hash}"), Some("demo"));
            let state = view.coordinator_mut().state_mut();
            state.history.clear();
            state.torrents.clear();
            state.media_items = vec![item];
            cx.notify();
        });
        harness.resize(1440.0, 900.0);
        harness.shot_to(&dir, &format!("home-fallback-{theme}-1440x900"));
    }
}

/// Stage C evidence for Discover: the comparison list at the three reference
/// sizes in both themes, plus the initial and loading states.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_discover_stage_c() {
    let _serial = screenshot_lock();
    let dir = out_dir().join("stage-d");
    std::fs::create_dir_all(&dir).unwrap();
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        seed_discover_states(&mut harness);
        for (label, width, height) in [
            ("1280x800", 1280.0f32, 800.0f32),
            ("1440x900", 1440.0, 900.0),
            ("1800x1000", 1800.0, 1000.0),
            ("600x700", 600.0, 700.0),
        ] {
            harness.resize(width, height);
            harness.shot_to(&dir, &format!("discover-{theme}-{label}"));
        }
        // Advanced filters open as a modal dialog over the results.
        harness.resize(1440.0, 900.0);
        let handle = harness.window;
        harness
            .cx
            .update_window(handle, |_, window, cx| {
                actions::click_element(window, cx, "search.filters_toggle")
                    .expect("filters toggle");
            })
            .unwrap();
        harness.shot_to(&dir, &format!("discover-{theme}-filters-dialog"));
        harness
            .cx
            .update_window(handle, |_, window, cx| {
                actions::click_element(window, cx, "search.filters_close").expect("filters close");
            })
            .unwrap();
        // Loading state: an in-flight search with no results yet.
        harness.resize(1440.0, 900.0);
        harness.update(|view, _| {
            let state = view.coordinator_mut().state_mut();
            state.search.results.clear();
            state.search.inspections.clear();
            state.search.running = true;
            state.search.last_query = Some("fixture".to_string());
        });
        harness.shot_to(&dir, &format!("discover-loading-{theme}-1440x900"));
    }
    // Initial state: no query has been entered yet.
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        let plugin =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plugins/discover.py");
        harness.update(|view, _| {
            view.coordinator_mut()
                .execute(Command::SearchInstallPluginFromFile { path: plugin })
        });
        wait_for(&mut harness, "test plugin installed", |harness| {
            harness.read(|view| {
                view.coordinator().search_plugins().iter().any(|plugin| {
                    plugin.last_error.is_none() && plugin.name == "Discover Test Engine"
                })
            })
        });
        harness.update(|view, _| {
            view.coordinator_mut().navigate(Screen::Search);
        });
        harness.resize(1440.0, 900.0);
        harness.shot_to(&dir, &format!("discover-initial-{theme}-1440x900"));
    }
}

/// Seeds a film, a series (two episodes) and two detached items (one with a
/// saved source, one without) so the Library shows every card state.
fn seed_library_screen(harness: &mut Harness) {
    use torrent_video_player::core::state::{
        DownloadStats, TorrentFileEntry, TorrentStatus, TorrentView,
    };
    use torrent_video_player::media::MediaFile;
    use torrent_video_player::media::inspect::Inspection;
    use torrent_video_player::media::kinds::MediaRules;
    use torrent_video_player::media::model::MediaItem;

    let movie_hash = "a".repeat(40);
    let show_hash = "b".repeat(40);
    let movie_items = MediaItem::from_inspection(
        &Inspection::from_files(
            &movie_hash,
            "Another.Movie.2021.1080p",
            &[MediaFile::new(0, "Another.Movie.2021.1080p.mkv", 2_000)],
            &MediaRules::default(),
        ),
        &movie_hash,
    );
    let show_items = MediaItem::from_inspection(
        &Inspection::from_files(
            &show_hash,
            "My.Show.S01.1080p",
            &[
                MediaFile::new(0, "My.Show.S01E01.1080p.mkv", 1_000),
                MediaFile::new(1, "My.Show.S01E02.1080p.mkv", 1_000),
            ],
            &MediaRules::default(),
        ),
        &show_hash,
    );
    let restorable_hash = "d".repeat(40);
    let orphan_hash = "e".repeat(40);
    let mut restorable = MediaItem::from_inspection(
        &Inspection::from_files(
            &restorable_hash,
            "Restorable.Movie.2021",
            &[MediaFile::new(0, "Restorable.Movie.2021.mkv", 2_000)],
            &MediaRules::default(),
        ),
        &restorable_hash,
    )
    .remove(0);
    restorable.attach_origin(
        &format!("magnet:?xt=urn:btih:{restorable_hash}"),
        Some("demo"),
    );
    let orphan = MediaItem::from_inspection(
        &Inspection::from_files(
            &orphan_hash,
            "Orphan.Movie.2021",
            &[MediaFile::new(0, "Orphan.Movie.2021.mkv", 2_000)],
            &MediaRules::default(),
        ),
        &orphan_hash,
    )
    .remove(0);

    harness.update(|view, _| {
        let state = view.coordinator_mut().state_mut();
        let make_torrent = |id: &str, name: &str, file: &str, added_at: i64| TorrentView {
            id: id.to_string(),
            info_hash: id.to_string(),
            name: name.to_string(),
            source_reference: format!("magnet:?xt=urn:btih:{id}"),
            source_engine: None,
            download_dir: std::path::PathBuf::from("/tmp"),
            status: TorrentStatus::Completed,
            priority: 0,
            files: vec![TorrentFileEntry {
                file_index: 0,
                relative_path: file.to_string(),
                size: 1_000,
                selected: true,
                is_video: true,
            }],
            selected_file: Some(0),
            stats: DownloadStats {
                progress_bytes: 1_000,
                total_bytes: 1_000,
                ..Default::default()
            },
            error: None,
            added_at,
            updated_at: added_at,
        };
        state.torrents = vec![
            make_torrent(
                &movie_hash,
                "Another.Movie.2021.1080p",
                "Another.Movie.2021.1080p.mkv",
                300,
            ),
            make_torrent(
                &show_hash,
                "My.Show.S01.1080p",
                "My.Show.S01E01.1080p.mkv",
                200,
            ),
        ];
        let mut media = movie_items.clone();
        media.extend(show_items.clone());
        media.push(restorable.clone());
        media.push(orphan.clone());
        state.media_items = media;
    });
}

/// Stage C evidence for Library: populated (films + series + detached items),
/// empty library, both themes at the four reference sizes.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_library_stage_c() {
    let _serial = screenshot_lock();
    let dir = out_dir().join("stage-e");
    std::fs::create_dir_all(&dir).unwrap();
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        seed_library_screen(&mut harness);
        harness.update(|view, _| view.coordinator_mut().navigate(Screen::Library));
        for (label, width, height) in [
            ("1280x800", 1280.0f32, 800.0f32),
            ("1440x900", 1440.0, 900.0),
            ("1800x1000", 1800.0, 1000.0),
            ("600x700", 600.0, 700.0),
        ] {
            harness.resize(width, height);
            harness.shot_to(&dir, &format!("library-{theme}-{label}"));
        }
    }
    // Empty library.
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        {
            let db = Database::open(&tmp.path().join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(tmp.path().to_path_buf(), tmp.path().join("downloads"));
        harness.update(|view, _| view.coordinator_mut().navigate(Screen::Library));
        harness.resize(1440.0, 900.0);
        harness.shot_to(&dir, &format!("library-empty-{theme}-1440x900"));
    }
}

/// Stage C evidence for Downloads: every transfer state at the reference
/// sizes in both themes, plus the empty screen.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_downloads_stage_c() {
    let _serial = screenshot_lock();
    let dir = out_dir().join("stage-f");
    std::fs::create_dir_all(&dir).unwrap();
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        seed_download_states(&mut harness);
        for (label, width, height) in [
            ("1280x800", 1280.0f32, 800.0f32),
            ("1440x900", 1440.0, 900.0),
            ("1800x1000", 1800.0, 1000.0),
            ("600x700", 600.0, 700.0),
        ] {
            harness.resize(width, height);
            harness.shot_to(&dir, &format!("downloads-{theme}-{label}"));
        }
    }
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        {
            let db = Database::open(&tmp.path().join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(tmp.path().to_path_buf(), tmp.path().join("downloads"));
        harness.update(|view, _| view.coordinator_mut().navigate(Screen::Downloads));
        harness.resize(1440.0, 900.0);
        harness.shot_to(&dir, &format!("downloads-empty-{theme}-1440x900"));
    }
}

/// Stage C evidence for History: partial, completed, films, series and
/// different dates at the reference sizes in both themes, plus the empty list.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_history_stage_c() {
    let _serial = screenshot_lock();
    let dir = out_dir().join("stage-g");
    std::fs::create_dir_all(&dir).unwrap();
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        harness.update(|view, _| {
            use torrent_video_player::core::state::HistoryEntry;
            let state = view.coordinator_mut().state_mut();
            state.history = vec![
                HistoryEntry {
                    id: 1,
                    torrent_id: Some(SHOW_HASH.to_string()),
                    file_index: Some(0),
                    title: "My.Show.S01E01.1080p.mkv".to_string(),
                    source_path: None,
                    fallback_path: None,
                    position: 620.0,
                    duration: 1400.0,
                    last_played_at: 1_766_000_000,
                },
                HistoryEntry {
                    id: 2,
                    torrent_id: None,
                    file_index: None,
                    title: "Another.Movie.2021.1080p.mkv".to_string(),
                    source_path: Some("/tmp/Another.Movie.2021.1080p.mkv".to_string()),
                    fallback_path: None,
                    position: 7_180.0,
                    duration: 7_180.0,
                    last_played_at: 1_765_500_000,
                },
                HistoryEntry {
                    id: 3,
                    torrent_id: None,
                    file_index: None,
                    title: "My.Show.S01E01.1080p.mkv".to_string(),
                    source_path: Some("/tmp/My.Show.S01E01.1080p.mkv".to_string()),
                    fallback_path: None,
                    position: 12.0,
                    duration: 1400.0,
                    last_played_at: 1_765_000_000,
                },
                HistoryEntry {
                    id: 4,
                    torrent_id: Some(SHOW_HASH.to_string()),
                    file_index: Some(1),
                    title: "My.Show.S01E02.1080p.mkv".to_string(),
                    source_path: None,
                    fallback_path: None,
                    position: 0.0,
                    duration: 1_320.0,
                    last_played_at: 1_763_500_000,
                },
            ];
        });
        harness.update(|view, _| view.coordinator_mut().navigate(Screen::History));
        for (label, width, height) in [
            ("1280x800", 1280.0f32, 800.0f32),
            ("1440x900", 1440.0, 900.0),
            ("1800x1000", 1800.0, 1000.0),
            ("600x700", 600.0, 700.0),
        ] {
            harness.resize(width, height);
            harness.shot_to(&dir, &format!("history-{theme}-{label}"));
        }
    }
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        {
            let db = Database::open(&tmp.path().join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(tmp.path().to_path_buf(), tmp.path().join("downloads"));
        harness.update(|view, _| view.coordinator_mut().navigate(Screen::History));
        harness.resize(1440.0, 900.0);
        harness.shot_to(&dir, &format!("history-empty-{theme}-1440x900"));
    }
}

/// Seeds three plugin files plus saved rows so the Plugins screen shows the
/// enabled, disabled and load-error states.
fn seed_plugin_screen(data_dir: &Path) {
    use torrent_video_player::persistence::search_plugins::SavedSearchPlugin;

    let fixture = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plugins/discover.py"),
    )
    .unwrap();
    let engines_dir = data_dir.join("search/nova3/engines");
    std::fs::create_dir_all(&engines_dir).unwrap();
    for engine in ["enabledsrc", "disabledsrc", "brokensrc"] {
        std::fs::write(engines_dir.join(format!("{engine}.py")), &fixture).unwrap();
    }
    let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
    for (engine, name, enabled, error) in [
        ("enabledsrc", "Enabled Source", true, None),
        ("disabledsrc", "Disabled Source", false, None),
        (
            "brokensrc",
            "Broken Source",
            true,
            Some("SyntaxError: invalid syntax (line 12)"),
        ),
    ] {
        db.save_search_plugin(&SavedSearchPlugin {
            engine: engine.to_string(),
            name: name.to_string(),
            site_url: "https://example.org".to_string(),
            categories: "movies tv".to_string(),
            version: Some("1.2.0".to_string()),
            author: Some("Example".to_string()),
            source_url: Some(format!("https://example.org/{engine}.py")),
            enabled,
            installed_at: 1_700_000_000,
            updated_at: 1_700_000_000,
            last_error: error.map(str::to_string),
        })
        .unwrap();
    }
}

/// Stage C evidence for Plugins: three provider states at the reference sizes
/// in both themes, plus the empty list.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_plugins_stage_c() {
    let _serial = screenshot_lock();
    let dir = out_dir().join("stage-h");
    std::fs::create_dir_all(&dir).unwrap();
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        seed_plugin_screen(&data_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        harness.update(|view, _| view.coordinator_mut().navigate(Screen::SearchPlugins));
        for (label, width, height) in [
            ("1280x800", 1280.0f32, 800.0f32),
            ("1440x900", 1440.0, 900.0),
            ("1800x1000", 1800.0, 1000.0),
            ("600x700", 600.0, 700.0),
        ] {
            harness.resize(width, height);
            harness.shot_to(&dir, &format!("plugins-{theme}-{label}"));
        }
    }
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        {
            let db = Database::open(&tmp.path().join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(tmp.path().to_path_buf(), tmp.path().join("downloads"));
        harness.update(|view, _| view.coordinator_mut().navigate(Screen::SearchPlugins));
        harness.resize(1440.0, 900.0);
        harness.shot_to(&dir, &format!("plugins-empty-{theme}-1440x900"));
    }
}

/// Stage C evidence for Settings: every category at 1440x900 in both themes,
/// plus the compact and wide reference sizes.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_settings_stage_c() {
    use torrent_video_player::ui::settings::SettingsCategory;

    let _serial = screenshot_lock();
    let dir = out_dir().join("stage-i");
    std::fs::create_dir_all(&dir).unwrap();
    let categories = [
        ("all", SettingsCategory::All),
        ("appearance", SettingsCategory::Appearance),
        ("playback", SettingsCategory::Playback),
        ("downloads", SettingsCategory::Downloads),
        ("network", SettingsCategory::Network),
        ("search", SettingsCategory::Search),
        ("content", SettingsCategory::Content),
        ("services", SettingsCategory::Services),
        ("data", SettingsCategory::Data),
        ("about", SettingsCategory::About),
    ];
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        harness.update(|view, _| view.coordinator_mut().navigate(Screen::Settings));
        for (slug, category) in categories {
            harness.update(|view, cx| view.set_settings_category_for_test(category, cx));
            harness.resize(1440.0, 900.0);
            harness.shot_to(&dir, &format!("settings-{theme}-1440x900-{slug}"));
        }
        // Reference sizes on the default "All" view.
        harness.update(|view, cx| view.set_settings_category_for_test(SettingsCategory::All, cx));
        for (label, width, height) in [
            ("1280x800", 1280.0f32, 800.0f32),
            ("1800x1000", 1800.0, 1000.0),
            ("600x700", 600.0, 700.0),
        ] {
            harness.resize(width, height);
            harness.shot_to(&dir, &format!("settings-{theme}-{label}"));
        }
    }
}

/// Stage C evidence for the Player: control layout at the reference sizes in
/// both themes, with the subtitle and speed menus open.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_player_stage_c() {
    let _serial = screenshot_lock();
    use common::{Seeder, create_torrent_fixture, generate_video};
    if !common::ffmpeg_available() {
        eprintln!("skipping: ffmpeg unavailable");
        return;
    }
    let dir = out_dir().join("stage-j");
    std::fs::create_dir_all(&dir).unwrap();
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let source_dir = tmp.path().join("source");
        let season = source_dir.join("Season 1");
        generate_video(&season, "Show.S01E01.mp4", "mp4", 30.0, Some(400));
        generate_video(&season, "Show.S01E02.mp4", "mp4", 30.0, Some(400));
        let fixture = create_torrent_fixture(
            &source_dir,
            &tmp.path().join("show.torrent"),
            Some(32 * 1024),
        );
        let seeder = Seeder::start(&source_dir, fixture.torrent_bytes.clone(), true);
        let download_dir = tmp.path().join("downloads");
        {
            let data_dir = tmp.path().join("data");
            std::fs::create_dir_all(&data_dir).unwrap();
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(tmp.path().join("data"), download_dir.clone());
        let torrent_path = fixture.torrent_path.to_string_lossy().to_string();
        harness.update(|view, _| {
            view.coordinator_mut()
                .ensure_headless_player_for_test()
                .unwrap();
            view.coordinator_mut()
                .set_initial_peers_for_test(vec![seeder.addr]);
            view.coordinator_mut().execute(Command::AddTorrent {
                reference: torrent_path,
                download_dir: Some(download_dir),
            });
        });
        wait_for(&mut harness, "metadata", |harness| {
            harness.read(|view| {
                view.coordinator()
                    .state()
                    .torrents
                    .iter()
                    .any(|torrent| torrent.files.len() == 2)
            })
        });
        let (torrent_id, first) = harness.read(|view| {
            let state = view.coordinator().state();
            let torrent = state
                .torrents
                .iter()
                .find(|torrent| torrent.files.len() == 2)
                .unwrap();
            let index = torrent
                .files
                .iter()
                .find(|file| file.relative_path.ends_with("S01E01.mp4"))
                .unwrap()
                .file_index;
            (torrent.info_hash.clone(), index)
        });
        harness.update(|view, _| {
            view.coordinator_mut().execute(Command::PlayTorrent {
                torrent_id,
                file_index: first,
            });
        });
        wait_for(&mut harness, "playback", |harness| {
            harness.read(|view| {
                let player = &view.coordinator().state().player;
                player.status == PlaybackStatus::Playing && player.position > 1.0
            })
        });
        for (label, width, height) in [
            ("1280x800", 1280.0f32, 800.0f32),
            ("1440x900", 1440.0, 900.0),
            ("1800x1000", 1800.0, 1000.0),
            ("600x700", 600.0, 700.0),
        ] {
            harness.resize(width, height);
            // Keep the controls on screen for the capture.
            harness.update(|view, _| view.show_player_controls_for_test());
            harness.shot_to(&dir, &format!("player-{theme}-{label}"));
        }
        harness.resize(1440.0, 900.0);
        harness.update(|view, _| view.show_player_controls_for_test());
        let handle = harness.window;
        harness
            .cx
            .update_window(handle, |_, window, cx| {
                actions::click_element(window, cx, "player.subtitles").expect("subtitles click");
            })
            .unwrap();
        harness.shot_to(&dir, &format!("player-{theme}-subtitles-menu"));
        harness
            .cx
            .update_window(handle, |_, window, cx| {
                actions::press_key(window, cx, "escape").ok();
            })
            .unwrap();
        harness.update(|view, _| view.show_player_controls_for_test());
        harness
            .cx
            .update_window(handle, |_, window, cx| {
                actions::click_element(window, cx, "player.speed").expect("speed click");
            })
            .unwrap();
        harness.shot_to(&dir, &format!("player-{theme}-speed-menu"));
        harness
            .cx
            .update_window(handle, |_, window, cx| {
                actions::press_key(window, cx, "escape").ok();
            })
            .unwrap();
        harness.update(|view, _| view.coordinator_mut().execute(Command::PlaybackPause));
        harness.update(|view, _| view.show_player_controls_for_test());
        harness.shot_to(&dir, &format!("player-{theme}-paused"));
        harness.update(|view, _| view.coordinator_mut().execute(Command::Shutdown));
        seeder.stop();
    }
}

/// Final global polish evidence: every non-player screen at 1440x900 and
/// 600x700 in both themes, into `target/ui-screens/final/` (kept apart from
/// the regression baselines).
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_final_collection() {
    let _serial = screenshot_lock();
    let dir = out_dir().join("final");
    std::fs::create_dir_all(&dir).unwrap();
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        seed_plugin_screen(&data_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        seed_download_states(&mut harness);
        harness.update(|view, _| view.show_player_controls_for_test());
        let screens = [
            ("home", Screen::Home),
            ("discover", Screen::Search),
            ("library", Screen::Library),
            ("downloads", Screen::Downloads),
            ("history", Screen::History),
            ("plugins", Screen::SearchPlugins),
            ("settings", Screen::Settings),
        ];
        for (label, width, height) in [("1440x900", 1440.0f32, 900.0f32), ("600x700", 600.0, 700.0)]
        {
            harness.resize(width, height);
            for (slug, screen) in screens {
                harness.update(|view, _| view.coordinator_mut().navigate(screen));
                harness.shot_to(&dir, &format!("{slug}-{theme}-{label}"));
            }
            if label == "600x700" {
                harness.update(|view, cx| {
                    view.coordinator_mut().navigate(Screen::Home);
                    view.toggle_compact_nav_for_test(cx);
                });
                harness.shot_to(&dir, &format!("drawer-{theme}-600x700"));
                harness.update(|view, cx| view.toggle_compact_nav_for_test(cx));
            }
        }
        harness.update(|view, _| view.coordinator_mut().execute(Command::Shutdown));
    }
}

/// Pending-artwork evidence: every generated thumbnail is marked in-flight for
/// the seeded items so Library, Home and History render their real Pending
/// branch, in both themes.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_artwork_pending_states() {
    let _serial = screenshot_lock();
    let dir = out_dir().join("artwork-states");
    std::fs::create_dir_all(&dir).unwrap();
    for theme in ["light", "dark"] {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let download_dir = tmp.path().join("downloads");
        seeded_library(&data_dir, &download_dir);
        {
            let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
            db.set_setting("theme", theme).unwrap();
        }
        let mut harness = Harness::new(data_dir, download_dir);
        harness.update(|view, _| {
            let state = view.coordinator_mut().state();
            let keys: Vec<(String, usize)> = state
                .torrents
                .iter()
                .map(|t| (t.info_hash.clone(), t.selected_file.unwrap_or(0)))
                .collect();
            let history_keys: Vec<(String, usize)> = state
                .history
                .iter()
                .filter_map(|h| h.torrent_id.clone().zip(h.file_index))
                .collect();
            let coord = view.coordinator_mut();
            for (hash, file) in keys.into_iter().chain(history_keys) {
                coord.mark_thumbnail_inflight_for_test(&hash, file);
            }
        });
        for (slug, screen) in [
            ("home", Screen::Home),
            ("library", Screen::Library),
            ("history", Screen::History),
        ] {
            harness.update(|view, _| view.coordinator_mut().navigate(screen));
            // Tall viewport so the torrent rows and their artwork stay in frame.
            harness.resize(1440.0, 1500.0);
            harness.shot_to(&dir, &format!("pending-{slug}-{theme}-1440x1500"));
        }
    }
}

/// Managed download cleanup evidence: cleaned Library/Home items still show
/// their normal cards, Downloads shows the cleaned state, and Settings shows
/// the "Keep downloaded files" toggle in both states and both themes.
#[test]
#[ignore = "writes screenshots; run explicitly"]
fn render_managed_download_cleanup_states() {
    use torrent_video_player::core::state::Screen;

    let _serial = screenshot_lock();
    let dir = out_dir().join("managed-cleanup");
    std::fs::create_dir_all(&dir).unwrap();
    let movie_hash = "a".repeat(40);

    for theme in ["light", "dark"] {
        // --- Keep downloaded files OFF (default) -------------------------
        {
            let tmp = tempfile::tempdir().unwrap();
            let data_dir = tmp.path().join("data");
            let download_dir = tmp.path().join("downloads");
            std::fs::create_dir_all(&data_dir).unwrap();
            {
                let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
                db.set_setting("theme", theme).unwrap();
                let root =
                    std::fs::canonicalize(&download_dir).unwrap_or_else(|_| download_dir.clone());
                std::fs::create_dir_all(&root).unwrap();
                let relative = "Another.Movie.2021.1080p.mkv";
                let abs = root.join(relative);
                std::fs::write(&abs, vec![0u8; 64]).unwrap();
                let meta = std::fs::metadata(&abs).unwrap();
                let fp =
                    torrent_video_player::torrent::ownership::FileFingerprint::from_metadata(&meta);
                db.record_managed_download_created(
                    &movie_hash,
                    0,
                    &root.to_string_lossy(),
                    relative,
                    &std::fs::canonicalize(&abs).unwrap().to_string_lossy(),
                    fp.size,
                    fp.mtime_ns,
                    fp.dev,
                    fp.ino,
                    1,
                )
                .unwrap();
                let record = db
                    .list_managed_downloads_for(&movie_hash)
                    .unwrap()
                    .remove(0);
                db.mark_managed_download_cleaned(record.id, 2).unwrap();
                std::fs::remove_file(&abs).unwrap();
            }
            let mut harness = Harness::new(data_dir, download_dir);
            harness.resize(1440.0, 900.0);
            seed_library_screen(&mut harness);
            harness.update(|view, _| {
                view.coordinator_mut()
                    .state_mut()
                    .cleaned_torrents
                    .insert(movie_hash.clone());
            });

            harness.update(|view, _| view.coordinator_mut().navigate(Screen::Home));
            harness.shot_to(&dir, &format!("cleanup-home-{theme}-1440x900"));
            harness.update(|view, _| view.coordinator_mut().navigate(Screen::Library));
            harness.shot_to(&dir, &format!("cleanup-library-{theme}-1440x900"));
            harness.update(|view, _| view.coordinator_mut().navigate(Screen::Downloads));
            harness.shot_to(&dir, &format!("cleanup-downloads-{theme}-1440x900"));
            harness.update(|view, cx| {
                view.coordinator_mut().navigate(Screen::Settings);
                view.set_settings_category_for_test(
                    torrent_video_player::ui::settings::SettingsCategory::Downloads,
                    cx,
                );
            });
            harness.shot_to(&dir, &format!("cleanup-settings-off-{theme}-1440x900"));
        }
        // --- Keep downloaded files ON ------------------------------------
        {
            let tmp = tempfile::tempdir().unwrap();
            let data_dir = tmp.path().join("data");
            let download_dir = tmp.path().join("downloads");
            std::fs::create_dir_all(&data_dir).unwrap();
            {
                let db = Database::open(&data_dir.join("library.sqlite3")).unwrap();
                db.set_setting("theme", theme).unwrap();
                db.set_setting("keep_downloaded_files", "true").unwrap();
            }
            let mut harness = Harness::new(data_dir, download_dir);
            harness.resize(1440.0, 900.0);
            harness.update(|view, cx| {
                view.coordinator_mut().navigate(Screen::Settings);
                view.set_settings_category_for_test(
                    torrent_video_player::ui::settings::SettingsCategory::Downloads,
                    cx,
                );
            });
            harness.shot_to(&dir, &format!("cleanup-settings-on-{theme}-1440x900"));
        }
    }
}
