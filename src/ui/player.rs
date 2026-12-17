use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{PlaybackStatus, format_time};
use crate::ui::widgets::{accessible_progress_bar, button, primary_button};
use gpui::{AnyElement, Context, ObjectFit, Window, div, img, prelude::*, px, rgb};

use crate::ui::layout;
use crate::ui::theme;
impl AppView {
    pub(crate) fn render_player(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.focus_handle.is_focused(window) {
            self.focus_handle.focus(window, cx);
        }
        let player = self.coordinator.state().player.clone();
        let fraction = if player.duration > 0.0 {
            (player.position / player.duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let is_playing = player.status == PlaybackStatus::Playing;
        let status_text = match player.status {
            PlaybackStatus::Buffering => "Buffering — waiting for torrent pieces...".to_string(),
            PlaybackStatus::Opening => "Opening media...".to_string(),
            PlaybackStatus::Seeking => "Seeking...".to_string(),
            PlaybackStatus::Failed => format!(
                "Playback failed: {}",
                player
                    .error
                    .clone()
                    .unwrap_or_else(|| "unknown error".into())
            ),
            other => other.label().to_string(),
        };
        let source = player
            .source_label
            .clone()
            .unwrap_or_else(|| "No media loaded".to_string());
        let can_controls = player.status != PlaybackStatus::Idle;
        let is_fullscreen = window.is_fullscreen();
        let software_frame = self.coordinator.player().software_frame();
        let has_software_frame = software_frame.is_some();

        let mut root = div()
            .id("player.screen")
            .role(gpui::Role::Group)
            .aria_label("Player")
            .accessibility_id("player.screen")
            .debug_selector(|| "player.screen".to_string())
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x000000))
            // Video surface area. libmpv renders into the host window.
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgb(0x000000))
                    .when_some(software_frame, |el, frame| {
                        el.child(img(frame).size_full().object_fit(ObjectFit::Contain))
                    })
                    .when(!has_software_frame, |el| {
                        el.child(div().text_color(rgb(theme::TEXT_MUTED)).child(
                            if player.status == PlaybackStatus::Idle {
                                "No video loaded — open a local file or play a torrent".to_string()
                            } else {
                                String::new()
                            },
                        ))
                    }),
            );
        if self.player_controls.is_visible() {
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap_2()
                    .h(px(layout::PLAYER_CONTROLS_HEIGHT))
                    .p_3()
                    .bg(rgb(theme::BG))
                    .border_t_1()
                    .border_color(rgb(theme::ELEVATED))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_sm()
                            .child(div().text_color(rgb(theme::TEXT)).child(source))
                            .child(
                                div()
                                    .id("player.status")
                                    .role(gpui::Role::Status)
                                    .aria_label(status_text.clone())
                                    .accessibility_id("player.status")
                                    .text_color(if player.status == PlaybackStatus::Failed {
                                        rgb(theme::DANGER_TEXT)
                                    } else {
                                        rgb(theme::TEXT_MUTED)
                                    })
                                    .child(status_text),
                            ),
                    )
                    .child(accessible_progress_bar(
                        "player.seek_bar",
                        "Playback position",
                        fraction,
                        player.position,
                        player.duration,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(button("player.back_10", "-10s").on_click(cx.listener(
                                        |view, _, _, cx| {
                                            view.handle_command(
                                                Command::PlaybackSeekBy { delta: -10.0 },
                                                cx,
                                            );
                                        },
                                    )))
                                    .child(
                                        primary_button(
                                            "player.play_pause",
                                            if is_playing { "Pause" } else { "Play" },
                                        )
                                        .on_click(
                                            cx.listener(|view, _, _, cx| {
                                                view.handle_command(Command::PlaybackToggle, cx);
                                            }),
                                        ),
                                    )
                                    .child(button("player.forward_10", "+10s").on_click(
                                        cx.listener(|view, _, _, cx| {
                                            view.handle_command(
                                                Command::PlaybackSeekBy { delta: 10.0 },
                                                cx,
                                            );
                                        }),
                                    ))
                                    .child(button("player.stop", "Stop").on_click(cx.listener(
                                        |view, _, _, cx| {
                                            view.handle_command(Command::StopPlayback, cx);
                                        },
                                    ))),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_family(theme::FONT_MONO)
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(format!(
                                        "{} / {}  •  vol {:.0}%{}",
                                        format_time(player.position),
                                        format_time(player.duration),
                                        player.volume,
                                        if player.muted { " (muted)" } else { "" }
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(button("player.mute", "Mute").on_click(cx.listener(
                                        |view, _, _, cx| {
                                            view.handle_command(Command::ToggleMute, cx);
                                        },
                                    )))
                                    .child(button("player.volume_down", "Vol-").on_click(
                                        cx.listener(|view, _, _, cx| {
                                            view.handle_command(
                                                Command::AdjustVolume { delta: -5.0 },
                                                cx,
                                            );
                                        }),
                                    ))
                                    .child(button("player.volume_up", "Vol+").on_click(
                                        cx.listener(|view, _, _, cx| {
                                            view.handle_command(
                                                Command::AdjustVolume { delta: 5.0 },
                                                cx,
                                            );
                                        }),
                                    ))
                                    .child(
                                        button(
                                            "player.fullscreen",
                                            if is_fullscreen {
                                                "Leave Fullscreen"
                                            } else {
                                                "Fullscreen"
                                            },
                                        )
                                        .on_click(
                                            cx.listener(|view, _, window, cx| {
                                                window.toggle_fullscreen();
                                                view.is_fullscreen = window.is_fullscreen();
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    .when(!can_controls, |el| el.opacity(0.6)),
            );
        }
        root.into_any_element()
    }
}
