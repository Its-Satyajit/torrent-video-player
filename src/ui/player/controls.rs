//! Player bottom overlay and reusable GPUI-CE controls (gpuicn/Nova styling).

use super::{PlayerAction, PlayerMenu, format_speed};
use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{PlaybackStatus, PlayerState, format_time};
use crate::ui::{
    theme,
    widgets::{icon, tooltip_text},
};
use gpui::{
    Bounds, Context, Div, DragMoveEvent, FontWeight, MouseButton, Stateful, Window, div,
    prelude::*, px, relative, rgb, rgba,
};
use gpui_icons::LucideIcon;
use std::cell::Cell;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayerButtonSize {
    Sm,
    Md,
    Lg,
}

impl PlayerButtonSize {
    fn pixels(self) -> f32 {
        match self {
            PlayerButtonSize::Sm => 36.0,
            PlayerButtonSize::Md => 40.0,
            PlayerButtonSize::Lg => 44.0,
        }
    }

    fn icon_pixels(self) -> f32 {
        match self {
            PlayerButtonSize::Sm => 16.0,
            PlayerButtonSize::Md => 20.0,
            PlayerButtonSize::Lg => 20.0,
        }
    }
}

fn control_tab_index(id: &str) -> isize {
    match id {
        "player.back" => 1,
        "player.more" => 2,
        "player.shortcuts" => 3,
        "player.seek_bar" => 10,
        "player.previous_episode" => 8,
        "player.next_episode" => 9,
        "player.back_10" => 11,
        "player.play_pause" => 12,
        "player.forward_10" => 13,
        "player.mute" => 14,
        "player.volume_slider" => 15,
        "player.subtitles" => 16,
        "player.audio" => 17,
        "player.speed" => 18,
        "player.settings" => 19,
        "player.fullscreen" => 20,
        "player.diagnostics.close" => 21,
        "player.episodes" => 22,
        _ => 30,
    }
}

/// Keyboard shortcut that triggers a player control, when there is one.
/// Shown as a hint in tooltips; the visible/accessible label stays the action.
pub(crate) fn shortcut_hint(id: &str) -> Option<&'static str> {
    match id {
        "player.play_pause" => Some("Space"),
        "player.seek_bar" | "player.back_10" => Some("←"),
        "player.forward_10" => Some("→"),
        "player.volume_slider" => Some("↑ / ↓"),
        "player.mute" => Some("M"),
        "player.subtitles" => Some("C"),
        "player.fullscreen" => Some("F"),
        "player.next_episode" => Some("N"),
        "player.previous_episode" => Some("P"),
        "player.shortcuts" => Some("?"),
        "player.stop" => Some("S"),
        _ => None,
    }
}

fn tooltip_with_shortcut(label: &str, id: &str) -> String {
    match shortcut_hint(id) {
        Some(keys) => format!("{label} ({keys})"),
        None => label.to_string(),
    }
}

/// Reusable gpuicn/Nova-style icon button for the player chrome.
#[allow(clippy::too_many_arguments)]
fn player_click_restores_root_focus(action: &PlayerAction) -> bool {
    !matches!(
        action,
        PlayerAction::OpenMenu(_)
            | PlayerAction::More
            | PlayerAction::CloseMenu
            | PlayerAction::ToggleDiagnostics
            | PlayerAction::CloseDiagnostics
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn player_icon_button(
    view: &mut AppView,
    cx: &mut Context<AppView>,
    id: &str,
    label: &str,
    icon_kind: LucideIcon,
    size: PlayerButtonSize,
    selected: bool,
    expanded: bool,
    action: PlayerAction,
) -> Stateful<Div> {
    let menu_trigger = matches!(
        id,
        "player.more"
            | "player.episodes"
            | "player.subtitles"
            | "player.audio"
            | "player.speed"
            | "player.settings"
    );
    let focus = view.player_focus_handle(cx, id, control_tab_index(id));
    let pixels = size.pixels();
    let icon_pixels = size.icon_pixels();
    let debug_id = id.to_string();
    let accessibility_id = id.to_string();
    let label_owned = label.to_string();
    let tooltip_label = tooltip_with_shortcut(label, id);
    let click_action = action.clone();
    let key_action = action;
    div()
        .id(id.to_string())
        .role(gpui::Role::Button)
        .aria_label(label_owned.clone())
        .aria_selected(selected)
        .when(menu_trigger, |el| el.aria_expanded(expanded))
        .accessibility_id(accessibility_id)
        .debug_selector(move || debug_id.clone())
        .track_focus(&focus)
        .key_context("PlayerControl")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(pixels))
        .rounded(px(10.0))
        .border_2()
        .border_color(rgba(0x00000000))
        .bg(if selected {
            rgba(theme::player_selected())
        } else {
            rgba(0x00000000)
        })
        .text_color(if selected {
            rgb(theme::player_progress_fill())
        } else {
            rgb(theme::player_text())
        })
        .cursor_pointer()
        .hover(|style| style.bg(rgba(theme::player_hover())))
        .active(|style| style.bg(rgba(theme::player_alpha(0x24))))
        .focus_visible(|style| {
            style
                .border_color(rgb(theme::player_focus()))
                .bg(rgba(theme::player_hover()))
        })
        .tooltip(tooltip_text(tooltip_label))
        .child(
            icon(icon_kind)
                .size(px(icon_pixels))
                .text_color(if selected {
                    rgb(theme::player_progress_fill())
                } else {
                    rgb(theme::player_text())
                }),
        )
        .on_click(cx.listener(move |view, _, window, cx| {
            let restore_focus = player_click_restores_root_focus(&click_action);
            view.perform_player_action(click_action.clone(), window, cx);
            if restore_focus {
                window.focus(&view.focus_handle, cx);
            }
        }))
        .on_action(
            cx.listener(move |view, _: &crate::app::ActivateControl, window, cx| {
                view.perform_player_action(key_action.clone(), window, cx);
                cx.stop_propagation();
            }),
        )
}

/// Episode skip button. Renders dimmed and inert when there is no neighbour,
/// so the transport row never shifts as episodes start and end.
fn player_episode_button(
    view: &mut AppView,
    cx: &mut Context<AppView>,
    id: &str,
    label: &str,
    icon_kind: LucideIcon,
    action: Option<PlayerAction>,
) -> Stateful<Div> {
    let Some(action) = action else {
        let debug_id = id.to_string();
        return div()
            .id(id.to_string())
            .role(gpui::Role::Button)
            .aria_label(format!("{label} (unavailable)"))
            .accessibility_id(id.to_string())
            .debug_selector(move || debug_id.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(PlayerButtonSize::Md.pixels()))
            .rounded(px(10.0))
            .border_2()
            .border_color(rgba(0x00000000))
            .opacity(0.35)
            .text_color(rgb(theme::player_text_muted()))
            .child(
                icon(icon_kind)
                    .size(px(PlayerButtonSize::Md.icon_pixels()))
                    .text_color(rgb(theme::player_text_muted())),
            );
    };
    player_icon_button(
        view,
        cx,
        id,
        label,
        icon_kind,
        PlayerButtonSize::Md,
        false,
        false,
        action,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn player_text_button(
    view: &mut AppView,
    cx: &mut Context<AppView>,
    id: &str,
    label: &str,
    text: &str,
    selected: bool,
    expanded: bool,
    action: PlayerAction,
) -> Stateful<Div> {
    let menu_trigger = id == "player.speed";
    let focus = view.player_focus_handle(cx, id, control_tab_index(id));
    let debug_id = id.to_string();
    let accessibility_id = id.to_string();
    let tooltip_label = tooltip_with_shortcut(label, id);
    let click_action = action.clone();
    let key_action = action;
    div()
        .id(id.to_string())
        .role(gpui::Role::Button)
        .aria_label(label.to_string())
        .aria_selected(selected)
        .when(menu_trigger, |el| el.aria_expanded(expanded))
        .accessibility_id(accessibility_id)
        .debug_selector(move || debug_id.clone())
        .track_focus(&focus)
        .key_context("PlayerControl")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(36.0))
        .px(px(10.0))
        .rounded(px(10.0))
        .border_2()
        .border_color(rgba(0x00000000))
        .bg(if selected {
            rgba(theme::player_selected())
        } else {
            rgba(0x00000000)
        })
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if selected {
            rgb(theme::player_progress_fill())
        } else {
            rgb(theme::player_text())
        })
        .cursor_pointer()
        .hover(|style| style.bg(rgba(theme::player_hover())))
        .focus_visible(|style| {
            style
                .border_color(rgb(theme::player_focus()))
                .bg(rgba(theme::player_hover()))
        })
        .tooltip(tooltip_text(tooltip_label))
        .child(text.to_string())
        .on_click(cx.listener(move |view, _, window, cx| {
            let restore_focus = player_click_restores_root_focus(&click_action);
            view.perform_player_action(click_action.clone(), window, cx);
            if restore_focus {
                window.focus(&view.focus_handle, cx);
            }
        }))
        .on_action(
            cx.listener(move |view, _: &crate::app::ActivateControl, window, cx| {
                view.perform_player_action(key_action.clone(), window, cx);
                cx.stop_propagation();
            }),
        )
}

/// Prominent circular play/pause (or replay) control.
fn player_play_button(
    view: &mut AppView,
    cx: &mut Context<AppView>,
    player: &PlayerState,
) -> Stateful<Div> {
    let (label, icon_kind) = match player.status {
        PlaybackStatus::Playing => ("Pause", LucideIcon::Pause),
        // A finished video only has one sensible primary action: start over.
        PlaybackStatus::Ended => ("Replay from the beginning", LucideIcon::RotateCcw),
        _ => ("Play", LucideIcon::Play),
    };
    let focus = view.player_focus_handle(cx, "player.play_pause", 12);
    let click_action = PlayerAction::TogglePlay;
    div()
        .id("player.play_pause")
        .role(gpui::Role::Button)
        .aria_label(label)
        .accessibility_id("player.play_pause")
        .debug_selector(|| "player.play_pause".to_string())
        .track_focus(&focus)
        .key_context("PlayerControl")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(56.0))
        .rounded_full()
        .border_2()
        .border_color(rgba(0x00000000))
        .bg(rgb(theme::player_accent()))
        .text_color(rgb(theme::PLAYER_INK))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::PLAYER_ACCENT_HOVER)))
        .active(|style| style.bg(rgb(theme::PLAYER_ACCENT_ACTIVE)))
        .focus_visible(|style| style.border_color(rgb(theme::player_text())).shadow_lg())
        .tooltip(tooltip_text(tooltip_with_shortcut(
            label,
            "player.play_pause",
        )))
        .child(
            icon(icon_kind)
                .size(px(32.0))
                .text_color(rgb(theme::PLAYER_INK)),
        )
        .on_click(cx.listener(move |view, _, window, cx| {
            view.perform_player_action(click_action.clone(), window, cx);
            window.focus(&view.focus_handle, cx);
        }))
        .on_action(
            cx.listener(move |view, _: &crate::app::ActivateControl, window, cx| {
                view.perform_player_action(PlayerAction::TogglePlay, window, cx);
                cx.stop_propagation();
            }),
        )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayerSliderKind {
    Seek,
    Volume,
}

#[derive(Clone)]
struct PlayerSliderDrag {
    kind: PlayerSliderKind,
}

impl gpui::Render for PlayerSliderDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn fraction_from_x(position_x: gpui::Pixels, bounds: Bounds<gpui::Pixels>) -> f32 {
    let width = bounds.size.width.as_f32().max(1.0);
    (((position_x - bounds.left()).as_f32()) / width).clamp(0.0, 1.0)
}

impl AppView {
    fn seek_to_fraction(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let duration = self.coordinator.state().player.duration;
        if duration <= 0.0 {
            return;
        }
        let position = (fraction.clamp(0.0, 1.0) as f64) * duration;
        self.handle_command(Command::PlaybackSeek { position }, cx);
    }

    fn set_volume_fraction(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let volume = (fraction.clamp(0.0, 1.0) * 100.0) as f64;
        self.handle_command(Command::SetVolume { volume }, cx);
    }

    fn render_seek_slider(
        &mut self,
        player: &PlayerState,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let fraction = if player.duration > 0.0 {
            (player.position / player.duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        // How much of the media is already available locally: the downloaded
        // share of the torrent being streamed, or the whole file when playing
        // from disk. Shown behind the played span like YouTube's buffer bar.
        let buffered = self.player_buffered_fraction(player).max(fraction);
        let buffered_percent = (buffered * 100.0).round().clamp(0.0, 100.0) as u32;
        let focus = self.player_focus_handle(cx, "player.seek_bar", 10);
        let bounds: Rc<Cell<Option<Bounds<gpui::Pixels>>>> = Rc::new(Cell::new(None));
        let down_bounds = bounds.clone();
        let down_focus = focus.clone();
        let drag_bounds = bounds.clone();
        let id = "player.seek_bar";
        let debug_id = id.to_string();
        let accessibility_id = id.to_string();
        let aria = format!(
            "Playback position {} of {}, {buffered_percent} percent buffered",
            format_time(player.position),
            format_time(player.duration)
        );
        let disabled = player.duration <= 0.0;
        div()
            .id(id)
            .role(gpui::Role::Slider)
            .aria_label(aria)
            .aria_numeric_value(player.position)
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(player.duration.max(0.0))
            .accessibility_id(accessibility_id)
            .debug_selector(move || debug_id.clone())
            .track_focus(&focus)
            .tooltip(tooltip_text(tooltip_with_shortcut(
                "Seek",
                "player.seek_bar",
            )))
            .flex()
            .items_center()
            .w_full()
            .h(px(28.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(rgba(0x00000000))
            .cursor_pointer()
            .focus_visible(|style| style.border_color(rgb(theme::player_focus())))
            // Hit area is the full 28 px row and full width, not the 4 px
            // painted track, so clicking anywhere in the bar starts a seek.
            .on_prepaint(move |prepaint, _window, _cx| {
                bounds.set(Some(prepaint.bounds));
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &gpui::MouseDownEvent, window, cx| {
                    if let Some(b) = down_bounds.get() {
                        window.focus(&down_focus, cx);
                        let fraction = fraction_from_x(event.position.x, b);
                        view.seek_to_fraction(fraction, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .on_drag(
                PlayerSliderDrag {
                    kind: PlayerSliderKind::Seek,
                },
                |drag, _, _, cx| cx.new(|_| drag.clone()),
            )
            .on_drag_move(cx.listener(
                move |view, event: &DragMoveEvent<PlayerSliderDrag>, _window, cx| {
                    if event.drag(cx).kind == PlayerSliderKind::Seek
                        && let Some(b) = drag_bounds.get()
                    {
                        let fraction = fraction_from_x(event.event.position.x, b);
                        view.seek_to_fraction(fraction, cx);
                    }
                },
            ))
            .on_action(
                cx.listener(|view, _: &crate::app::SeekBackward, window, cx| {
                    view.perform_player_action(PlayerAction::SeekBy(-10.0), window, cx);
                    cx.stop_propagation();
                }),
            )
            .on_action(
                cx.listener(|view, _: &crate::app::SeekForward, window, cx| {
                    view.perform_player_action(PlayerAction::SeekBy(10.0), window, cx);
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("player.seek_track")
                    .relative()
                    .w_full()
                    .h(px(4.0))
                    .rounded_full()
                    .bg(rgb(theme::player_progress_track()))
                    .child(
                        // Buffered span: from the playhead to the end of what
                        // has already been fetched.
                        div()
                            .id("player.seek_buffered")
                            .absolute()
                            .left(relative(fraction))
                            .top(px(0.0))
                            .bottom(px(0.0))
                            .w(relative((buffered - fraction).max(0.0)))
                            .rounded_full()
                            .bg(rgb(theme::player_progress_buffered())),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(0.0))
                            .top(px(0.0))
                            .bottom(px(0.0))
                            .w(relative(fraction))
                            .rounded_full()
                            .bg(rgb(theme::player_progress_fill())),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(-5.0))
                            .left(relative(fraction))
                            .ml(px(-7.0))
                            .size(px(14.0))
                            .rounded_full()
                            .bg(rgb(theme::player_progress_fill()))
                            .border_1()
                            .border_color(rgb(theme::player_bg())),
                    ),
            )
            .opacity(if disabled { 0.55 } else { 1.0 })
    }

    fn render_volume_slider(
        &mut self,
        player: &PlayerState,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let fraction = (player.volume / 100.0).clamp(0.0, 1.0) as f32;
        let focus = self.player_focus_handle(cx, "player.volume_slider", 15);
        let bounds: Rc<Cell<Option<Bounds<gpui::Pixels>>>> = Rc::new(Cell::new(None));
        let down_bounds = bounds.clone();
        let down_focus = focus.clone();
        let drag_bounds = bounds.clone();
        let label = format!("Volume {:.0} percent", player.volume);
        div()
            .id("player.volume_slider")
            .role(gpui::Role::Slider)
            .aria_label(label)
            .aria_numeric_value(if player.muted { 0.0 } else { player.volume })
            .aria_min_numeric_value(0.0)
            .aria_max_numeric_value(100.0)
            .accessibility_id("player.volume_slider")
            .debug_selector(|| "player.volume_slider".to_string())
            .track_focus(&focus)
            .tooltip(tooltip_text(tooltip_with_shortcut(
                "Volume",
                "player.volume_slider",
            )))
            .flex()
            .items_center()
            .w(px(96.0))
            .h(px(28.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(rgba(0x00000000))
            .cursor_pointer()
            .focus_visible(|style| style.border_color(rgb(theme::player_focus())))
            // Hit area is the full 28 px row, not the 4 px painted track.
            .on_prepaint(move |prepaint, _window, _cx| {
                bounds.set(Some(prepaint.bounds));
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, event: &gpui::MouseDownEvent, window, cx| {
                    if let Some(b) = down_bounds.get() {
                        window.focus(&down_focus, cx);
                        let fraction = fraction_from_x(event.position.x, b);
                        view.set_volume_fraction(fraction, cx);
                        cx.stop_propagation();
                    }
                }),
            )
            .on_drag(
                PlayerSliderDrag {
                    kind: PlayerSliderKind::Volume,
                },
                |drag, _, _, cx| cx.new(|_| drag.clone()),
            )
            .on_drag_move(cx.listener(
                move |view, event: &DragMoveEvent<PlayerSliderDrag>, _window, cx| {
                    if event.drag(cx).kind == PlayerSliderKind::Volume
                        && let Some(b) = drag_bounds.get()
                    {
                        let fraction = fraction_from_x(event.event.position.x, b);
                        view.set_volume_fraction(fraction, cx);
                    }
                },
            ))
            .on_action(cx.listener(|view, _: &crate::app::VolumeUp, window, cx| {
                view.perform_player_action(PlayerAction::AdjustVolume(5.0), window, cx);
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|view, _: &crate::app::VolumeDown, window, cx| {
                view.perform_player_action(PlayerAction::AdjustVolume(-5.0), window, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .id("player.volume_track")
                    .relative()
                    .w_full()
                    .h(px(4.0))
                    .rounded_full()
                    .bg(rgb(theme::player_progress_track()))
                    .child(
                        div()
                            .absolute()
                            .left(px(0.0))
                            .top(px(0.0))
                            .bottom(px(0.0))
                            .w(relative(fraction))
                            .rounded_full()
                            .bg(if player.muted {
                                rgb(theme::player_progress_track())
                            } else {
                                rgb(theme::player_progress_fill())
                            }),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(-5.0))
                            .left(relative(fraction))
                            .ml(px(-7.0))
                            .size(px(14.0))
                            .rounded_full()
                            .bg(if player.muted {
                                rgb(theme::player_text_muted())
                            } else {
                                rgb(theme::player_progress_fill())
                            })
                            .border_1()
                            .border_color(rgb(theme::player_bg())),
                    ),
            )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_bottom_overlay(
        &mut self,
        player: &PlayerState,
        opacity: f32,
        is_fullscreen: bool,
        viewport_width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let compact = viewport_width < 720.0;
        let any_subtitle_selected = player.subtitle_tracks.iter().any(|track| track.selected);
        let subtitles = player_icon_button(
            self,
            cx,
            "player.subtitles",
            "Subtitles",
            LucideIcon::Captions,
            PlayerButtonSize::Md,
            any_subtitle_selected || self.player_menu == Some(PlayerMenu::Subtitles),
            self.player_menu == Some(PlayerMenu::Subtitles),
            PlayerAction::OpenMenu(PlayerMenu::Subtitles),
        );
        let audio = player_icon_button(
            self,
            cx,
            "player.audio",
            "Audio track",
            LucideIcon::AudioLines,
            PlayerButtonSize::Md,
            self.player_menu == Some(PlayerMenu::Audio),
            self.player_menu == Some(PlayerMenu::Audio),
            PlayerAction::OpenMenu(PlayerMenu::Audio),
        );
        let speed_label = format_speed(player.speed);
        let speed = player_text_button(
            self,
            cx,
            "player.speed",
            &format!("Playback speed {speed_label}"),
            &speed_label,
            self.player_menu == Some(PlayerMenu::Speed),
            self.player_menu == Some(PlayerMenu::Speed),
            PlayerAction::OpenMenu(PlayerMenu::Speed),
        );
        let settings = player_icon_button(
            self,
            cx,
            "player.settings",
            "Playback settings",
            LucideIcon::Settings2,
            PlayerButtonSize::Md,
            self.player_menu == Some(PlayerMenu::Settings),
            self.player_menu == Some(PlayerMenu::Settings),
            PlayerAction::OpenMenu(PlayerMenu::Settings),
        );
        let fullscreen = player_icon_button(
            self,
            cx,
            "player.fullscreen",
            if is_fullscreen {
                "Exit fullscreen"
            } else {
                "Enter fullscreen"
            },
            if is_fullscreen {
                LucideIcon::Minimize
            } else {
                LucideIcon::Maximize
            },
            PlayerButtonSize::Md,
            false,
            false,
            PlayerAction::ToggleFullscreen,
        );

        let back_10 = player_icon_button(
            self,
            cx,
            "player.back_10",
            "Seek backward 10 seconds",
            LucideIcon::RotateCcw,
            PlayerButtonSize::Md,
            false,
            false,
            PlayerAction::SeekBy(-10.0),
        );
        let forward_10 = player_icon_button(
            self,
            cx,
            "player.forward_10",
            "Seek forward 10 seconds",
            LucideIcon::RotateCw,
            PlayerButtonSize::Md,
            false,
            false,
            PlayerAction::SeekBy(10.0),
        );
        let episode_context = self.episode_context_cached();
        let episode_action = |item: Option<crate::media::model::MediaItem>| {
            item.map(|item| PlayerAction::PlayEpisode {
                torrent_id: item.info_hash.clone(),
                file_index: item.video.torrent_file_index,
            })
        };
        let mut previous_episode = None;
        let mut next_episode = None;
        let mut episodes_trigger = None;
        if let Some(context) = &episode_context {
            previous_episode = Some(player_episode_button(
                self,
                cx,
                "player.previous_episode",
                "Previous episode",
                LucideIcon::SkipBack,
                episode_action(context.previous.clone()),
            ));
            next_episode = Some(player_episode_button(
                self,
                cx,
                "player.next_episode",
                "Next episode",
                LucideIcon::SkipForward,
                episode_action(context.next.clone()),
            ));
            episodes_trigger = Some(player_icon_button(
                self,
                cx,
                "player.episodes",
                "Episodes",
                LucideIcon::ListVideo,
                PlayerButtonSize::Md,
                self.player_menu == Some(PlayerMenu::Episodes),
                self.player_menu == Some(PlayerMenu::Episodes),
                PlayerAction::OpenMenu(PlayerMenu::Episodes),
            ));
        }
        let play = player_play_button(self, cx, player);
        let muted = player.muted || player.volume <= 0.05;
        let volume_icon = if muted {
            LucideIcon::VolumeX
        } else if player.volume < 50.0 {
            LucideIcon::Volume1
        } else {
            LucideIcon::Volume2
        };
        let mute = player_icon_button(
            self,
            cx,
            "player.mute",
            if player.muted { "Unmute" } else { "Mute" },
            volume_icon,
            PlayerButtonSize::Md,
            false,
            false,
            PlayerAction::ToggleMute,
        );
        let time_label = div()
            .id("player.time")
            .role(gpui::Role::Status)
            .aria_label(format!(
                "Position {} of {}",
                format_time(player.position),
                format_time(player.duration)
            ))
            .accessibility_id("player.time")
            .debug_selector(|| "player.time".to_string())
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(12.5))
            .font_family(theme::FONT_MONO)
            .text_color(rgb(theme::player_text()))
            .child(format_time(player.position))
            .child(
                div()
                    .text_color(rgb(theme::player_text_muted()))
                    .child(format!("/ {}", format_time(player.duration))),
            );

        // At the end of a video the ±10s steps have nothing left to seek, so the
        // transport keeps only what works: previous / replay / next.
        let seeking_makes_sense = player.status != PlaybackStatus::Ended;
        let mut left = div().flex().items_center().gap(px(4.0));
        if let Some(previous) = previous_episode {
            left = left.child(previous);
        }
        if seeking_makes_sense {
            left = left.child(back_10);
        }
        left = left.child(play);
        if seeking_makes_sense {
            left = left.child(forward_10);
        }
        if let Some(next) = next_episode {
            left = left.child(next);
        }
        // Transport stays alone in the leading group; volume belongs to the
        // trailing group with the other playback settings. A small spacer
        // keeps the volume slider from crowding the subtitle button.
        let mut volume_group = div().flex().items_center().gap(px(2.0)).child(mute);
        if !compact {
            volume_group = volume_group.child(self.render_volume_slider(player, cx));
        }
        let mut right = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .child(volume_group)
            .child(div().flex_none().w(px(8.0)));
        if let Some(episodes) = episodes_trigger {
            right = right.child(episodes);
        }
        right = right.child(subtitles);
        if !player.audio_tracks.is_empty() {
            right = right.child(audio);
        }
        right = right.child(speed).child(settings).child(fullscreen);

        div()
            .id("player.bottom_overlay")
            .role(gpui::Role::Group)
            .aria_label("Player controls")
            .accessibility_id("player.bottom_overlay")
            .debug_selector(|| "player.bottom_overlay".to_string())
            .occlude()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .pt(px(112.0))
            .pb(px(18.0))
            .px(px(if compact { 14.0 } else { 22.0 }))
            .bg(linear_gradient_bottom())
            .opacity(opacity)
            .on_hover(cx.listener(|view, hovered: &bool, _window, cx| {
                view.set_player_pointer_over_controls(*hovered, cx);
            }))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(self.render_seek_slider(player, cx))
            .child(
                // Three groups: transport (leading), time (centre, fixed so a
                // changing value never shifts the controls), volume and
                // settings (trailing).
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .w_full()
                    .child(div().flex().items_center().flex_1().min_w_0().child(left))
                    .child(div().flex_none().child(time_label))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .flex_1()
                            .min_w_0()
                            .child(right),
                    ),
            )
            .into_any_element()
    }
}

fn linear_gradient_bottom() -> gpui::Background {
    gpui::linear_gradient(
        0.0,
        gpui::linear_color_stop(rgba(theme::media_scrim(0xFF)), 0.0),
        gpui::linear_color_stop(rgba(theme::media_scrim(0x00)), 1.0),
    )
}

/// Reusable accessible menu item/action row rendered inside player popovers.
#[allow(clippy::too_many_arguments)]
pub(crate) fn player_menu_item(
    view: &mut AppView,
    cx: &mut Context<AppView>,
    focus_key: &str,
    tab_index: isize,
    id: &str,
    label: &str,
    description: Option<String>,
    leading_icon: Option<LucideIcon>,
    selected: bool,
    disabled: bool,
    trailing: Option<String>,
    action: PlayerAction,
    close_on_activate: bool,
) -> Stateful<Div> {
    let focus = view.player_focus_handle(cx, focus_key, tab_index);
    let debug_id = id.to_string();
    let accessibility_id = id.to_string();
    let aria = match &description {
        Some(description) => format!("{label}. {description}"),
        None => label.to_string(),
    };
    let click_action = action.clone();
    let key_action = action;
    let activate_click = cx.listener(move |view, _, window, cx| {
        if disabled {
            return;
        }
        view.perform_player_action(click_action.clone(), window, cx);
        if close_on_activate {
            view.close_player_menu(window, cx);
        }
    });
    let activate_key = cx.listener(move |view, _: &crate::app::ActivateControl, window, cx| {
        if disabled {
            return;
        }
        view.perform_player_action(key_action.clone(), window, cx);
        if close_on_activate {
            view.close_player_menu(window, cx);
        }
        cx.stop_propagation();
    });
    div()
        .id(id.to_string())
        .role(gpui::Role::MenuItem)
        .aria_label(aria)
        .aria_selected(selected)
        .aria_disabled(disabled)
        .accessibility_id(accessibility_id)
        .debug_selector(move || debug_id.clone())
        .track_focus(&focus)
        .key_context("PlayerControl")
        .flex()
        .items_center()
        .gap(px(10.0))
        .w_full()
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(rgba(0x00000000))
        .bg(if selected {
            rgba(theme::player_selected())
        } else {
            rgba(0x00000000)
        })
        .cursor_pointer()
        .opacity(if disabled { 0.42 } else { 1.0 })
        .hover(|style| style.bg(rgba(theme::player_hover())))
        .focus_visible(|style| {
            style
                .border_color(rgb(theme::player_focus()))
                .bg(rgba(theme::player_hover()))
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(16.0))
                .flex_none()
                .when(selected, |el| {
                    el.child(
                        icon(LucideIcon::Check)
                            .size(px(16.0))
                            .text_color(rgb(theme::player_progress_fill())),
                    )
                })
                .when(!selected, |el| {
                    el.when_some(leading_icon, |el, icon_kind| {
                        el.child(
                            icon(icon_kind)
                                .size(px(16.0))
                                .text_color(rgb(theme::player_text_muted())),
                        )
                    })
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::player_text()))
                        .truncate()
                        .child(label.to_string()),
                )
                .when_some(description, |el, description| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(theme::player_text_muted()))
                            .truncate()
                            .child(description),
                    )
                }),
        )
        .when_some(trailing, |el, trailing| {
            el.child(
                div()
                    .flex_none()
                    .text_size(px(11.0))
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::player_text_muted()))
                    .child(trailing),
            )
        })
        .on_click(activate_click)
        .on_action(activate_key)
}

/// Compact text option used in the Settings speed row.
#[allow(clippy::too_many_arguments)]
pub(crate) fn player_menu_option_button(
    view: &mut AppView,
    cx: &mut Context<AppView>,
    focus_key: &str,
    tab_index: isize,
    id: &str,
    label: &str,
    selected: bool,
    action: PlayerAction,
    close_on_activate: bool,
) -> Stateful<Div> {
    let focus = view.player_focus_handle(cx, focus_key, tab_index);
    let debug_id = id.to_string();
    let accessibility_id = id.to_string();
    let click_action = action.clone();
    let key_action = action;
    div()
        .id(id.to_string())
        .role(gpui::Role::Button)
        .aria_label(label.to_string())
        .aria_selected(selected)
        .accessibility_id(accessibility_id)
        .debug_selector(move || debug_id.clone())
        .track_focus(&focus)
        .key_context("PlayerControl")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(30.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(if selected {
            rgba(theme::with_alpha(theme::player_accent(), 0x59))
        } else {
            rgba(theme::player_border())
        })
        .bg(if selected {
            rgba(theme::player_selected())
        } else {
            rgba(0x00000000)
        })
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if selected {
            rgb(theme::player_progress_fill())
        } else {
            rgb(theme::player_text())
        })
        .cursor_pointer()
        .hover(|style| style.bg(rgba(theme::player_hover())))
        .focus_visible(|style| style.border_color(rgb(theme::player_focus())))
        .child(label.to_string())
        .on_click(cx.listener(move |view, _, window, cx| {
            view.perform_player_action(click_action.clone(), window, cx);
            if close_on_activate {
                view.close_player_menu(window, cx);
            }
        }))
        .on_action(
            cx.listener(move |view, _: &crate::app::ActivateControl, window, cx| {
                view.perform_player_action(key_action.clone(), window, cx);
                if close_on_activate {
                    view.close_player_menu(window, cx);
                }
                cx.stop_propagation();
            }),
        )
}

/// Compact icon button inside a menu (stepper controls).
#[allow(clippy::too_many_arguments)]
pub(crate) fn player_menu_icon_button(
    view: &mut AppView,
    cx: &mut Context<AppView>,
    focus_key: &str,
    tab_index: isize,
    id: &str,
    label: &str,
    icon_kind: LucideIcon,
    action: PlayerAction,
) -> Stateful<Div> {
    let focus = view.player_focus_handle(cx, focus_key, tab_index);
    let debug_id = id.to_string();
    let accessibility_id = id.to_string();
    let click_action = action.clone();
    let key_action = action;
    div()
        .id(id.to_string())
        .role(gpui::Role::Button)
        .aria_label(label.to_string())
        .accessibility_id(accessibility_id)
        .debug_selector(move || debug_id.clone())
        .track_focus(&focus)
        .key_context("PlayerControl")
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(rgba(theme::player_border()))
        .bg(rgb(theme::player_elevated()))
        .cursor_pointer()
        .hover(|style| style.bg(rgba(theme::player_hover())))
        .focus_visible(|style| style.border_color(rgb(theme::player_focus())))
        .child(
            icon(icon_kind)
                .size(px(16.0))
                .text_color(rgb(theme::player_text())),
        )
        .on_click(cx.listener(move |view, _, window, cx| {
            view.perform_player_action(click_action.clone(), window, cx);
        }))
        .on_action(
            cx.listener(move |view, _: &crate::app::ActivateControl, window, cx| {
                view.perform_player_action(key_action.clone(), window, cx);
                cx.stop_propagation();
            }),
        )
}

pub(crate) fn menu_section_label(text: &str) -> Div {
    div()
        .px(px(10.0))
        .pt(px(8.0))
        .pb(px(4.0))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::player_text_muted()))
        .child(text.to_string())
}

pub(crate) fn menu_separator() -> Div {
    div()
        .my(px(6.0))
        .h(px(1.0))
        .w_full()
        .bg(rgba(theme::player_border()))
}
