use gpui::{App, AppContext, Bounds, QuitMode, Size, WindowBounds, WindowOptions, px, size};
use std::path::PathBuf;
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
    let coordinator = match AppCoordinator::new(paths) {
        Ok(coordinator) => coordinator,
        Err(e) => {
            logging::log("boot", format!("startup failed: {e}"));
            eprintln!("Failed to start Torrent Video Player: {e}");
            std::process::exit(1);
        }
    };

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
            let bounds = Bounds::centered(None, size(px(1100.0), px(760.0)), cx);
            cx.open_window(
                WindowOptions::default().window_bounds(Some(WindowBounds::Windowed(bounds))),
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

/// Prefer X11 on Linux when an X display is available, because libmpv embeds
/// its video surface reliably into X11 windows via `wid`. Falls back to the
/// platform default (Wayland) when no X display is present.
fn build_application() -> gpui::Application {
    #[cfg(target_os = "linux")]
    {
        let has_x11 = std::env::var("DISPLAY")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);
        let force_wayland = std::env::var("TVP_FORCE_WAYLAND")
            .map(|v| v == "1")
            .unwrap_or(false);
        if has_x11 && !force_wayland {
            logging::log("platform", "selected X11 windowing backend (DISPLAY set)");
            gpui_ce_platform::linux(gpui::WindowingModes::X11)
        } else {
            logging::log(
                "platform",
                format!(
                    "selected default/Wayland windowing backend (has_x11={has_x11}, force_wayland={force_wayland})"
                ),
            );
            gpui_ce_platform::application()
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        logging::log("platform", "selected platform default windowing backend");
        gpui_ce_platform::application()
    }
}

#[allow(dead_code)]
fn _unused_size(_: Size<gpui::Pixels>) {}
