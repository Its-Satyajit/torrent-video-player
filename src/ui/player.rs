use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{PlaybackStatus, TorrentStatus, format_bytes, format_time};
use crate::ui::widgets::{accessible_progress_bar, button, chip, primary_button};
use gpui::{AnyElement, Context, ObjectFit, Window, div, img, prelude::*, px, rgb};

use crate::ui::layout;
use crate::ui::theme;

/// Selectable playback speeds cycled by the speed control.
const SPEED_STEPS: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

fn next_speed(current: f64) -> f64 {
    SPEED_STEPS
        .iter()
        .copied()
        .find(|step| *step > current + 0.001)
        .unwrap_or(0.5)
}

fn format_speed(speed: f64) -> String {
    if (speed - speed.round()).abs() < 0.001 {
        format!("{:.0}x", speed)
    } else {
        format!("{speed}x")
    }
}

/// Centred state label for the video surface.
///
/// Only used where GPUI owns the video pixels (the Wayland software render
/// path). On X11 libmpv draws into its own child surface, which sits above the
/// GPUI window, so the same states are shown in the control panel instead.
fn overlay_label(status: PlaybackStatus) -> Option<&'static str> {
    match status {
        PlaybackStatus::Opening => Some("Opening video…"),
        PlaybackStatus::Buffering => Some("Buffering…"),
        PlaybackStatus::Seeking => Some("Seeking…"),
        PlaybackStatus::Ended => Some("Playback finished"),
        _ => None,
    }
}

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
        let (status_text, status_color) = match player.status {
            PlaybackStatus::Buffering => ("Buffering...".to_string(), theme::ACCENT),
            PlaybackStatus::Opening => ("Opening...".to_string(), theme::ACCENT),
            PlaybackStatus::Seeking => ("Seeking...".to_string(), theme::ACCENT),
            PlaybackStatus::Failed => (
                format!(
                    "Playback failed: {}",
                    player
                        .error
                        .clone()
                        .unwrap_or_else(|| "unknown error".into())
                ),
                theme::DANGER_TEXT,
            ),
            PlaybackStatus::Playing => ("Playing".to_string(), theme::TEXT_MUTED),
            PlaybackStatus::Paused => ("Paused".to_string(), theme::TEXT_MUTED),
            PlaybackStatus::Ended => ("Finished".to_string(), theme::TEXT_MUTED),
            PlaybackStatus::Idle => ("No media loaded".to_string(), theme::TEXT_MUTED),
        };
        let source = player
            .source_label
            .clone()
            .unwrap_or_else(|| "No media loaded".to_string());
        let can_controls = player.status != PlaybackStatus::Idle;
        let is_fullscreen = window.is_fullscreen();
        let software_frame = self.coordinator.player().software_frame();
        let has_software_frame = software_frame.is_some();
        let software_path = self.coordinator.player().has_software_renderer();
        // Presentational: the control panel already exposes the playback state
        // to assistive tech, so the overlay stays out of the accessibility tree.
        let overlay = if software_path {
            overlay_label(player.status).map(|label| {
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .px_4()
                            .py_2()
                            .rounded(px(theme::RADIUS_LG))
                            .bg(gpui::rgba(0x0B0E14CC))
                            .border_1()
                            .border_color(rgb(theme::ELEVATED))
                            .text_sm()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(rgb(theme::TEXT))
                            .child(label),
                    )
                    .into_any_element()
            })
        } else {
            None
        };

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
                    .relative()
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
                                "No video loaded yet".to_string()
                            } else {
                                String::new()
                            },
                        ))
                    })
                    .when_some(overlay, |el, overlay| el.child(overlay)),
            );
        let embedded_subtitles: Vec<_> = player
            .subtitle_tracks
            .iter()
            .filter(|track| !track.external)
            .cloned()
            .collect();
        let external_tracks: Vec<_> = player
            .subtitle_tracks
            .iter()
            .filter(|track| track.external)
            .cloned()
            .collect();
        let has_audio_choice = player.audio_tracks.len() > 1;
        let has_subtitles = !embedded_subtitles.is_empty() || !external_tracks.is_empty();
        let has_subtitle_assets = !player.available_subtitles.is_empty();
        let has_tracks_row = has_audio_choice || has_subtitles;
        let has_timing_row = has_subtitles || has_subtitle_assets;
        let streaming_torrent = player
            .torrent_id
            .as_ref()
            .and_then(|id| self.coordinator.state().torrent(id))
            .cloned();
        let torrent_progress = streaming_torrent.as_ref().and_then(|torrent| {
            if torrent.status == TorrentStatus::Completed {
                return None;
            }
            if torrent.stats.total_bytes == 0 {
                return None;
            }
            Some(
                (torrent.stats.progress_fraction() * 100.0)
                    .round()
                    .clamp(0.0, 100.0) as u32,
            )
        });
        let panel_rows = layout::PlayerPanelRows {
            tracks: has_tracks_row,
            files: has_subtitle_assets,
            timing: has_timing_row,
            info: self.player_info_open,
        };
        if self.player_controls.is_visible() {
            let panel_height = layout::player_panel_height(panel_rows);

            // --- Row 1: source and status -----------------------------------------
            let mut panel = div()
                .id("player.controls")
                .role(gpui::Role::Group)
                .aria_label("Player controls")
                .accessibility_id("player.controls")
                .debug_selector(|| "player.controls".to_string())
                .flex()
                .flex_col()
                .gap_2()
                .h(px(panel_height))
                .overflow_hidden()
                .p_3()
                .bg(rgb(theme::BG))
                .border_t_1()
                .border_color(rgb(theme::ELEVATED))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .text_sm()
                        .child(div().text_color(rgb(theme::TEXT)).truncate().child(source))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .id("player.status")
                                        .role(gpui::Role::Status)
                                        .aria_label(status_text.clone())
                                        .accessibility_id("player.status")
                                        .text_color(rgb(status_color))
                                        .child(status_text),
                                )
                                .when_some(torrent_progress, |el, percent| {
                                    el.child(
                                        div()
                                            .id("player.torrent_progress")
                                            .role(gpui::Role::Status)
                                            .aria_label(format!(
                                                "Torrent download progress {percent} percent"
                                            ))
                                            .accessibility_id("player.torrent_progress")
                                            .debug_selector(|| {
                                                "player.torrent_progress".to_string()
                                            })
                                            .px_2()
                                            .py_0p5()
                                            .rounded_full()
                                            .bg(rgb(theme::ELEVATED))
                                            .text_xs()
                                            .font_family(theme::FONT_MONO)
                                            .text_color(rgb(theme::TEXT_MUTED))
                                            .child(format!("Torrent {percent}%")),
                                    )
                                }),
                        ),
                )
                // --- Row 2: seek bar and time -------------------------------------
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().flex_1().min_w_0().child(accessible_progress_bar(
                            "player.seek_bar",
                            "Playback position",
                            fraction,
                            player.position,
                            player.duration,
                        )))
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::FONT_MONO)
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(format!(
                                    "{} / {}",
                                    format_time(player.position),
                                    format_time(player.duration)
                                )),
                        ),
                )
                // --- Row 3: transport and utility controls -------------------------
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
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
                                        if is_playing {
                                            "Pause"
                                        } else if player.status == PlaybackStatus::Ended {
                                            "Replay"
                                        } else {
                                            "Play"
                                        },
                                    )
                                    .on_click(cx.listener(
                                        |view, _, _, cx| {
                                            view.handle_command(Command::PlaybackToggle, cx);
                                        },
                                    )),
                                )
                                .child(button("player.forward_10", "+10s").on_click(cx.listener(
                                    |view, _, _, cx| {
                                        view.handle_command(
                                            Command::PlaybackSeekBy { delta: 10.0 },
                                            cx,
                                        );
                                    },
                                )))
                                .child(button("player.stop", "Stop").on_click(cx.listener(
                                    |view, _, _, cx| {
                                        view.handle_command(Command::StopPlayback, cx);
                                    },
                                ))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(button("player.speed", format_speed(player.speed)).on_click(
                                    cx.listener(|view, _, _, cx| {
                                        let current = view.coordinator.state().player.speed;
                                        view.handle_command(
                                            Command::SetPlaybackSpeed {
                                                speed: next_speed(current),
                                            },
                                            cx,
                                        );
                                    }),
                                ))
                                // Volume reads left to right: quieter, level,
                                // louder, mute.
                                .child(button("player.volume_down", "-5").on_click(cx.listener(
                                    |view, _, _, cx| {
                                        view.handle_command(
                                            Command::AdjustVolume { delta: -5.0 },
                                            cx,
                                        );
                                    },
                                )))
                                .child(
                                    div()
                                        .w(px(48.0))
                                        .text_center()
                                        .text_sm()
                                        .font_family(theme::FONT_MONO)
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .child(if player.muted {
                                            "muted".to_string()
                                        } else {
                                            format!("{:.0}%", player.volume)
                                        }),
                                )
                                .child(button("player.volume_up", "+5").on_click(cx.listener(
                                    |view, _, _, cx| {
                                        view.handle_command(
                                            Command::AdjustVolume { delta: 5.0 },
                                            cx,
                                        );
                                    },
                                )))
                                .child(
                                    button(
                                        "player.mute",
                                        if player.muted { "Unmute" } else { "Mute" },
                                    )
                                    .on_click(cx.listener(
                                        |view, _, _, cx| {
                                            view.handle_command(Command::ToggleMute, cx);
                                        },
                                    )),
                                )
                                .child(
                                    button(
                                        "player.info",
                                        if self.player_info_open {
                                            "Hide info"
                                        } else {
                                            "Info"
                                        },
                                    )
                                    .on_click(cx.listener(
                                        |view, _, _, cx| {
                                            view.player_info_open = !view.player_info_open;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    button(
                                        "player.fullscreen",
                                        if is_fullscreen {
                                            "Leave Fullscreen"
                                        } else {
                                            "Fullscreen"
                                        },
                                    )
                                    .on_click(cx.listener(
                                        |view, _, window, cx| {
                                            window.toggle_fullscreen();
                                            view.is_fullscreen = window.is_fullscreen();
                                            cx.notify();
                                        },
                                    )),
                                ),
                        ),
                );

            // --- Row 4: audio, embedded subtitle tracks and external subtitles ---
            if has_tracks_row {
                let mut tracks_row = div()
                    .id("player.tracks_row")
                    .flex()
                    .flex_nowrap()
                    .items_center()
                    .gap_2()
                    .h(px(33.0))
                    .overflow_x_scroll();
                if has_audio_choice {
                    tracks_row = tracks_row.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Audio"),
                    );
                    for track in &player.audio_tracks {
                        let id = track.id;
                        tracks_row = tracks_row.child(
                            chip(
                                format!("player.audio.{}", track.id),
                                track.title.clone(),
                                track.selected,
                            )
                            .flex_none()
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.handle_command(
                                        Command::SelectAudioTrack { track_id: id },
                                        cx,
                                    );
                                },
                            )),
                        );
                    }
                }
                if has_subtitles {
                    let any_selected = player.subtitle_tracks.iter().any(|t| t.selected);
                    tracks_row = tracks_row.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Subtitles"),
                    );
                    tracks_row = tracks_row.child(
                        chip("player.subtitle.off", "Off", !any_selected)
                            .flex_none()
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.handle_command(
                                    Command::SelectSubtitleTrack { track_id: None },
                                    cx,
                                );
                            })),
                    );
                    // Tracks embedded in the video container.
                    for track in &embedded_subtitles {
                        let id = track.id;
                        tracks_row = tracks_row.child(
                            chip(
                                format!("player.subtitle.{}", track.id),
                                track.title.clone(),
                                track.selected,
                            )
                            .flex_none()
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.handle_command(
                                        Command::SelectSubtitleTrack { track_id: Some(id) },
                                        cx,
                                    );
                                },
                            )),
                        );
                    }
                    // External subtitle files added to the player.
                    for track in &external_tracks {
                        let id = track.id;
                        tracks_row = tracks_row.child(
                            chip(
                                format!("player.subtitle.{}", track.id),
                                format!("File: {}", track.title),
                                track.selected,
                            )
                            .flex_none()
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.handle_command(
                                        Command::SelectSubtitleTrack { track_id: Some(id) },
                                        cx,
                                    );
                                },
                            )),
                        );
                    }
                }
                panel = panel.child(tracks_row);
            }

            // External subtitle files detected in the torrent (retrieved on demand).
            if has_subtitle_assets {
                let mut files_row = div()
                    .id("player.files_row")
                    .flex()
                    .flex_nowrap()
                    .items_center()
                    .gap_2()
                    .h(px(33.0))
                    .overflow_x_scroll()
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Subtitle files"),
                    );
                let torrent_id = player.torrent_id.clone().unwrap_or_default();
                for (index, subtitle) in player.available_subtitles.iter().enumerate() {
                    let subtitle_id = subtitle.id.clone();
                    let torrent_id = torrent_id.clone();
                    let label = match subtitle.status {
                        crate::core::state::SubtitleFetchStatus::Available => {
                            subtitle.label.clone()
                        }
                        crate::core::state::SubtitleFetchStatus::Fetching => {
                            format!("{} (fetching…)", subtitle.label)
                        }
                        crate::core::state::SubtitleFetchStatus::Ready => {
                            format!("{} ✓", subtitle.label)
                        }
                    };
                    let active = subtitle.preferred
                        && subtitle.status == crate::core::state::SubtitleFetchStatus::Ready;
                    files_row = files_row.child(
                        chip(format!("player.subfile.{index}"), label, active)
                            .flex_none()
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.handle_command(
                                    Command::PlaySubtitleAsset {
                                        torrent_id: torrent_id.clone(),
                                        subtitle_id: subtitle_id.clone(),
                                    },
                                    cx,
                                );
                            })),
                    );
                }
                panel = panel.child(files_row);
            }

            // Subtitle timing and appearance (mpv sub-delay / sub-font-size).
            if has_timing_row {
                let mut timing_row = div()
                    .id("player.timing_row")
                    .flex()
                    .flex_nowrap()
                    .items_center()
                    .gap_2()
                    .h(px(36.0))
                    .overflow_x_scroll()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Subtitle delay"),
                    );
                timing_row = timing_row
                    .child(
                        button("player.sub_delay_minus", "-0.5s").on_click(cx.listener(
                            |view, _, _, cx| {
                                view.handle_command(
                                    Command::AdjustSubtitleDelay { delta: -0.5 },
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        div()
                            .id("player.sub_delay_label")
                            .role(gpui::Role::Status)
                            .aria_label(format!(
                                "Subtitle delay {:.1} seconds",
                                player.subtitle_delay
                            ))
                            .accessibility_id("player.sub_delay_label")
                            .debug_selector(|| "player.sub_delay_label".to_string())
                            .text_xs()
                            .text_color(rgb(theme::TEXT))
                            .child(format!("{:.1}s", player.subtitle_delay)),
                    )
                    .child(
                        button("player.sub_delay_plus", "+0.5s").on_click(cx.listener(
                            |view, _, _, cx| {
                                view.handle_command(
                                    Command::AdjustSubtitleDelay { delta: 0.5 },
                                    cx,
                                );
                            },
                        )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Size"),
                    )
                    .child(button("player.sub_size_down", "A-").on_click(cx.listener(
                        |view, _, _, cx| {
                            let size = view.coordinator.state().player.subtitle_font_size - 4.0;
                            view.handle_command(Command::SetSubtitleFontSize { size }, cx);
                        },
                    )))
                    .child(
                        div()
                            .id("player.sub_size_label")
                            .role(gpui::Role::Status)
                            .aria_label(format!("Subtitle size {:.0}", player.subtitle_font_size))
                            .accessibility_id("player.sub_size_label")
                            .debug_selector(|| "player.sub_size_label".to_string())
                            .text_xs()
                            .text_color(rgb(theme::TEXT))
                            .child(format!("{:.0}", player.subtitle_font_size)),
                    )
                    .child(button("player.sub_size_up", "A+").on_click(cx.listener(
                        |view, _, _, cx| {
                            let size = view.coordinator.state().player.subtitle_font_size + 4.0;
                            view.handle_command(Command::SetSubtitleFontSize { size }, cx);
                        },
                    )));
                panel = panel.child(timing_row);
            }

            // --- Optional technical info panel -------------------------------------
            if self.player_info_open {
                let torrent = player
                    .torrent_id
                    .as_ref()
                    .and_then(|id| self.coordinator.state().torrent(id))
                    .cloned();
                // Associated media item (classification, poster, subtitles) for
                // the video currently playing, shown unobtrusively in Info.
                let media_item = player.torrent_id.as_ref().zip(player.file_index).and_then(
                    |(torrent_id, file_index)| {
                        self.coordinator
                            .media_items()
                            .iter()
                            .find(|item| {
                                item.info_hash == *torrent_id
                                    && item.video.torrent_file_index == file_index
                            })
                            .cloned()
                    },
                );
                let mut info = div()
                    .id("player.info_panel")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .h(px(layout::PLAYER_INFO_HEIGHT - 8.0))
                    .overflow_y_scroll()
                    .pt_2()
                    .border_t_1()
                    .border_color(rgb(theme::ELEVATED))
                    .text_xs()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::TEXT_MUTED));
                if let Some(item) = media_item {
                    let poster: AnyElement = match item.poster() {
                        Some(path) if std::path::Path::new(path).is_file() => {
                            img(std::path::PathBuf::from(path))
                                .w(px(56.0))
                                .h(px(84.0))
                                .rounded(px(theme::RADIUS_SM))
                                .object_fit(gpui::ObjectFit::Cover)
                                .into_any_element()
                        }
                        _ => div()
                            .w(px(56.0))
                            .h(px(84.0))
                            .rounded(px(theme::RADIUS_SM))
                            .bg(rgb(theme::BG))
                            .into_any_element(),
                    };
                    let mut label = format!("{}  •  {}", item.title, item.category.label());
                    if item.is_uncertain() {
                        label.push_str(" (uncertain)");
                    }
                    if let Some(year) = item.year {
                        label.push_str(&format!("  •  {year}"));
                    }
                    if let Some(resolution) = &item.resolution {
                        label.push_str(&format!("  •  {resolution}"));
                    }
                    let subtitle_line = if item.subtitles.is_empty() {
                        "no external subtitles detected".to_string()
                    } else {
                        format!(
                            "{} subtitle file(s): {}",
                            item.subtitles.len(),
                            item.subtitles
                                .iter()
                                .map(|subtitle| subtitle.display_label())
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    };
                    info = info.child(
                        div()
                            .id("player.media_info")
                            .role(gpui::Role::Group)
                            .aria_label(label.clone())
                            .accessibility_id("player.media_info")
                            .debug_selector(|| "player.media_info".to_string())
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(poster)
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_family(theme::FONT_UI)
                                            .text_color(rgb(theme::TEXT))
                                            .child(label),
                                    )
                                    .child(subtitle_line),
                            ),
                    );
                }
                info = info.child(format!(
                    "position {:.1}s / {:.1}s  •  volume {:.0}%{}  •  speed {}",
                    player.position,
                    player.duration,
                    player.volume,
                    if player.muted { " (muted)" } else { "" },
                    format_speed(player.speed)
                ));
                if let Some(t) = torrent {
                    info = info
                        .child(format!(
                            "torrent {:?}  •  {}  •  {} / {}  •  ↓{}/s  ↑{}/s  •  {} peers",
                            t.name,
                            t.status.label(),
                            format_bytes(t.stats.progress_bytes),
                            format_bytes(t.stats.total_bytes.max(t.stats.progress_bytes)),
                            format_bytes(t.stats.download_bps),
                            format_bytes(t.stats.upload_bps),
                            t.stats.peers
                        ))
                        .child("Peer connections are direct: your IP address is visible to peers you connect to.");
                } else if let Some(path) = &player.local_path {
                    info = info.child(format!("local file {}", path.display()));
                }
                panel = panel.child(info);
            }

            if !can_controls {
                panel = panel.opacity(0.6);
            }
            root = root.child(panel);
        }
        root.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_only_covers_transient_and_end_states() {
        assert_eq!(overlay_label(PlaybackStatus::Buffering), Some("Buffering…"));
        assert_eq!(
            overlay_label(PlaybackStatus::Opening),
            Some("Opening video…")
        );
        assert_eq!(overlay_label(PlaybackStatus::Seeking), Some("Seeking…"));
        assert_eq!(
            overlay_label(PlaybackStatus::Ended),
            Some("Playback finished")
        );
        // Playing and paused video is the whole story; no overlay needed.
        assert_eq!(overlay_label(PlaybackStatus::Playing), None);
        assert_eq!(overlay_label(PlaybackStatus::Paused), None);
        assert_eq!(overlay_label(PlaybackStatus::Idle), None);
    }

    #[test]
    fn speed_cycle_and_label() {
        assert_eq!(next_speed(1.0), 1.25);
        assert_eq!(next_speed(2.0), 0.5);
        assert_eq!(next_speed(0.6), 0.75);
        assert_eq!(format_speed(1.0), "1x");
        assert_eq!(format_speed(0.5), "0.5x");
        assert_eq!(format_speed(1.25), "1.25x");
    }
}
