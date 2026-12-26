//! Cinematic player shell: video canvas, overlays, menus, focus and actions.
//!
//! gpuicn's generated component source targets `gpui-kit`/upstream `gpui` and
//! cannot link against this app's `gpui-ce` runtime; the components here are
//! project-owned GPUI-CE implementations of gpuicn's Nova/shadcn layout and
//! tokens, with every icon drawn from `gpui-icons` (see ADR 0007).

pub mod chrome;
pub mod controls;
pub mod menus;

use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{PlaybackStatus, TorrentStatus};
use crate::media::model::MediaItem;
use crate::ui::theme;
use gpui::{AnyElement, Context, FocusHandle, Window, div, prelude::*, px, rgb};
use std::time::{Duration, Instant};

/// Selectable playback speeds shown by the speed control and settings menu.
pub(crate) const SPEED_STEPS: [f64; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

/// How long the "Up next" card waits before starting the next episode.
pub(crate) const UP_NEXT_DELAY: Duration = Duration::from_secs(8);

/// Countdown to the next episode, shown when an episode finishes.
#[derive(Clone, Debug)]
pub(crate) struct UpNext {
    pub torrent_id: String,
    pub file_index: usize,
    pub deadline: Instant,
    /// The user dismissed the card; it does not come back for this episode.
    pub dismissed: bool,
}

impl UpNext {
    fn remaining_secs(&self, now: Instant) -> u64 {
        let remaining = self.deadline.saturating_duration_since(now);
        // Round up so the label counts 5, 4, 3, 2, 1 rather than hitting 0 early.
        remaining.as_secs() + u64::from(remaining.subsec_millis() > 0)
    }
}

pub(crate) fn format_speed(speed: f64) -> String {
    if (speed - speed.round()).abs() < 0.001 {
        format!("{:.0}x", speed)
    } else {
        format!("{speed}x")
    }
}

/// The active player popover/menu. Only one can be open at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayerMenu {
    Episodes,
    Subtitles,
    Audio,
    Speed,
    Settings,
    More,
    Shortcuts,
}

impl PlayerMenu {
    pub(crate) fn trigger_id(self) -> &'static str {
        match self {
            PlayerMenu::Episodes => "player.episodes",
            PlayerMenu::Subtitles => "player.subtitles",
            PlayerMenu::Audio => "player.audio",
            PlayerMenu::Speed => "player.speed",
            PlayerMenu::Settings => "player.settings",
            PlayerMenu::More => "player.more",
            PlayerMenu::Shortcuts => "player.shortcuts",
        }
    }

    pub(crate) fn trigger_tab_index(self) -> isize {
        match self {
            PlayerMenu::More => 2,
            PlayerMenu::Shortcuts => 3,
            PlayerMenu::Subtitles => 16,
            PlayerMenu::Audio => 17,
            PlayerMenu::Speed => 18,
            PlayerMenu::Settings => 19,
            PlayerMenu::Episodes => 22,
        }
    }
}

/// Actions shared by pointer clicks and keyboard activation.
#[derive(Clone, Debug)]
pub(crate) enum PlayerAction {
    Back,
    More,
    TogglePlay,
    SeekBy(f64),
    ToggleMute,
    AdjustVolume(f64),
    OpenMenu(PlayerMenu),
    SetSpeed(f64),
    SelectAudio(i64),
    SelectSubtitle(Option<i64>),
    /// Start another episode of the series currently playing.
    PlayEpisode {
        torrent_id: String,
        file_index: usize,
    },
    PlayAdjacentEpisode {
        forward: bool,
    },
    /// Play the finished video again from the beginning.
    ReplayPlayback,
    /// Keep watching the finished episode; stop the countdown.
    DismissUpNext,
    PlaySubtitleAsset {
        torrent_id: String,
        subtitle_id: String,
    },
    AdjustSubDelay(f64),
    SetSubFontSize(f64),
    ToggleDiagnostics,
    CloseDiagnostics,
    ToggleFullscreen,
    HideControls,
    StopPlayback,
    CloseMenu,
    CanvasClick,
}

/// Formats the subtitle delay as a compact signed value.
pub(crate) fn format_delay(seconds: f64) -> String {
    let sign = if seconds > 0.001 {
        "+"
    } else if seconds < -0.001 {
        "-"
    } else {
        ""
    };
    format!("{sign}{:.1}s", seconds.abs())
}

pub(crate) fn media_item_for_player(
    media_items: &[MediaItem],
    torrent_id: Option<&str>,
    file_index: Option<usize>,
) -> Option<MediaItem> {
    torrent_id
        .zip(file_index)
        .and_then(|(torrent_id, file_index)| {
            media_items
                .iter()
                .find(|item| {
                    item.info_hash == torrent_id && item.video.torrent_file_index == file_index
                })
                .cloned()
        })
}

/// Live torrent numbers shown as badges in the player's top overlay.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PlayerTorrentBadge {
    /// Download progress percent, when the torrent is still downloading.
    pub progress: Option<u32>,
    /// Connected peers.
    pub peers_live: u32,
    /// Peers the engine is tracking (connected + queued + connecting).
    pub peers_known: u32,
    pub download_bps: u64,
    pub upload_bps: u64,
}

impl PlayerTorrentBadge {
    /// Accessible one-line description of the torrent's network state.
    pub(crate) fn aria_label(&self) -> String {
        let mut label = format!("{} of {} connections", self.peers_live, self.peers_known);
        label.push_str(&format!(
            ", download {}, upload {}",
            crate::torrent::stats::format_rate(self.download_bps),
            crate::torrent::stats::format_rate(self.upload_bps)
        ));
        if let Some(percent) = self.progress {
            label.push_str(&format!(", streaming {percent} percent"));
        }
        label
    }
}

impl AppView {
    /// Share of the media that is already available locally: the downloaded
    /// part of the torrent being streamed, or the whole file when playing from
    /// disk. Drives the buffered span in the seek bar.
    pub(crate) fn player_buffered_fraction(&self, player: &crate::core::state::PlayerState) -> f32 {
        if let Some(torrent) = player
            .torrent_id
            .as_ref()
            .and_then(|id| self.coordinator.state().torrent(id))
        {
            let fraction = torrent.stats.progress_fraction();
            return if torrent.status == crate::core::state::TorrentStatus::Completed {
                1.0
            } else {
                fraction
            };
        }
        if player.local_path.is_some() {
            // A local file is fully available; nothing left to buffer.
            return 1.0;
        }
        0.0
    }
}

/// Episode playlist context for the item the player is showing.
pub(crate) struct EpisodeContext {
    /// Every episode of the series, in playback order.
    pub playlist: Vec<MediaItem>,
    /// Position of the current episode inside `playlist`.
    pub position: usize,
    pub previous: Option<MediaItem>,
    pub next: Option<MediaItem>,
}

/// Episode context for the playing item, when it is one of several episodes of
/// the same series.
pub(crate) fn episode_context(
    media_items: &[MediaItem],
    torrent_id: Option<&str>,
    file_index: Option<usize>,
) -> Option<EpisodeContext> {
    let current = media_item_for_player(media_items, torrent_id, file_index)?;
    if !current.is_series() {
        return None;
    }
    let playlist = crate::media::model::series_playlist(media_items, &current);
    if playlist.len() < 2 {
        return None;
    }
    let position = playlist.iter().position(|item| item.id == current.id)?;
    Some(EpisodeContext {
        previous: position
            .checked_sub(1)
            .and_then(|index| playlist.get(index))
            .cloned(),
        next: playlist.get(position + 1).cloned(),
        position,
        playlist,
    })
}

/// Title, episode/metadata subtitle and accessible summary for the top overlay.
pub(crate) fn title_for_player(
    source_label: Option<&str>,
    media_item: Option<&MediaItem>,
) -> (String, String, String) {
    let Some(item) = media_item else {
        let title = source_label.unwrap_or("No media loaded").to_string();
        return (title.clone(), String::new(), title);
    };
    let title = if item.is_series() {
        item.series_display_title()
    } else {
        item.title.clone()
    };
    let mut details: Vec<String> = Vec::new();
    if let Some(episode) = item.episode_label() {
        details.push(episode);
    }
    if let Some(year) = item.year {
        details.push(year.to_string());
    }
    details.push(item.category.label().to_string());
    if let Some(resolution) = &item.resolution {
        details.push(resolution.clone());
    }
    let subtitle = details.join("  ·  ");
    let accessible = if subtitle.is_empty() {
        title.clone()
    } else {
        format!("{title}, {subtitle}")
    };
    (title, subtitle, accessible)
}

pub(crate) fn status_label_and_color(player: &crate::core::state::PlayerState) -> (String, u32) {
    match player.status {
        PlaybackStatus::Buffering => ("Buffering...".to_string(), theme::player_progress_fill()),
        PlaybackStatus::Opening => ("Opening...".to_string(), theme::player_progress_fill()),
        PlaybackStatus::Seeking => ("Seeking...".to_string(), theme::player_progress_fill()),
        PlaybackStatus::Failed => (
            format!(
                "Playback failed: {}",
                player
                    .error
                    .clone()
                    .unwrap_or_else(|| "unknown error".into())
            ),
            theme::MEDIA_DANGER,
        ),
        PlaybackStatus::Playing => ("Playing".to_string(), theme::player_text_muted()),
        PlaybackStatus::Paused => ("Paused".to_string(), theme::player_text_muted()),
        PlaybackStatus::Ended => ("Finished".to_string(), theme::player_text_muted()),
        PlaybackStatus::Idle => ("No media loaded".to_string(), theme::player_text_muted()),
    }
}

impl AppView {
    /// Persistent focus handle for a player control or menu item.
    pub(crate) fn player_focus_handle(
        &mut self,
        cx: &mut Context<Self>,
        key: &str,
        tab_index: isize,
    ) -> FocusHandle {
        if let Some(handle) = self.player_focus_handles.get(key) {
            return handle.clone();
        }
        let handle = cx.focus_handle().tab_index(tab_index).tab_stop(true);
        self.player_focus_handles
            .insert(key.to_string(), handle.clone());
        handle
    }

    /// True when keyboard focus sits on any player control or menu item.
    pub(crate) fn update_player_focus_within(&mut self, window: &Window, now: Instant) -> bool {
        let within = self
            .player_focus_handles
            .values()
            .any(|handle| handle.is_focused(window));
        self.player_controls.set_focus_within(within, now)
    }

    pub(crate) fn open_player_menu(
        &mut self,
        menu: PlayerMenu,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.player_menu == Some(menu) {
            self.close_player_menu(window, cx);
            return;
        }
        self.player_menu = Some(menu);
        self.player_diagnostics_open = false;
        let now = Instant::now();
        self.player_controls.set_menu_open(true, now);
        self.player_controls.record_activity(now);
        let first_key = self.first_menu_focus_key(menu);
        if let Some(key) = first_key {
            let handle = self.player_focus_handle(cx, &key, 100);
            window.focus(&handle, cx);
        }
        cx.notify();
    }

    fn first_menu_focus_key(&mut self, menu: PlayerMenu) -> Option<String> {
        let player = &self.coordinator.state().player;
        match menu {
            PlayerMenu::Subtitles => Some("player.menu.000.player.subtitle.off".to_string()),
            PlayerMenu::Audio => player
                .audio_tracks
                .first()
                .map(|track| format!("player.menu.000.player.audio.{}", track.id)),
            PlayerMenu::Speed => {
                let index = SPEED_STEPS
                    .iter()
                    .position(|speed| (player.speed - speed).abs() < 0.001)
                    .unwrap_or(0);
                Some(format!(
                    "player.menu.{index:03}.player.speed.option.{index}"
                ))
            }
            PlayerMenu::Settings => {
                let index = SPEED_STEPS
                    .iter()
                    .position(|speed| (player.speed - speed).abs() < 0.001)
                    .unwrap_or(0);
                Some(format!(
                    "player.menu.{index:03}.player.settings.speed.{index}"
                ))
            }
            PlayerMenu::More => Some("player.menu.000.player.more.settings".to_string()),
            PlayerMenu::Shortcuts => Some("player.menu.000.player.shortcuts.close".to_string()),
            PlayerMenu::Episodes => self.episode_context_cached().map(|context| {
                format!(
                    "player.menu.{:03}.player.episode.{}",
                    context.position, context.position
                )
            }),
        }
    }

    pub(crate) fn close_player_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.player_menu.take() else {
            return;
        };
        let now = Instant::now();
        self.player_controls.set_menu_open(false, now);
        self.player_controls.record_activity(now);
        let trigger = self.player_focus_handle(cx, menu.trigger_id(), menu.trigger_tab_index());
        window.focus(&trigger, cx);
        cx.notify();
    }

    pub(crate) fn close_player_overlays(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.player_menu.is_some() {
            self.close_player_menu(window, cx);
            return true;
        }
        if self.player_diagnostics_open {
            self.player_diagnostics_open = false;
            let now = Instant::now();
            self.player_controls.set_menu_open(false, now);
            self.player_controls.record_activity(now);
            let trigger = self.player_focus_handle(cx, "player.more", 2);
            window.focus(&trigger, cx);
            cx.notify();
            return true;
        }
        false
    }

    pub(crate) fn player_menu_has_focus(&self, window: &Window) -> bool {
        self.player_focus_handles
            .iter()
            .any(|(key, handle)| key.starts_with("player.menu.") && handle.is_focused(window))
    }

    /// Move focus between menu items with the Up/Down arrows while a menu is
    /// open. Returns true when focus moved inside the menu.
    pub(crate) fn move_player_menu_focus(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.player_menu.is_none() || !self.player_menu_has_focus(window) {
            return false;
        }
        let mut keys: Vec<String> = self
            .player_focus_handles
            .keys()
            .filter(|key| key.starts_with("player.menu."))
            .cloned()
            .collect();
        keys.sort();
        if keys.is_empty() {
            return false;
        }
        let current = keys
            .iter()
            .position(|key| self.player_focus_handles[key].is_focused(window))
            .unwrap_or(0);
        let next = if forward {
            (current + 1) % keys.len()
        } else if current == 0 {
            keys.len() - 1
        } else {
            current - 1
        };
        let handle = self.player_focus_handles[&keys[next]].clone();
        window.focus(&handle, cx);
        self.player_controls.record_activity(Instant::now());
        cx.notify();
        true
    }

    /// Tab/Shift+Tab traversal with controls revealed first when hidden.
    pub(crate) fn player_focus_step(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = Instant::now();
        let was_visible = self.player_controls.is_visible();
        self.player_controls.record_activity(now);
        if !was_visible {
            let first = self.player_focus_handle(cx, "player.seek_bar", 10);
            window.focus(&first, cx);
            cx.notify();
            return;
        }
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        cx.notify();
    }

    /// Drive the "Up next" countdown: arm it when an episode finishes, keep the
    /// label redrawing while it runs, and start the next episode when it runs
    /// out. Returns true when the player needs a redraw.
    pub(crate) fn tick_up_next(&mut self, cx: &mut Context<Self>) -> bool {
        let ended = {
            let state = self.coordinator.state();
            state.screen == crate::core::state::Screen::Player
                && state.player.status == PlaybackStatus::Ended
        };
        if !ended {
            return self.up_next.take().is_some();
        }
        if self.up_next.is_none() {
            let next = self
                .episode_context_cached()
                .and_then(|context| context.next.clone());
            let Some(next) = next else {
                return false;
            };
            self.up_next = Some(UpNext {
                torrent_id: next.info_hash.clone(),
                file_index: next.video.torrent_file_index,
                deadline: Instant::now() + self.up_next_delay,
                dismissed: false,
            });
            return true;
        }
        let now = Instant::now();
        let up_next = self.up_next.as_ref().expect("armed above");
        if up_next.dismissed {
            return false;
        }
        if self.player_menu.is_some() || self.player_diagnostics_open {
            // A panel covers the card: hold the countdown where it is instead of
            // changing the episode while the user is looking at something else.
            let remaining = up_next.deadline.saturating_duration_since(now);
            if let Some(up_next) = &mut self.up_next {
                up_next.deadline = now + remaining;
            }
            return false;
        }
        if now < up_next.deadline {
            return true;
        }
        let up_next = self.up_next.take().expect("armed above");
        self.handle_command(
            Command::PlayTorrent {
                torrent_id: up_next.torrent_id,
                file_index: up_next.file_index,
            },
            cx,
        );
        true
    }

    /// Stop the countdown; the finished episode stays on screen.
    pub(crate) fn dismiss_up_next(&mut self) {
        if let Some(up_next) = &mut self.up_next {
            up_next.dismissed = true;
        }
    }

    /// Play the next or previous episode of the series currently playing.
    pub(crate) fn play_adjacent_episode(&mut self, forward: bool, cx: &mut Context<Self>) {
        let player = self.coordinator.state().player.clone();
        let context = episode_context(
            self.coordinator.media_items(),
            player.torrent_id.as_deref(),
            player.file_index,
        );
        let target = context.map(|context| {
            if forward {
                context.next
            } else {
                context.previous
            }
        });
        match target {
            Some(Some(item)) => self.handle_command(
                Command::PlayTorrent {
                    torrent_id: item.info_hash.clone(),
                    file_index: item.video.torrent_file_index,
                },
                cx,
            ),
            Some(None) => self.coordinator.report_notice(if forward {
                "This is the last episode"
            } else {
                "This is the first episode"
            }),
            None => {}
        }
    }

    pub(crate) fn toggle_player_subtitles(&mut self, cx: &mut Context<Self>) {
        let player = self.coordinator.state().player.clone();
        if player.subtitle_tracks.iter().any(|track| track.selected) {
            self.handle_command(Command::SelectSubtitleTrack { track_id: None }, cx);
            return;
        }
        if let Some(track) = player.subtitle_tracks.first() {
            self.handle_command(
                Command::SelectSubtitleTrack {
                    track_id: Some(track.id),
                },
                cx,
            );
            return;
        }
        let preferred = player
            .available_subtitles
            .iter()
            .find(|sub| sub.preferred)
            .or_else(|| player.available_subtitles.first());
        if let (Some(torrent_id), Some(subtitle)) = (player.torrent_id.clone(), preferred) {
            self.handle_command(
                Command::PlaySubtitleAsset {
                    torrent_id,
                    subtitle_id: subtitle.id.clone(),
                },
                cx,
            );
        }
    }

    /// Perform a player action from a pointer click or keyboard activation.
    pub(crate) fn perform_player_action(
        &mut self,
        action: PlayerAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let now = Instant::now();
        self.player_controls.record_activity(now);
        match action {
            PlayerAction::Back => {
                self.handle_command(Command::LeavePlayer, cx);
            }
            PlayerAction::StopPlayback => {
                self.handle_command(Command::StopPlayback, cx);
            }
            PlayerAction::CloseMenu => self.close_player_menu(window, cx),
            PlayerAction::More => self.open_player_menu(PlayerMenu::More, window, cx),
            PlayerAction::TogglePlay => self.handle_command(Command::PlaybackToggle, cx),
            PlayerAction::SeekBy(delta) => {
                self.handle_command(Command::PlaybackSeekBy { delta }, cx);
            }
            PlayerAction::ToggleMute => self.handle_command(Command::ToggleMute, cx),
            PlayerAction::AdjustVolume(delta) => {
                self.handle_command(Command::AdjustVolume { delta }, cx);
            }
            PlayerAction::PlayEpisode {
                torrent_id,
                file_index,
            } => self.handle_command(
                Command::PlayTorrent {
                    torrent_id,
                    file_index,
                },
                cx,
            ),
            PlayerAction::PlayAdjacentEpisode { forward } => {
                self.play_adjacent_episode(forward, cx)
            }
            PlayerAction::ReplayPlayback => {
                self.up_next = None;
                self.handle_command(Command::PlaybackToggle, cx);
            }
            PlayerAction::DismissUpNext => {
                self.dismiss_up_next();
                cx.notify();
            }
            PlayerAction::OpenMenu(menu) => self.open_player_menu(menu, window, cx),
            PlayerAction::SetSpeed(speed) => {
                self.handle_command(Command::SetPlaybackSpeed { speed }, cx);
            }
            PlayerAction::SelectAudio(track_id) => {
                self.handle_command(Command::SelectAudioTrack { track_id }, cx);
            }
            PlayerAction::SelectSubtitle(track_id) => {
                self.handle_command(Command::SelectSubtitleTrack { track_id }, cx);
            }
            PlayerAction::PlaySubtitleAsset {
                torrent_id,
                subtitle_id,
            } => {
                self.handle_command(
                    Command::PlaySubtitleAsset {
                        torrent_id,
                        subtitle_id,
                    },
                    cx,
                );
            }
            PlayerAction::AdjustSubDelay(delta) => {
                self.handle_command(Command::AdjustSubtitleDelay { delta }, cx);
            }
            PlayerAction::SetSubFontSize(size) => {
                self.handle_command(Command::SetSubtitleFontSize { size }, cx);
            }
            PlayerAction::ToggleDiagnostics => {
                self.close_player_overlays(window, cx);
                self.player_diagnostics_open = !self.player_diagnostics_open;
                self.player_controls.set_menu_open(
                    self.player_menu.is_some() || self.player_diagnostics_open,
                    now,
                );
                if self.player_diagnostics_open {
                    let close = self.player_focus_handle(cx, "player.diagnostics.close", 21);
                    window.focus(&close, cx);
                } else {
                    let trigger = self.player_focus_handle(cx, "player.more", 2);
                    window.focus(&trigger, cx);
                }
                cx.notify();
            }
            PlayerAction::CloseDiagnostics => {
                self.player_diagnostics_open = false;
                self.player_controls
                    .set_menu_open(self.player_menu.is_some(), now);
                let trigger = self.player_focus_handle(cx, "player.more", 2);
                window.focus(&trigger, cx);
                cx.notify();
            }
            PlayerAction::ToggleFullscreen => {
                window.toggle_fullscreen();
                self.is_fullscreen = window.is_fullscreen();
                cx.notify();
            }
            PlayerAction::HideControls => {
                self.player_menu = None;
                self.player_diagnostics_open = false;
                self.player_controls.hide_now(now);
                window.focus(&self.focus_handle, cx);
                cx.notify();
            }
            PlayerAction::CanvasClick => {
                if !self.player_controls.is_visible() {
                    self.player_controls.record_activity(now);
                    window.focus(&self.focus_handle, cx);
                    cx.notify();
                } else {
                    window.focus(&self.focus_handle, cx);
                    self.handle_command(Command::PlaybackToggle, cx);
                }
            }
        }
    }

    /// Player screen compositor: full-window video canvas with top/bottom
    /// overlays, popover menu, optional diagnostics and hidden status node.
    pub(crate) fn render_player(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let player = self.coordinator.state().player.clone();
        let media_item = media_item_for_player(
            self.coordinator.media_items(),
            player.torrent_id.as_deref(),
            player.file_index,
        );
        let (title, subtitle, accessible_title) =
            title_for_player(player.source_label.as_deref(), media_item.as_ref());
        let (status_text, status_color) = status_label_and_color(&player);
        let is_fullscreen = window.is_fullscreen();
        let software_frame = self.coordinator.player().software_frame();
        let has_software_frame = software_frame.is_some();
        // While opening or buffering, show the current status rather than a
        // frame left over from the previous video.
        let software_frame = software_frame.filter(|_| {
            !matches!(
                player.status,
                PlaybackStatus::Opening | PlaybackStatus::Buffering
            )
        });
        let streaming_torrent = player
            .torrent_id
            .as_ref()
            .and_then(|id| self.coordinator.state().torrent(id))
            .cloned();
        // Peer counts and transfer speeds come from the same snapshot the
        // Downloads screen uses, so the player can show live network state.
        let torrent_badge = streaming_torrent
            .as_ref()
            .map(|torrent| PlayerTorrentBadge {
                progress: if torrent.status == TorrentStatus::Completed
                    || torrent.stats.total_bytes == 0
                {
                    None
                } else {
                    Some(
                        (torrent.stats.progress_fraction() * 100.0)
                            .round()
                            .clamp(0.0, 100.0) as u32,
                    )
                },
                peers_live: torrent.stats.peers,
                peers_known: torrent.stats.peers_known.max(torrent.stats.peers),
                download_bps: torrent.stats.download_bps,
                upload_bps: torrent.stats.upload_bps,
            });
        let now = Instant::now();
        if self.update_player_focus_within(window, now) {
            cx.notify();
        }
        if window.focused(cx).is_none() {
            window.focus(&self.focus_handle, cx);
        }
        let viewport = window.viewport_size();
        let opacity = self.player_controls.opacity();
        let show_chrome = self.player_controls.is_rendered() && opacity > 0.001;

        let mut root = div()
            .id("player.screen")
            .role(gpui::Role::Group)
            .aria_label("Player")
            .accessibility_id("player.screen")
            .debug_selector(|| "player.screen".to_string())
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(theme::player_bg()))
            .text_color(rgb(theme::player_text()))
            .font_family(theme::FONT_UI)
            .child(self.render_video_canvas(
                &player,
                media_item.as_ref(),
                software_frame,
                has_software_frame,
                window,
                cx,
            ));

        if show_chrome {
            root = root.child(self.render_top_overlay(
                &player,
                &title,
                &subtitle,
                &accessible_title,
                torrent_badge,
                opacity,
                is_fullscreen,
                cx,
            ));
            root = root.child(self.render_bottom_overlay(
                &player,
                opacity,
                is_fullscreen,
                viewport.width.as_f32(),
                cx,
            ));
        }

        if let Some(card) = self.render_end_card(&title, &subtitle, viewport.width.as_f32(), cx) {
            root = root.child(card);
        }
        if let Some(menu) = self.player_menu
            && let Some(panel) = self.render_player_menu(
                menu,
                &player,
                media_item.as_ref(),
                viewport.width.as_f32(),
                window,
                cx,
            )
        {
            root = root.child(panel);
        }
        if self.player_diagnostics_open
            && let Some(panel) = self.render_diagnostics(
                &player,
                media_item.as_ref(),
                streaming_torrent.as_ref(),
                window,
                cx,
            )
        {
            root = root.child(panel);
        }

        // Screen-reader status remains available even when controls are hidden.
        root = root.child(
            div()
                .id("player.status")
                .role(gpui::Role::Status)
                .aria_label(status_text.clone())
                .accessibility_id("player.status")
                .debug_selector(|| "player.status".to_string())
                .absolute()
                .top(px(1.0))
                .left(px(1.0))
                .size(px(0.0))
                .overflow_hidden()
                .text_color(rgb(status_color))
                .child(status_text),
        );
        root.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::state::format_time;
    use crate::media::classify::VideoFormat;
    use crate::media::model::{MediaItem, VideoFileAsset};
    use crate::media::{ClassificationSource, VideoCategory};

    #[test]
    fn speed_labels_and_delay_formatting() {
        assert_eq!(format_speed(1.0), "1x");
        assert_eq!(format_speed(0.5), "0.5x");
        assert_eq!(format_speed(1.25), "1.25x");
        assert_eq!(format_delay(0.0), "0.0s");
        assert_eq!(format_delay(0.5), "+0.5s");
        assert_eq!(format_delay(-1.25), "-1.2s");
    }

    #[test]
    fn title_falls_back_to_source_and_uses_media_metadata_when_available() {
        let (title, subtitle, accessible) = title_for_player(Some("clip.mp4"), None);
        assert_eq!(title, "clip.mp4");
        assert_eq!(subtitle, "");
        assert_eq!(accessible, "clip.mp4");

        let item = MediaItem {
            id: "hash:0".into(),
            info_hash: "hash".into(),
            torrent_id: "t".into(),
            torrent_name: "t".into(),
            origin: None,
            title: "Pilot".into(),
            series_title: Some("The Show".into()),
            category: VideoCategory::TvShow,
            format: VideoFormat::TvEpisode,
            tags: vec![],
            genres: vec![],
            confidence: 1.0,
            source: ClassificationSource::Filename,
            overview: None,
            external_provider: None,
            external_id: None,
            metadata_provenance: None,
            year: Some(2024),
            resolution: Some("1080p".into()),
            season: Some(1),
            episode: Some(2),
            user_corrected: false,
            poster_path: None,
            poster_torrent_file_index: None,
            user_poster_path: None,
            user_poster_file_index: None,
            preferred_subtitle_id: None,
            backdrop_path: None,
            video: VideoFileAsset {
                id: "hash:0".into(),
                torrent_file_index: 0,
                relative_path: "show.mkv".into(),
                size: 10,
                resolution: Some("1080p".into()),
                season: Some(1),
                episode: Some(2),
                sample: false,
            },
            subtitles: vec![],
            artwork: vec![],
            created_at: 0,
            updated_at: 0,
        };
        let (title, subtitle, _) = title_for_player(Some("ignored.mkv"), Some(&item));
        assert_eq!(title, "The Show");
        assert!(subtitle.contains("S01E02"));
        assert!(subtitle.contains("2024"));
        assert!(subtitle.contains("1080p"));
    }

    #[test]
    fn timer_label_formats_current_and_total() {
        assert_eq!(format_time(0.0), "00:00");
        assert_eq!(format_time(65.0), "01:05");
    }
}
