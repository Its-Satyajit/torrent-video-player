use crate::app::{
    AppView, LeaveFullscreen, SeekBackward, SeekForward, StopPlayback, ToggleFullscreen, TogglePlay,
    VolumeDown, VolumeUp,
};
use crate::core::commands::Command;
use crate::core::state::{format_time, PlaybackStatus};
use crate::ui::widgets::{button, card, primary_button, progress_bar};
use gpui::{AnyElement, Context, Window, div, prelude::*, px, rgb};

impl AppView {
    pub(crate) fn render_player(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
                player.error.clone().unwrap_or_else(|| "unknown error".into())
            ),
            other => other.label().to_string(),
        };
        let source = player
            .source_label
            .clone()
            .unwrap_or_else(|| "No media loaded".to_string());
        let can_controls = player.status != PlaybackStatus::Idle;
        let is_fullscreen = window.is_fullscreen();

        div()
            .id("player-screen")
            .key_context("Player")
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
                    .child(
                        div()
                            .text_color(rgb(0x9ca3af))
                            .child(if player.status == PlaybackStatus::Idle {
                                "No video loaded — open a local file or play a torrent".to_string()
                            } else {
                                String::new()
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .bg(rgb(0x111113))
                    .border_t_1()
                    .border_color(rgb(0x27272a))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_sm()
                            .child(div().text_color(rgb(0xe5e7eb)).child(source))
                            .child(
                                div()
                                    .text_color(if player.status == PlaybackStatus::Failed {
                                        rgb(0xf87171)
                                    } else {
                                        rgb(0x9ca3af)
                                    })
                                    .child(status_text),
                            ),
                    )
                    .child(progress_bar(fraction))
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
                                    .child(
                                        button("player-back-10", "-10s").on_click(cx.listener(
                                            |view, _, _, cx| {
                                                view.handle_command(
                                                    Command::PlaybackSeekBy { delta: -10.0 },
                                                    cx,
                                                );
                                            },
                                        )),
                                    )
                                    .child(
                                        primary_button(
                                            "player-play-pause",
                                            if is_playing { "Pause" } else { "Play" },
                                        )
                                        .on_click(cx.listener(|view, _, _, cx| {
                                            view.handle_command(Command::PlaybackToggle, cx);
                                        })),
                                    )
                                    .child(
                                        button("player-forward-10", "+10s").on_click(
                                            cx.listener(|view, _, _, cx| {
                                                view.handle_command(
                                                    Command::PlaybackSeekBy { delta: 10.0 },
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                                    .child(
                                        button("player-stop", "Stop").on_click(cx.listener(
                                            |view, _, _, cx| {
                                                view.handle_command(Command::StopPlayback, cx);
                                            },
                                        )),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x9ca3af))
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
                                    .child(
                                        button("player-mute", "Mute").on_click(cx.listener(
                                            |view, _, _, cx| {
                                                view.handle_command(Command::ToggleMute, cx);
                                            },
                                        )),
                                    )
                                    .child(
                                        button("player-vol-down", "Vol-").on_click(cx.listener(
                                            |view, _, _, cx| {
                                                view.handle_command(
                                                    Command::AdjustVolume { delta: -5.0 },
                                                    cx,
                                                );
                                            },
                                        )),
                                    )
                                    .child(
                                        button("player-vol-up", "Vol+").on_click(cx.listener(
                                            |view, _, _, cx| {
                                                view.handle_command(
                                                    Command::AdjustVolume { delta: 5.0 },
                                                    cx,
                                                );
                                            },
                                        )),
                                    )
                                    .child(
                                        button(
                                            "player-fullscreen",
                                            if is_fullscreen { "Leave Fullscreen" } else { "Fullscreen" },
                                        )
                                        .on_click(cx.listener(|view, _, window, cx| {
                                            window.toggle_fullscreen();
                                            view.is_fullscreen = window.is_fullscreen();
                                            cx.notify();
                                        })),
                                    ),
                            ),
                    )
                    .when(!can_controls, |el| el.opacity(0.6)),
            )
            .into_any_element()
    }
}
