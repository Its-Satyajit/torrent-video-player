// Release builds are windowed apps on Windows: without this the packaged
// binary opens a console window alongside the player. Debug builds keep the
// console so `tracing`/panic output stays visible.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{App, AppContext, Bounds, QuitMode, Size, WindowBounds, WindowOptions, px, size};
use std::path::PathBuf;
use std::sync::Arc;
use torrent_video_player::app::{AppView, register_keybindings};
use torrent_video_player::assets::Assets;
use torrent_video_player::coordinator::{AppCoordinator, AppPaths};
use torrent_video_player::logging;
use torrent_video_player::ui::theme;

fn parse_args() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--open" {
            return args.next().map(PathBuf::from);
        }
        if !arg.starts_with('-') {
            return Some(PathBuf::from(arg));
        }
    }
    None
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .with_target(false)
        .init();

    let auto_open = parse_args();
    let paths = AppPaths::app_default();
    let log_path = paths.data_dir.join("app.log");
    if let Err(e) = logging::init(&log_path) {
        eprintln!(
            "Failed to initialize lifecycle log {}: {e}",
            log_path.display()
        );
    }
    let default_panic_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        logging::log("panic", info.to_string());
        default_panic_hook(info);
    }));
    logging::log(
        "boot",
        format!(
            "auto_open={:?} data_dir={} database={} torrent_state={} default_download_dir={}",
            auto_open,
            paths.data_dir.display(),
            paths.database_path.display(),
            paths.torrent_state_dir.display(),
            paths.default_download_dir.display()
        ),
    );
    match torrent_video_player::updater::apply_staged_update_and_relaunch(&paths.data_dir) {
        Ok(true) => std::process::exit(0),
        Ok(false) => {}
        Err(error) => logging::log(
            "update",
            format!("could not install staged update: {error}"),
        ),
    }
    let mut coordinator = match AppCoordinator::new(paths) {
        Ok(coordinator) => coordinator,
        Err(e) => {
            logging::log("boot", format!("startup failed: {e}"));
            eprintln!("Failed to start Torrent Video Player: {e}");
            std::process::exit(1);
        }
    };
    coordinator.check_for_updates();

    let app = build_application().with_assets(Assets);
    #[cfg(debug_assertions)]
    let app = if torrent_video_player::debug::bridge_enabled() {
        app.with_accessibility_forced()
    } else {
        app
    };
    let start_debug_bridge = torrent_video_player::debug::bridge_enabled();
    app.with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            logging::log("ui", "GPUI application event loop started");
            theme::load_fonts(cx);
            register_keybindings(cx);
            let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
            cx.open_window(
                WindowOptions::default()
                    .window_bounds(Some(WindowBounds::Windowed(bounds)))
                    .app_id(Some("torrent-video-player".to_string()))
                    .icon(window_icon()),
                move |window, cx| {
                    cx.new(|cx| {
                        AppView::new(window, cx, coordinator, auto_open, start_debug_bridge)
                    })
                },
            )
            .expect("failed to open main window");
            cx.activate(true);
            logging::log("ui", "main window opened and activated");
        });
    logging::log("boot", "GPUI event loop exited");
}

fn window_icon() -> Option<Arc<image::RgbaImage>> {
    let bytes = include_bytes!("../assets/icons/hicolor/256x256/apps/torrent-video-player.png");
    image::load_from_memory(bytes)
        .ok()
        .map(|image| Arc::new(image.to_rgba8()))
}

/// Windowing preference. Wayland first (native), X11 as the fallback for X11
/// sessions and Wayland compositors that cannot be scripted/driven reliably.
#[cfg(target_os = "linux")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Windowing {
    WaylandFirst,
    X11Only,
    WaylandOnly,
}

/// Resolve the windowing preference from the environment.
///
/// `TVP_WINDOWING=wayland|x11` forces one backend; `TVP_FORCE_X11=1` and
/// `TVP_FORCE_WAYLAND=1` are kept as aliases for the same overrides.
#[cfg(target_os = "linux")]
fn windowing_preference() -> Windowing {
    let explicit = std::env::var("TVP_WINDOWING")
        .ok()
        .map(|v| v.trim().to_ascii_lowercase());
    let flag = |name: &str| std::env::var(name).map(|v| v == "1").unwrap_or(false);
    match explicit.as_deref() {
        Some("wayland") => Windowing::WaylandOnly,
        Some("x11") => Windowing::X11Only,
        Some(_) => Windowing::WaylandFirst,
        None if flag("TVP_FORCE_X11") => Windowing::X11Only,
        None if flag("TVP_FORCE_WAYLAND") => Windowing::WaylandOnly,
        None => Windowing::WaylandFirst,
    }
}

/// Choose the Linux windowing backend: native Wayland when the session offers
/// it, otherwise X11. `select_backend` in gpui_linux checks the Wayland socket
/// first and falls through to `DISPLAY`, so allowing both modes gives native
/// Wayland precedence and a working X11/XWayland fallback.
fn build_application() -> gpui::Application {
    #[cfg(target_os = "linux")]
    {
        use gpui::WindowingModes;
        let has_x11 = std::env::var("DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
        let has_wayland = std::env::var("WAYLAND_DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
        let preference = windowing_preference();

        // Only restrict to one backend when the user asked for it; otherwise
        // allow both so a missing/failing session still gets a window.
        let modes = match preference {
            Windowing::X11Only => WindowingModes::X11,
            Windowing::WaylandOnly => WindowingModes::WAYLAND,
            Windowing::WaylandFirst => {
                if has_wayland {
                    WindowingModes::WAYLAND | WindowingModes::X11
                } else {
                    WindowingModes::X11
                }
            }
        };
        let selected = if modes.contains(WindowingModes::WAYLAND) && has_wayland {
            "wayland"
        } else if modes.contains(WindowingModes::X11) && has_x11 {
            "x11"
        } else {
            "headless"
        };
        logging::log(
            "platform",
            format!(
                "selected windowing backend={selected} preference={preference:?} has_wayland={has_wayland} has_x11={has_x11}"
            ),
        );
        gpui_ce_platform::linux(modes)
    }
    #[cfg(not(target_os = "linux"))]
    {
        logging::log("platform", "selected platform default windowing backend");
        gpui_ce_platform::application()
    }
}

#[allow(dead_code)]
fn _unused_size(_: Size<gpui::Pixels>) {}
