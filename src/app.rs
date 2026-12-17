use crate::coordinator::AppCoordinator;
use crate::core::commands::Command;
use crate::core::state::{AppSettings, Screen};
use crate::ui::widgets::{TextInput, button};
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, KeyBinding, PathPromptOptions, Render,
    SharedString, Subscription, Task, Window, actions, div, prelude::*, rgb,
};
use std::path::PathBuf;
use std::time::Duration;

actions!(
    tvp_player,
    [
        TogglePlay,
        SeekBackward,
        SeekForward,
        VolumeUp,
        VolumeDown,
        ToggleFullscreen,
        LeaveFullscreen,
        StopPlayback
    ]
);

pub fn register_keybindings(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("space", TogglePlay, Some("Player")),
        KeyBinding::new("left", SeekBackward, Some("Player")),
        KeyBinding::new("right", SeekForward, Some("Player")),
        KeyBinding::new("up", VolumeUp, Some("Player")),
        KeyBinding::new("down", VolumeDown, Some("Player")),
        KeyBinding::new("f", ToggleFullscreen, Some("Player")),
        KeyBinding::new("escape", LeaveFullscreen, Some("Player")),
        KeyBinding::new("s", StopPlayback, Some("Player")),
    ]);
}

pub struct AppView {
    pub(crate) coordinator: AppCoordinator,
    pub(crate) torrent_input: Entity<TextInput>,
    pub(crate) local_path_input: Entity<TextInput>,
    pub(crate) settings_download_dir: Entity<TextInput>,
    pub(crate) settings_max_concurrent: Entity<TextInput>,
    pub(crate) settings_dl_limit: Entity<TextInput>,
    pub(crate) settings_ul_limit: Entity<TextInput>,
    pub(crate) settings_draft: AppSettings,
    pub(crate) is_fullscreen: bool,
    pub(crate) pending_auto_open: Option<PathBuf>,
    pub(crate) startup_restore_done: bool,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) backend_error: Option<String>,
    pub(crate) _tick_task: Task<()>,
    pub(crate) _subscriptions: Vec<Subscription>,
}

impl AppView {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        coordinator: AppCoordinator,
        auto_open: Option<PathBuf>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let settings = coordinator.state().settings.clone();
        let torrent_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "torrent-input",
                "magnet:?xt=..., /path/to/file.torrent, or https://...torrent",
            )
        });
        let local_path_input = cx.new(|cx| {
            TextInput::new(
                cx,
                "local-path-input",
                "or type a local video path and click Open Local",
            )
        });
        let settings_download_dir =
            cx.new(|cx| TextInput::new(cx, "settings-download-dir", "Download directory"));
        let settings_download_dir = {
            settings_download_dir.update(cx, |i, cx| {
                i.set_text(settings.download_dir.to_string_lossy().to_string(), cx)
            });
            settings_download_dir
        };
        let settings_max_concurrent =
            cx.new(|cx| TextInput::new(cx, "settings-max-concurrent", "Max concurrent downloads"));
        settings_max_concurrent.update(cx, |i, cx| {
            i.set_text(settings.max_concurrent_downloads.to_string(), cx)
        });
        let settings_dl_limit = cx.new(|cx| {
            TextInput::new(
                cx,
                "settings-dl-limit",
                "Download limit KB/s (empty = unlimited)",
            )
        });
        settings_dl_limit.update(cx, |i, cx| {
            i.set_text(
                settings
                    .download_speed_limit_kbps
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                cx,
            )
        });
        let settings_ul_limit = cx.new(|cx| {
            TextInput::new(
                cx,
                "settings-ul-limit",
                "Upload limit KB/s (empty = unlimited)",
            )
        });
        settings_ul_limit.update(cx, |i, cx| {
            i.set_text(
                settings
                    .upload_speed_limit_kbps
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                cx,
            )
        });

        let tick_task = cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let updated = view.update(cx, |view, cx| {
                    let changed = view.coordinator.process_events();
                    if changed {
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        });

        let quit_subscription = cx.on_app_quit(|view, _cx| {
            view.coordinator.shutdown();
            async {}
        });

        Self {
            coordinator,
            torrent_input,
            local_path_input,
            settings_download_dir,
            settings_max_concurrent,
            settings_dl_limit,
            settings_ul_limit,
            settings_draft: settings,
            is_fullscreen: false,
            pending_auto_open: auto_open,
            startup_restore_done: false,
            focus_handle,
            backend_error: None,
            _tick_task: tick_task,
            _subscriptions: vec![quit_subscription],
        }
    }

    pub(crate) fn ensure_backend(&mut self, window: &mut Window) {
        if !self.coordinator.player().has_backend() {
            let volume = self.coordinator.state().settings.volume;
            if let Err(e) = self
                .coordinator
                .player_mut()
                .ensure_backend(&*window, volume)
                && self.backend_error.is_none()
            {
                self.backend_error = Some(e.to_string());
                self.coordinator
                    .report_error(format!("Video backend failed to initialize: {e}"));
            }
        }
        let mut handled_auto_open = false;
        if self.coordinator.player().has_backend()
            && let Some(path) = self.pending_auto_open.take()
        {
            self.coordinator.execute(Command::OpenLocalFile { path });
            handled_auto_open = true;
        }
        if self.coordinator.player().has_backend() && !self.startup_restore_done {
            self.startup_restore_done = true;
            if !handled_auto_open {
                self.coordinator.restore_last_playback_on_start();
            }
        }
        self.update_surface_bounds(window);
    }

    fn update_surface_bounds(&mut self, window: &mut Window) {
        if !self.coordinator.player().has_backend() {
            return;
        }
        let screen = self.coordinator.state().screen;
        let visible = screen == Screen::Player;
        if !visible {
            self.coordinator.player_mut().set_surface_visible(false);
            return;
        }
        let scale = window.scale_factor();
        let viewport = window.viewport_size();
        let width = (viewport.width.as_f32() * scale).round().max(1.0) as u32;
        let height = (viewport.height.as_f32() * scale).round().max(1.0) as u32;
        if window.is_fullscreen() {
            self.coordinator
                .player_mut()
                .set_surface_bounds(0, 0, width, height);
        } else {
            let toolbar_h = (38.0 * scale).round() as u32;
            let notification_h = if self.coordinator.state().notification.is_some() {
                (34.0 * scale).round() as u32
            } else {
                0
            };
            let controls_h = (96.0 * scale).round() as u32;
            let top = toolbar_h + notification_h;
            let video_h = height.saturating_sub(top + controls_h).max(1);
            self.coordinator
                .player_mut()
                .set_surface_bounds(0, top as i32, width, video_h);
        }
        self.coordinator.player_mut().set_surface_visible(true);
    }

    pub(crate) fn handle_command(&mut self, command: Command, cx: &mut Context<Self>) {
        self.coordinator.execute(command);
        cx.notify();
    }

    pub(crate) fn submit_torrent_input(&mut self, cx: &mut Context<Self>) {
        let reference = self.torrent_input.read(cx).text().trim().to_string();
        if reference.is_empty() {
            self.coordinator
                .report_error("Enter a magnet link, .torrent path or HTTP(S) URL");
            cx.notify();
            return;
        }
        self.torrent_input
            .update(cx, |input, cx| input.set_text("", cx));
        self.coordinator.execute(Command::AddTorrent {
            reference,
            download_dir: None,
        });
        cx.notify();
    }

    pub(crate) fn submit_local_path(&mut self, cx: &mut Context<Self>) {
        let path = self.local_path_input.read(cx).text().trim().to_string();
        if path.is_empty() {
            self.coordinator.report_error("Enter a local video path");
            cx.notify();
            return;
        }
        self.local_path_input
            .update(cx, |input, cx| input.set_text("", cx));
        self.coordinator.execute(Command::OpenLocalFile {
            path: PathBuf::from(path),
        });
        cx.notify();
    }

    pub(crate) fn prompt_open_file(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(SharedString::from("Open video file")),
        });
        cx.spawn(async move |view, cx| match receiver.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.into_iter().next() {
                    let _ = view.update(cx, |view, cx| {
                        view.coordinator.execute(Command::OpenLocalFile { path });
                        cx.notify();
                    });
                }
            }
            Ok(Ok(None)) => {}
            Ok(Err(e)) => {
                let _ = view.update(cx, |view, cx| {
                    view.coordinator.report_error(format!(
                        "File dialog unavailable: {e}. Use the path field instead."
                    ));
                    cx.notify();
                });
            }
            Err(_) => {}
        })
        .detach();
    }

    pub(crate) fn prompt_download_dir(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(SharedString::from("Choose download directory")),
        });
        cx.spawn(async move |view, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = view.update(cx, |view, cx| {
                    view.settings_draft.download_dir = path.clone();
                    view.settings_download_dir.update(cx, |i, cx| {
                        i.set_text(path.to_string_lossy().to_string(), cx)
                    });
                    // Persist only the directory choice, not unrelated unsaved
                    // toggles/inputs from the settings draft.
                    let mut settings = view.coordinator.state().settings.clone();
                    settings.download_dir = path;
                    view.coordinator.execute(Command::SaveSettings { settings });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn apply_settings_from_inputs(&mut self, cx: &mut Context<Self>) {
        let mut settings = self.settings_draft.clone();
        let dir = self
            .settings_download_dir
            .read(cx)
            .text()
            .trim()
            .to_string();
        if dir.is_empty() {
            self.coordinator
                .report_error("Download directory cannot be empty");
            cx.notify();
            return;
        }
        settings.download_dir = PathBuf::from(dir);
        let max_str = self
            .settings_max_concurrent
            .read(cx)
            .text()
            .trim()
            .to_string();
        match max_str.parse::<u32>() {
            Ok(v) if v >= 1 => settings.max_concurrent_downloads = v,
            _ => {
                self.coordinator
                    .report_error("Max concurrent downloads must be a positive integer");
                cx.notify();
                return;
            }
        }
        let parse_optional = |text: &str| -> Result<Option<u32>, String> {
            let t = text.trim();
            if t.is_empty() {
                Ok(None)
            } else {
                t.parse::<u32>()
                    .map(Some)
                    .map_err(|_| "limit must be a positive integer or empty".to_string())
            }
        };
        let dl = self.settings_dl_limit.read(cx).text().to_string();
        let ul = self.settings_ul_limit.read(cx).text().to_string();
        match parse_optional(&dl) {
            Ok(v) => settings.download_speed_limit_kbps = v,
            Err(e) => {
                self.coordinator
                    .report_error(format!("Download limit: {e}"));
                cx.notify();
                return;
            }
        }
        match parse_optional(&ul) {
            Ok(v) => settings.upload_speed_limit_kbps = v,
            Err(e) => {
                self.coordinator.report_error(format!("Upload limit: {e}"));
                cx.notify();
                return;
            }
        }
        self.settings_draft = settings.clone();
        self.coordinator.execute(Command::SaveSettings { settings });
        cx.notify();
    }

    fn render_toolbar(&self, current: Screen, cx: &mut Context<Self>) -> AnyElement {
        let tabs = [
            (Screen::Home, "Home", "nav-home"),
            (Screen::Downloads, "Downloads", "nav-downloads"),
            (Screen::Library, "Library", "nav-library"),
            (Screen::Player, "Player", "nav-player"),
            (Screen::Settings, "Settings", "nav-settings"),
        ];
        let mut row = div()
            .flex()
            .items_center()
            .gap_2()
            .w_full()
            .px_4()
            .py_2()
            .bg(rgb(0x111113))
            .border_b_1()
            .border_color(rgb(0x27272a))
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(0xf4f4f5))
                    .mr_4()
                    .child("Torrent Video Player"),
            );
        for (screen, label, id) in tabs {
            let is_current = current == screen;
            let mut el = button(id, label);
            if is_current {
                el = el
                    .bg(rgb(0x2563eb))
                    .text_color(rgb(0xffffff))
                    .border_color(rgb(0x3b82f6));
            }
            row = row.child(el.on_click(cx.listener(move |view, _, _, cx| {
                view.coordinator.navigate(screen);
                cx.notify();
            })));
        }
        row.into_any_element()
    }

    fn render_notification(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let notification = self.coordinator.state().notification.clone()?;
        let bg = if notification.is_error {
            rgb(0x7f1d1d)
        } else {
            rgb(0x1e3a8a)
        };
        Some(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .w_full()
                .px_4()
                .py_2()
                .bg(bg)
                .child(
                    div()
                        .text_color(rgb(0xffffff))
                        .text_sm()
                        .child(notification.message),
                )
                .child(
                    button("dismiss-notification", "Dismiss").on_click(cx.listener(
                        |view, _, _, cx| {
                            view.coordinator.clear_notification();
                            cx.notify();
                        },
                    )),
                )
                .into_any_element(),
        )
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_backend(window);
        let current = self.coordinator.state().screen;
        let toolbar = self.render_toolbar(current, cx);
        let notification = self.render_notification(cx);
        let content: AnyElement = match current {
            Screen::Home => self.render_home(window, cx),
            Screen::TorrentDetails => self.render_torrent_details(window, cx),
            Screen::Downloads => self.render_downloads(window, cx),
            Screen::Library => self.render_library(window, cx),
            Screen::Player => self.render_player(window, cx),
            Screen::Settings => self.render_settings(window, cx),
        };

        div()
            .id("app-root")
            .track_focus(&self.focus_handle)
            .when(current == Screen::Player, |el| el.key_context("Player"))
            .on_action(cx.listener(|view, _: &TogglePlay, _window, cx| {
                view.handle_command(Command::PlaybackToggle, cx);
            }))
            .on_action(cx.listener(|view, _: &SeekBackward, _window, cx| {
                view.handle_command(Command::PlaybackSeekBy { delta: -10.0 }, cx);
            }))
            .on_action(cx.listener(|view, _: &SeekForward, _window, cx| {
                view.handle_command(Command::PlaybackSeekBy { delta: 10.0 }, cx);
            }))
            .on_action(cx.listener(|view, _: &VolumeUp, _window, cx| {
                view.handle_command(Command::AdjustVolume { delta: 5.0 }, cx);
            }))
            .on_action(cx.listener(|view, _: &VolumeDown, _window, cx| {
                view.handle_command(Command::AdjustVolume { delta: -5.0 }, cx);
            }))
            .on_action(cx.listener(|view, _: &ToggleFullscreen, window, cx| {
                window.toggle_fullscreen();
                view.is_fullscreen = window.is_fullscreen();
                cx.notify();
            }))
            .on_action(cx.listener(|view, _: &LeaveFullscreen, window, cx| {
                if window.is_fullscreen() {
                    window.toggle_fullscreen();
                }
                view.is_fullscreen = window.is_fullscreen();
                cx.notify();
            }))
            .on_action(cx.listener(|view, _: &StopPlayback, _window, cx| {
                view.handle_command(Command::StopPlayback, cx);
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x09090b))
            .text_color(rgb(0xe5e7eb))
            .child(toolbar)
            .when_some(notification, |root, notif| root.child(notif))
            .child(div().flex_1().min_h_0().w_full().child(content))
    }
}
