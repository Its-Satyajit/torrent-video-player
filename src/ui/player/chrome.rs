//! Video canvas, top overlay, loading/error states and optional diagnostics.

use super::controls::{PlayerButtonSize, player_icon_button, player_text_button};
use super::{PlayerAction, format_speed};
use crate::app::AppView;
use crate::core::state::{PlaybackStatus, PlayerState, TorrentView, format_bytes, format_time};
use crate::media::model::MediaItem;
use crate::ui::{theme, widgets::icon};
use gpui::{
    AnyElement, Context, FontWeight, ObjectFit, Window, div, img, linear_color_stop,
    linear_gradient, prelude::*, px, relative, rgb, rgba,
};
use gpui_icons::LucideIcon;
use std::sync::Arc;
use std::time::Instant;

/// Transient/empty state label for the video canvas.
pub fn overlay_label(status: PlaybackStatus) -> Option<&'static str> {
    match status {
        PlaybackStatus::Opening => Some("Opening video…"),
        PlaybackStatus::Buffering => Some("Buffering…"),
        PlaybackStatus::Seeking => Some("Seeking…"),
        // `Ended` is covered by the end card (Replay / Up next).
        _ => None,
    }
}

fn peers_label(live: u32, known: u32) -> String {
    format!("Peers {live}/{known}")
}

fn rate_label(direction: &str, bytes_per_sec: u64) -> String {
    format!(
        "{direction} {}",
        crate::torrent::stats::format_rate(bytes_per_sec)
    )
}

fn top_gradient() -> gpui::Background {
    linear_gradient(
        180.0,
        linear_color_stop(rgba(theme::media_scrim(0xEB)), 0.0),
        linear_color_stop(rgba(theme::media_scrim(0x00)), 1.0),
    )
}

impl AppView {
    pub(crate) fn set_player_pointer_over_controls(&mut self, over: bool, cx: &mut Context<Self>) {
        let now = std::time::Instant::now();
        let mut changed = self.player_controls.set_pointer_over_controls(over, now);
        if over {
            changed |= self.player_controls.record_activity(now);
        }
        if changed {
            cx.notify();
        }
    }

    /// Card shown when playback finishes: replay, or start the next episode.
    /// The countdown text only appears once `tick_up_next` has armed it, so the
    /// card itself never flickers in and out while an episode ends.
    pub(crate) fn render_end_card(
        &mut self,
        title: &str,
        subtitle: &str,
        viewport_width: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let player = self.coordinator.state().player.clone();
        if player.status != PlaybackStatus::Ended {
            return None;
        }
        if self
            .up_next
            .as_ref()
            .is_some_and(|up_next| up_next.dismissed)
        {
            return None;
        }
        if self.player_menu.is_some() || self.player_diagnostics_open {
            // Menus and the diagnostics panel use the same corner.
            return None;
        }
        let compact = viewport_width < 720.0;
        let next = self
            .episode_context_cached()
            .and_then(|context| context.next.clone());
        let seconds = self
            .up_next
            .as_ref()
            .filter(|up_next| !up_next.dismissed)
            .map(|up_next| up_next.remaining_secs(Instant::now()));
        let heading = if next.is_some() {
            "Up next"
        } else {
            "Finished"
        };
        let label = match &next {
            Some(next) => next.episode_entry_label(),
            None => {
                if subtitle.is_empty() {
                    title.to_string()
                } else {
                    format!("{title} · {subtitle}")
                }
            }
        };

        let mut actions = div().flex().items_center().gap(px(6.0));
        if let Some(next) = &next {
            actions = actions.child(player_text_button(
                self,
                cx,
                "player.end_card.play_next",
                &format!("Play {} now", next.episode_entry_label()),
                "Play now",
                true,
                false,
                PlayerAction::PlayEpisode {
                    torrent_id: next.info_hash.clone(),
                    file_index: next.video.torrent_file_index,
                },
            ));
        }
        actions = actions.child(player_text_button(
            self,
            cx,
            "player.end_card.replay",
            "Replay from the beginning",
            "Replay",
            false,
            false,
            PlayerAction::ReplayPlayback,
        ));
        if seconds.is_some() {
            actions = actions.child(player_text_button(
                self,
                cx,
                "player.end_card.dismiss",
                "Keep the finished video on screen",
                "Dismiss",
                false,
                false,
                PlayerAction::DismissUpNext,
            ));
        }

        let mut card = div()
            .id("player.end_card")
            .role(gpui::Role::Group)
            .aria_label(match seconds {
                Some(seconds) => format!("{heading}: {label}, playing in {seconds} seconds"),
                None => format!("Playback finished: {label}"),
            })
            .accessibility_id("player.end_card")
            .debug_selector(|| "player.end_card".to_string())
            .occlude()
            .absolute()
            .bottom(px(if compact { 96.0 } else { 104.0 }))
            .right(px(22.0))
            .w(px(340.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .p(px(12.0))
            .rounded(px(16.0))
            .bg(rgb(theme::player_surface()))
            .border_1()
            .border_color(rgba(theme::player_border()))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::player_text_muted()))
                    .child(
                        icon(if next.is_some() {
                            LucideIcon::SkipForward
                        } else {
                            LucideIcon::CircleCheck
                        })
                        .size(px(14.0))
                        .text_color(rgb(theme::player_progress_fill())),
                    )
                    .child(heading),
            )
            .child(
                div()
                    .id("player.end_card.label")
                    .role(gpui::Role::Heading)
                    .aria_label(label.clone())
                    .accessibility_id("player.end_card.label")
                    .debug_selector(|| "player.end_card.label".to_string())
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::player_text()))
                    .child(label),
            );
        if let Some(seconds) = seconds {
            card = card.child(
                div()
                    .id("player.end_card.countdown")
                    .role(gpui::Role::Status)
                    .aria_label(format!("Playing in {seconds} seconds"))
                    .accessibility_id("player.end_card.countdown")
                    .debug_selector(|| "player.end_card.countdown".to_string())
                    .text_size(px(12.5))
                    .text_color(rgb(theme::player_text_muted()))
                    .child(format!("Playing in {seconds}s")),
            );
        }
        Some(card.child(actions).into_any_element())
    }

    pub(crate) fn render_video_canvas(
        &mut self,
        player: &PlayerState,
        media_item: Option<&MediaItem>,
        software_frame: Option<Arc<gpui::RenderImage>>,
        has_software_frame: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state_overlay = render_state_overlay(player, media_item, has_software_frame);
        let mut canvas = div()
            .id("player.video_canvas")
            .role(gpui::Role::Group)
            .aria_label("Video canvas")
            .accessibility_id("player.video_canvas")
            .debug_selector(|| "player.video_canvas".to_string())
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .bg(rgb(theme::player_bg()))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .on_click(cx.listener(|view, _, window, cx| {
                view.perform_player_action(PlayerAction::CanvasClick, window, cx);
            }));
        if let Some(frame) = software_frame {
            canvas = canvas.child(
                img(frame)
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
            );
        }
        if let Some(overlay) = state_overlay {
            canvas = canvas.child(overlay);
        }
        canvas.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_top_overlay(
        &mut self,
        _player: &PlayerState,
        title: &str,
        subtitle: &str,
        accessible_title: &str,
        torrent_badge: Option<super::PlayerTorrentBadge>,
        opacity: f32,
        _is_fullscreen: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let back = player_icon_button(
            self,
            cx,
            "player.back",
            "Back (keeps your place)",
            LucideIcon::ChevronLeft,
            PlayerButtonSize::Lg,
            false,
            false,
            PlayerAction::Back,
        );
        let shortcuts = player_icon_button(
            self,
            cx,
            "player.shortcuts",
            "Keyboard shortcuts",
            LucideIcon::Keyboard,
            PlayerButtonSize::Lg,
            self.player_menu == Some(super::PlayerMenu::Shortcuts),
            self.player_menu == Some(super::PlayerMenu::Shortcuts),
            PlayerAction::OpenMenu(super::PlayerMenu::Shortcuts),
        );
        let hide_controls = player_icon_button(
            self,
            cx,
            "player.hide_controls",
            "Hide player controls",
            LucideIcon::EyeOff,
            PlayerButtonSize::Lg,
            false,
            false,
            PlayerAction::HideControls,
        );
        let more = player_icon_button(
            self,
            cx,
            "player.more",
            "More options",
            LucideIcon::Ellipsis,
            PlayerButtonSize::Lg,
            self.player_menu == Some(super::PlayerMenu::More),
            false,
            PlayerAction::More,
        );
        let mut meta = div().flex().items_center().gap(px(8.0));
        if !subtitle.is_empty() {
            meta = meta.child(
                div()
                    .text_color(rgb(theme::player_text_muted()))
                    .text_size(px(12.5))
                    .child(subtitle.to_string()),
            );
        }
        if let Some(percent) = torrent_badge.and_then(|badge| badge.progress) {
            meta = meta.child(
                div()
                    .id("player.torrent_progress")
                    .role(gpui::Role::Status)
                    .aria_label(format!("Torrent download progress {percent} percent"))
                    .accessibility_id("player.torrent_progress")
                    .debug_selector(|| "player.torrent_progress".to_string())
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .px(px(8.0))
                    .py(px(2.0))
                    .rounded_full()
                    .bg(rgba(theme::player_alpha(0x14)))
                    .text_size(px(11.0))
                    .text_color(rgb(theme::player_text_muted()))
                    .child(
                        icon(LucideIcon::Download)
                            .size(px(11.0))
                            .text_color(rgb(theme::player_progress_fill())),
                    )
                    .child(format!("Streaming {percent}%")),
            );
        }
        if let Some(badge) = torrent_badge {
            // Connections plus live transfer rates, in the same pill style as
            // the streaming badge above.
            meta = meta.child(
                div()
                    .id("player.torrent_network")
                    .role(gpui::Role::Status)
                    .aria_label(badge.aria_label())
                    .accessibility_id("player.torrent_network")
                    .debug_selector(|| "player.torrent_network".to_string())
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(8.0))
                    .py(px(2.0))
                    .rounded_full()
                    .bg(rgba(theme::player_alpha(0x14)))
                    .text_size(px(11.0))
                    .text_color(rgb(theme::player_text_muted()))
                    .child(
                        icon(LucideIcon::Users)
                            .size(px(11.0))
                            .text_color(rgb(theme::player_text_muted())),
                    )
                    .child(peers_label(badge.peers_live, badge.peers_known))
                    .child(
                        icon(LucideIcon::ArrowDown)
                            .size(px(11.0))
                            .text_color(rgb(theme::MEDIA_SUCCESS)),
                    )
                    .child(rate_label("Down", badge.download_bps))
                    .child(
                        icon(LucideIcon::ArrowUp)
                            .size(px(11.0))
                            .text_color(rgb(theme::player_progress_fill())),
                    )
                    .child(rate_label("Up", badge.upload_bps)),
            );
        }
        let title_block = div()
            .id("player.title")
            .role(gpui::Role::Group)
            .aria_label(accessible_title.to_string())
            .accessibility_id("player.title")
            .debug_selector(|| "player.title".to_string())
            .flex()
            .flex_col()
            .gap(px(3.0))
            .min_w_0()
            .max_w(px(660.0))
            .child(
                div()
                    .text_color(rgb(theme::player_text()))
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(title.to_string()),
            )
            .when(!subtitle.is_empty() || torrent_badge.is_some(), |el| {
                el.child(meta)
            });

        let row = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(back)
            .child(title_block)
            .child(div().flex_1())
            .child(shortcuts)
            .child(hide_controls)
            .child(more);

        div()
            .id("player.top_overlay")
            .role(gpui::Role::Group)
            .aria_label("Player header")
            .accessibility_id("player.top_overlay")
            .debug_selector(|| "player.top_overlay".to_string())
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .pt(px(18.0))
            .pb(px(34.0))
            .px(px(20.0))
            .bg(top_gradient())
            .opacity(opacity)
            .on_hover(cx.listener(|view, hovered: &bool, _window, cx| {
                view.set_player_pointer_over_controls(*hovered, cx);
            }))
            .child(row)
            .into_any_element()
    }

    pub(crate) fn render_diagnostics(
        &mut self,
        player: &PlayerState,
        media_item: Option<&MediaItem>,
        torrent: Option<&TorrentView>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let close = player_icon_button(
            self,
            cx,
            "player.diagnostics.close",
            "Close diagnostics",
            LucideIcon::X,
            PlayerButtonSize::Sm,
            false,
            false,
            PlayerAction::CloseDiagnostics,
        );
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .text_size(px(12.0))
            .font_family(theme::FONT_MONO)
            .text_color(rgb(theme::player_text_muted()));
        if let Some(item) = media_item {
            let mut meta = format!("{}  ·  {}", item.title, item.category.label());
            if let Some(episode) = item.episode_label() {
                meta.push_str(&format!("  ·  {episode}"));
            }
            if let Some(year) = item.year {
                meta.push_str(&format!("  ·  {year}"));
            }
            if let Some(resolution) = &item.resolution {
                meta.push_str(&format!("  ·  {resolution}"));
            }
            let subtitle_line = if item.subtitles.is_empty() {
                "No external subtitles detected".to_string()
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
            body = body
                .child(
                    div()
                        .id("player.diagnostics.media")
                        .role(gpui::Role::Group)
                        .aria_label(meta.clone())
                        .accessibility_id("player.diagnostics.media")
                        .debug_selector(|| "player.diagnostics.media".to_string())
                        .text_color(rgb(theme::player_text()))
                        .child(meta),
                )
                .child(subtitle_line);
        }
        body = body.child(format!(
            "{}  ·  {} / {}  ·  speed {}  ·  volume {:.0}%{}",
            player.status.label(),
            format_time(player.position),
            format_time(player.duration),
            format_speed(player.speed),
            player.volume,
            if player.muted { " (muted)" } else { "" }
        ));
        if let Some(t) = torrent {
            body = body
                .child(format!(
                    "Torrent {}  ·  {}  ·  {} / {}  ·  down {}/s  ·  up {}/s  ·  {} peer(s)",
                    t.name,
                    t.status.label(),
                    format_bytes(t.stats.progress_bytes),
                    format_bytes(t.stats.total_bytes.max(t.stats.progress_bytes)),
                    format_bytes(t.stats.download_bps),
                    format_bytes(t.stats.upload_bps),
                    t.stats.peers
                ))
                .child(
                    "Peer connections are direct: your IP address is visible to peers you connect to.",
                );
        } else if let Some(label) = &player.source_label {
            body = body.child(format!("Local playback source: {label}"));
        }
        if let Some(error) = &player.error {
            body = body.child(format!("Last error: {error}"));
        }

        let panel = div()
            .id("player.diagnostics")
            .role(gpui::Role::Group)
            .aria_label("Diagnostics")
            .accessibility_id("player.diagnostics")
            .debug_selector(|| "player.diagnostics".to_string())
            .occlude()
            .absolute()
            .top(px(68.0))
            .right(px(20.0))
            .w(px(360.0))
            .max_h(relative(0.72))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(16.0))
            .rounded(px(16.0))
            .bg(rgb(theme::player_surface()))
            .border_1()
            .border_color(rgba(theme::player_border()))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::player_text()))
                            .child("Diagnostics"),
                    )
                    .child(close),
            )
            .child(
                div()
                    .id("player.diagnostics.body")
                    .overflow_y_scroll()
                    .child(body),
            );
        Some(panel.into_any_element())
    }
}

fn render_state_overlay(
    player: &PlayerState,
    media_item: Option<&MediaItem>,
    has_software_frame: bool,
) -> Option<AnyElement> {
    match player.status {
        PlaybackStatus::Idle => Some(
            div()
                .id("player.state_overlay")
                .role(gpui::Role::Status)
                .aria_label("No video loaded")
                .accessibility_id("player.state_overlay")
                .debug_selector(|| "player.state_overlay".to_string())
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.0))
                .child(
                    icon(LucideIcon::Film)
                        .size(px(32.0))
                        .text_color(rgb(theme::player_text_muted())),
                )
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::player_text()))
                        .child("No video loaded"),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(rgb(theme::player_text_muted()))
                        .child("Choose something from your library to start watching."),
                )
                .into_any_element(),
        ),
        PlaybackStatus::Failed => {
            let message = player
                .error
                .clone()
                .unwrap_or_else(|| "Unknown playback error".into());
            Some(
                div()
                    .id("player.state_overlay")
                    .role(gpui::Role::Status)
                    .aria_label(format!("Playback failed: {message}"))
                    .accessibility_id("player.state_overlay")
                    .debug_selector(|| "player.state_overlay".to_string())
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.0))
                    .max_w(px(480.0))
                    .px(px(24.0))
                    .py(px(20.0))
                    .rounded(px(16.0))
                    .bg(rgba(theme::with_alpha(theme::player_surface(), 0xE6)))
                    .border_1()
                    .border_color(rgba(theme::player_border()))
                    .child(
                        icon(LucideIcon::CircleAlert)
                            .size(px(28.0))
                            .text_color(rgb(theme::MEDIA_DANGER)),
                    )
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::player_text()))
                            .child("Playback failed"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgb(theme::player_text_muted()))
                            .text_center()
                            .child(message),
                    )
                    .into_any_element(),
            )
        }
        status
            if overlay_label(status).is_some()
                && (!has_software_frame
                    || matches!(status, PlaybackStatus::Opening | PlaybackStatus::Buffering)) =>
        {
            let label = overlay_label(status).unwrap_or_default();
            Some(
                div()
                    .id("player.state_overlay")
                    .role(gpui::Role::Status)
                    .aria_label(label)
                    .accessibility_id("player.state_overlay")
                    .debug_selector(|| "player.state_overlay".to_string())
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(16.0))
                    .py(px(10.0))
                    .rounded(px(14.0))
                    .bg(rgba(theme::with_alpha(theme::player_elevated(), 0xE6)))
                    .border_1()
                    .border_color(rgba(theme::player_border()))
                    .child(crate::ui::animation::spinner::spinner(
                        "player.state_overlay.spinner",
                        16.0,
                        rgb(theme::player_progress_fill()),
                    ))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::player_text()))
                            .child(label),
                    )
                    .into_any_element(),
            )
        }
        _ => {
            let _ = media_item;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_pill_labels_say_peers_and_directions() {
        assert_eq!(peers_label(2, 5), "Peers 2/5");
        assert!(rate_label("Down", 0).starts_with("Down "));
        assert!(rate_label("Up", 1_048_576).starts_with("Up "));
    }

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
            None,
            "the end card covers the finished state"
        );
        assert_eq!(overlay_label(PlaybackStatus::Playing), None);
        assert_eq!(overlay_label(PlaybackStatus::Paused), None);
        assert_eq!(overlay_label(PlaybackStatus::Idle), None);
    }

    #[test]
    fn opening_and_buffering_overlays_show_even_with_a_stale_frame() {
        let mut player = PlayerState {
            status: PlaybackStatus::Opening,
            ..PlayerState::default()
        };
        assert!(
            render_state_overlay(&player, None, true).is_some(),
            "opening shows a spinner instead of a previous frame"
        );
        player.status = PlaybackStatus::Buffering;
        assert!(render_state_overlay(&player, None, true).is_some());
        player.status = PlaybackStatus::Seeking;
        assert!(
            render_state_overlay(&player, None, true).is_none(),
            "seeking can keep the current frame"
        );
    }
}
