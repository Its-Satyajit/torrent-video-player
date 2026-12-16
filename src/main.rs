use gpui::prelude::*;
use gpui::{div, px, rgb, SharedString, Size, Text, WindowBounds, WindowOptions};

mod mpv;

struct AppView;

impl gpui::Render for AppView {
    fn render(
        &mut self,
        _window: &mut gpui::Window,
        cx: &mut gpui::Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        div()
            .size_full()
            .child(Text::new_inaccessible(SharedString::from(
                "Torrent Video Player",
            )))
            .child(cx.new(|_cx| VideoPlayer::new()))
    }
}

/// Video player view backed by libmpv.
///
/// Lazily creates an mpv instance on first render, embedding video into
/// this GPUI window via the `wid` option (X11/Xcb on Linux).
struct VideoPlayer {
    mpv: Option<mpv::Mpv>,
    path: Option<String>,
}

impl VideoPlayer {
    fn new() -> Self {
        Self { mpv: None, path: None }
    }

    /// Queue a file for playback on first render.
    fn loadfile(&mut self, path: String) {
        self.path = Some(path);
    }
}

impl gpui::Render for VideoPlayer {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        _cx: &mut gpui::Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        // Lazily create mpv on first render, embedding into this window.
        if self.mpv.is_none() {
            self.mpv = Some(
                mpv::Mpv::new(window, &[("vo", "gpu")]).expect("mpv should create and initialize"),
            );
        }

        // Play the queued file once, on the first frame mpv is ready.
        if let Some(path) = self.path.take() {
            if let Some(mpv) = &self.mpv {
                if let Err(e) = mpv.loadfile(&path) {
                    eprintln!("failed to loadfile {path}: {e}");
                }
            }
        }

        div()
            .size_full()
            .bg(rgb(0x000000))
            .child(Text::new_inaccessible(SharedString::from(
                "Video surface (mpv) — placeholder",
            )))
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let video_path = args.get(1).cloned();

    gpui_ce_platform::application().run(|cx| {
        cx.open_window(
            WindowOptions::default().window_bounds(Some(WindowBounds::centered(
                Size::new(px(900.0), px(600.0)),
                cx,
            ))),
            |_window, cx| {
                let mut view = cx.new(|_cx| VideoPlayer::new());
                if let Some(path) = video_path {
                    view.update(cx, |view, _cx| view.loadfile(path));
                }
                view
            },
        )
        .unwrap();
    });
}
