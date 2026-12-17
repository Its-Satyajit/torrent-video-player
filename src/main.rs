use gpui::{App, AppContext, Bounds, QuitMode, Size, WindowBounds, WindowOptions, px, size};
use std::path::PathBuf;
use torrent_video_player::app::{AppView, register_keybindings};
use torrent_video_player::assets::Assets;
use torrent_video_player::coordinator::{AppCoordinator, AppPaths};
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
    let coordinator = match AppCoordinator::new(paths) {
        Ok(coordinator) => coordinator,
        Err(e) => {
            eprintln!("Failed to start Torrent Video Player: {e}");
            std::process::exit(1);
        }
    };

    let app = build_application().with_assets(Assets);
    app.with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            theme::load_fonts(cx);
            register_keybindings(cx);
            let bounds = Bounds::centered(None, size(px(1100.0), px(760.0)), cx);
            cx.open_window(
                WindowOptions::default().window_bounds(Some(WindowBounds::Windowed(bounds))),
                move |window, cx| cx.new(|cx| AppView::new(window, cx, coordinator, auto_open)),
            )
            .expect("failed to open main window");
            cx.activate(true);
        });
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
            return gpui_ce_platform::linux(gpui::WindowingModes::X11);
        }
    }
    gpui_ce_platform::application()
}

#[allow(dead_code)]
fn _unused_size(_: Size<gpui::Pixels>) {}
