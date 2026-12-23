//! Focusable player popover menus: Subtitles, Audio, Speed, Settings, More.

use super::controls::{
    menu_section_label, menu_separator, player_menu_icon_button, player_menu_item,
    player_menu_option_button,
};
use super::{PlayerAction, PlayerMenu, SPEED_STEPS, format_delay, format_speed, title_for_player};
use crate::app::AppView;
use crate::core::state::{MediaTrack, PlayerState, SubtitleFetchStatus, format_time};
use crate::media::model::MediaItem;
use crate::media::subtitles::{language_code_from_token, language_name};
use crate::ui::{theme, widgets::icon};
use gpui::{
    AnyElement, Context, FontWeight, MouseButton, ObjectFit, Window, div, img, prelude::*, px,
    relative, rgb, rgba,
};
use gpui_icons::LucideIcon;

fn language_label(code: &str) -> String {
    let canonical = language_code_from_token(code).unwrap_or(code);
    language_name(canonical)
        .map(str::to_string)
        .unwrap_or_else(|| code.to_string())
}

fn title_is_language(track: &MediaTrack) -> bool {
    let Some(lang) = track.lang.as_deref() else {
        return false;
    };
    let raw = track.title.trim();
    if raw.eq_ignore_ascii_case(lang) {
        return true;
    }
    language_code_from_token(raw) == language_code_from_token(lang)
}

pub(crate) fn subtitle_label(track: &MediaTrack) -> (String, Option<String>) {
    let base_language = track.lang.as_deref().map(language_label);
    let mut label = if title_is_language(track) {
        base_language.clone().unwrap_or_else(|| track.title.clone())
    } else {
        track.title.clone()
    };
    if track.forced && !label.to_ascii_lowercase().contains("forced") {
        label.push_str(" (Forced)");
    }
    let mut bits: Vec<String> = Vec::new();
    if !title_is_language(track)
        && let Some(language) = base_language
    {
        bits.push(language);
    }
    if let Some(codec) = &track.codec {
        bits.push(codec.to_ascii_uppercase());
    }
    if track.external {
        bits.push("External".to_string());
    }
    let description = if bits.is_empty() {
        None
    } else {
        Some(bits.join("  ·  "))
    };
    (label, description)
}

pub(crate) fn audio_label(track: &MediaTrack) -> (String, Option<String>) {
    let base_language = track.lang.as_deref().map(language_label);
    let label = if title_is_language(track) {
        base_language.clone().unwrap_or_else(|| track.title.clone())
    } else {
        track.title.clone()
    };
    let mut bits: Vec<String> = Vec::new();
    if !title_is_language(track)
        && let Some(language) = base_language
        && !label.eq_ignore_ascii_case(&language)
    {
        bits.push(language);
    }
    if let Some(codec) = &track.codec {
        bits.push(codec.to_ascii_uppercase());
    }
    let description = if bits.is_empty() {
        None
    } else {
        Some(bits.join("  ·  "))
    };
    (label, description)
}

#[allow(clippy::too_many_arguments)]
fn push_menu_item(
    view: &mut AppView,
    cx: &mut Context<AppView>,
    items: &mut Vec<AnyElement>,
    slot: &mut usize,
    id: &str,
    label: &str,
    description: Option<String>,
    leading_icon: Option<LucideIcon>,
    selected: bool,
    disabled: bool,
    trailing: Option<String>,
    action: PlayerAction,
    close_on_activate: bool,
) {
    let index = *slot;
    *slot += 1;
    let focus_key = format!("player.menu.{index:03}.{id}");
    let tab_index = 100 + index as isize;
    let item = player_menu_item(
        view,
        cx,
        &focus_key,
        tab_index,
        id,
        label,
        description,
        leading_icon,
        selected,
        disabled,
        trailing,
        action,
        close_on_activate,
    );
    items.push(item.into_any_element());
}

fn shortcut_row(id: &str, keys: &str, action: &str) -> AnyElement {
    let aria = format!("{keys}: {action}");
    let debug_id = id.to_string();
    div()
        .id(id.to_string())
        .role(gpui::Role::Label)
        .aria_label(aria)
        .accessibility_id(debug_id.clone())
        .debug_selector(move || debug_id.clone())
        .flex()
        .items_center()
        .justify_between()
        .gap_3()
        .px(px(10.0))
        .py(px(5.0))
        .child(
            div()
                .flex_none()
                .px(px(6.0))
                .py(px(1.0))
                .rounded(px(6.0))
                .bg(rgb(theme::player_elevated()))
                .border_1()
                .border_color(rgba(theme::player_border()))
                .text_size(px(11.0))
                .font_family(theme::FONT_MONO)
                .text_color(rgb(theme::player_text_muted()))
                .child(keys.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_right()
                .text_size(px(12.0))
                .text_color(rgb(theme::player_text()))
                .child(action.to_string()),
        )
        .into_any_element()
}

fn empty_note(text: &str) -> AnyElement {
    div()
        .px(px(10.0))
        .py(px(8.0))
        .text_size(px(12.0))
        .text_color(rgb(theme::player_text_muted()))
        .child(text.to_string())
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn adjustment_row(
    view: &mut AppView,
    cx: &mut Context<AppView>,
    slot: &mut usize,
    label: &str,
    value_id: &str,
    value_text: String,
    value_aria: String,
    minus_id: &str,
    minus_aria: &str,
    minus_action: PlayerAction,
    plus_id: &str,
    plus_aria: &str,
    plus_action: PlayerAction,
) -> AnyElement {
    let minus_slot = *slot;
    let plus_slot = *slot + 1;
    *slot += 2;
    let minus_key = format!("player.menu.{minus_slot:03}.{minus_id}");
    let plus_key = format!("player.menu.{plus_slot:03}.{plus_id}");
    let minus = player_menu_icon_button(
        view,
        cx,
        &minus_key,
        100 + minus_slot as isize,
        minus_id,
        minus_aria,
        LucideIcon::Minus,
        minus_action,
    );
    let plus = player_menu_icon_button(
        view,
        cx,
        &plus_key,
        100 + plus_slot as isize,
        plus_id,
        plus_aria,
        LucideIcon::Plus,
        plus_action,
    );
    let value_id_owned = value_id.to_string();
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(4.0))
        .child(
            div()
                .flex_1()
                .text_size(px(12.5))
                .text_color(rgb(theme::player_text()))
                .child(label.to_string()),
        )
        .child(minus)
        .child(
            div()
                .id(value_id.to_string())
                .role(gpui::Role::Status)
                .aria_label(value_aria)
                .accessibility_id(value_id_owned.clone())
                .debug_selector(move || value_id_owned.clone())
                .w(px(50.0))
                .text_center()
                .text_size(px(12.0))
                .font_family(theme::FONT_MONO)
                .text_color(rgb(theme::player_text()))
                .child(value_text),
        )
        .child(plus)
        .into_any_element()
}

fn media_information(player: &PlayerState, media_item: Option<&MediaItem>) -> AnyElement {
    let (title, subtitle, accessible) =
        title_for_player(player.source_label.as_deref(), media_item);
    let preview: AnyElement = match media_item.and_then(|item| item.poster()) {
        Some(path) if std::path::Path::new(path).is_file() => img(std::path::PathBuf::from(path))
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        _ => div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(theme::player_elevated()))
            .child(
                icon(LucideIcon::Film)
                    .size(px(20.0))
                    .text_color(rgb(theme::player_text_muted())),
            )
            .into_any_element(),
    };
    div()
        .id("player.media_info")
        .role(gpui::Role::Group)
        .aria_label(accessible)
        .accessibility_id("player.media_info")
        .debug_selector(|| "player.media_info".to_string())
        .flex()
        .items_center()
        .gap(px(12.0))
        .mx(px(4.0))
        .my(px(4.0))
        .p(px(10.0))
        .rounded(px(12.0))
        .bg(rgb(theme::player_elevated()))
        .border_1()
        .border_color(rgba(theme::player_border()))
        .child(
            div()
                .flex_none()
                .w(px(44.0))
                .h(px(60.0))
                .rounded(px(8.0))
                .overflow_hidden()
                .child(preview),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .min_w_0()
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::player_text()))
                        .truncate()
                        .child(title),
                )
                .when(!subtitle.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(theme::player_text_muted()))
                            .truncate()
                            .child(subtitle),
                    )
                })
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(theme::player_text_muted()))
                        .child(format!(
                            "{}  ·  {} / {}",
                            format_speed(player.speed),
                            format_time(player.position),
                            format_time(player.duration)
                        )),
                ),
        )
        .into_any_element()
}

impl AppView {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_player_menu(
        &mut self,
        menu: PlayerMenu,
        player: &PlayerState,
        media_item: Option<&MediaItem>,
        viewport_width: f32,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let compact = viewport_width < 720.0;
        let inset = if compact { 14.0 } else { 22.0 };
        let available = (viewport_width - inset * 2.0).max(220.0);
        let desired: f32 = match menu {
            PlayerMenu::Episodes => 380.0,
            PlayerMenu::Subtitles => 360.0,
            PlayerMenu::Audio => 320.0,
            PlayerMenu::Speed => 190.0,
            PlayerMenu::Settings => 380.0,
            PlayerMenu::More => 286.0,
            PlayerMenu::Shortcuts => 340.0,
        };
        let width = desired.min(available);
        let mut items: Vec<AnyElement> = Vec::new();
        let mut slot = 0usize;
        let title;

        match menu {
            PlayerMenu::Episodes => {
                title = "Episodes";
                match self.episode_context_cached() {
                    Some(context) => {
                        let mut last_season: Option<Option<u32>> = None;
                        for (index, episode) in context.playlist.iter().enumerate() {
                            if last_season != Some(episode.season) {
                                let label = match episode.season {
                                    Some(season) => format!("Season {season}"),
                                    None => "Episodes".to_string(),
                                };
                                items.push(menu_section_label(&label).into_any_element());
                                last_season = Some(episode.season);
                            }
                            let id = format!("player.episode.{index}");
                            push_menu_item(
                                self,
                                cx,
                                &mut items,
                                &mut slot,
                                &id,
                                &episode.episode_entry_label(),
                                None,
                                None,
                                index == context.position,
                                false,
                                episode.resolution.clone(),
                                PlayerAction::PlayEpisode {
                                    torrent_id: episode.info_hash.clone(),
                                    file_index: episode.video.torrent_file_index,
                                },
                                true,
                            );
                        }
                    }
                    None => items.push(empty_note("This video is not part of a series.")),
                }
            }
            PlayerMenu::Subtitles => {
                title = "Subtitles";
                let any_selected = player.subtitle_tracks.iter().any(|track| track.selected);
                push_menu_item(
                    self,
                    cx,
                    &mut items,
                    &mut slot,
                    "player.subtitle.off",
                    "Off",
                    None,
                    Some(LucideIcon::Captions),
                    !any_selected,
                    false,
                    None,
                    PlayerAction::SelectSubtitle(None),
                    true,
                );
                for track in &player.subtitle_tracks {
                    let (label, description) = subtitle_label(track);
                    let id = format!("player.subtitle.{}", track.id);
                    push_menu_item(
                        self,
                        cx,
                        &mut items,
                        &mut slot,
                        &id,
                        &label,
                        description,
                        None,
                        track.selected,
                        false,
                        None,
                        PlayerAction::SelectSubtitle(Some(track.id)),
                        true,
                    );
                }
                let torrent_id = player.torrent_id.clone().unwrap_or_default();
                for (index, subtitle) in player.available_subtitles.iter().enumerate() {
                    let label = match subtitle.status {
                        SubtitleFetchStatus::Available => subtitle.label.clone(),
                        SubtitleFetchStatus::Fetching => {
                            format!("{} (fetching…)", subtitle.label)
                        }
                        SubtitleFetchStatus::Ready => format!("{} (ready)", subtitle.label),
                    };
                    let mut description = vec![subtitle.format.to_ascii_uppercase()];
                    if let Some(language) = subtitle.language.as_deref() {
                        description.push(language_label(language));
                    }
                    let active =
                        subtitle.preferred && subtitle.status == SubtitleFetchStatus::Ready;
                    let id = format!("player.subfile.{index}");
                    push_menu_item(
                        self,
                        cx,
                        &mut items,
                        &mut slot,
                        &id,
                        &label,
                        Some(description.join("  ·  ")),
                        Some(LucideIcon::FileText),
                        active,
                        false,
                        None,
                        PlayerAction::PlaySubtitleAsset {
                            torrent_id: torrent_id.clone(),
                            subtitle_id: subtitle.id.clone(),
                        },
                        true,
                    );
                }
                if player.subtitle_tracks.is_empty() && player.available_subtitles.is_empty() {
                    items.push(empty_note("No subtitle tracks found for this video."));
                }
                items.push(menu_separator().into_any_element());
                items.push(menu_section_label("Subtitle adjustments").into_any_element());
                items.push(adjustment_row(
                    self,
                    cx,
                    &mut slot,
                    "Delay",
                    "player.sub_delay_label",
                    format_delay(player.subtitle_delay),
                    format!("Subtitle delay {:.1} seconds", player.subtitle_delay),
                    "player.sub_delay_minus",
                    "Decrease subtitle delay by 0.5 seconds",
                    PlayerAction::AdjustSubDelay(-0.5),
                    "player.sub_delay_plus",
                    "Increase subtitle delay by 0.5 seconds",
                    PlayerAction::AdjustSubDelay(0.5),
                ));
                items.push(adjustment_row(
                    self,
                    cx,
                    &mut slot,
                    "Size",
                    "player.sub_size_label",
                    format!("{:.0}", player.subtitle_font_size),
                    format!("Subtitle size {:.0}", player.subtitle_font_size),
                    "player.sub_size_down",
                    "Decrease subtitle size",
                    PlayerAction::SetSubFontSize(player.subtitle_font_size - 4.0),
                    "player.sub_size_up",
                    "Increase subtitle size",
                    PlayerAction::SetSubFontSize(player.subtitle_font_size + 4.0),
                ));
            }
            PlayerMenu::Audio => {
                title = "Audio";
                if player.audio_tracks.is_empty() {
                    items.push(empty_note("No audio tracks reported for this video."));
                }
                for track in &player.audio_tracks {
                    let (label, description) = audio_label(track);
                    let id = format!("player.audio.{}", track.id);
                    push_menu_item(
                        self,
                        cx,
                        &mut items,
                        &mut slot,
                        &id,
                        &label,
                        description,
                        Some(LucideIcon::AudioLines),
                        track.selected,
                        false,
                        None,
                        PlayerAction::SelectAudio(track.id),
                        true,
                    );
                }
            }
            PlayerMenu::Speed => {
                title = "Playback speed";
                for (index, speed) in SPEED_STEPS.iter().copied().enumerate() {
                    let selected = (player.speed - speed).abs() < 0.001;
                    let label = format_speed(speed);
                    let id = format!("player.speed.option.{index}");
                    push_menu_item(
                        self,
                        cx,
                        &mut items,
                        &mut slot,
                        &id,
                        &label,
                        None,
                        Some(LucideIcon::Gauge),
                        selected,
                        false,
                        None,
                        PlayerAction::SetSpeed(speed),
                        true,
                    );
                }
            }
            PlayerMenu::Settings => {
                title = "Playback settings";
                items.push(menu_section_label("Playback speed").into_any_element());
                let speed_options =
                    SPEED_STEPS
                        .iter()
                        .copied()
                        .enumerate()
                        .map(|(index, speed)| {
                            let id = format!("player.settings.speed.{index}");
                            let focus_key = format!("player.menu.{slot:03}.{id}");
                            let tab_index = 100 + slot as isize;
                            slot += 1;
                            player_menu_option_button(
                                self,
                                cx,
                                &focus_key,
                                tab_index,
                                &id,
                                &format_speed(speed),
                                (player.speed - speed).abs() < 0.001,
                                PlayerAction::SetSpeed(speed),
                                false,
                            )
                            .into_any_element()
                        });
                items.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .px(px(10.0))
                        .pb(px(6.0))
                        .children(speed_options)
                        .into_any_element(),
                );
                items.push(menu_separator().into_any_element());
                items.push(menu_section_label("Subtitles").into_any_element());
                items.push(adjustment_row(
                    self,
                    cx,
                    &mut slot,
                    "Delay",
                    "player.sub_delay_label",
                    format_delay(player.subtitle_delay),
                    format!("Subtitle delay {:.1} seconds", player.subtitle_delay),
                    "player.sub_delay_minus",
                    "Decrease subtitle delay by 0.5 seconds",
                    PlayerAction::AdjustSubDelay(-0.5),
                    "player.sub_delay_plus",
                    "Increase subtitle delay by 0.5 seconds",
                    PlayerAction::AdjustSubDelay(0.5),
                ));
                items.push(adjustment_row(
                    self,
                    cx,
                    &mut slot,
                    "Size",
                    "player.sub_size_label",
                    format!("{:.0}", player.subtitle_font_size),
                    format!("Subtitle size {:.0}", player.subtitle_font_size),
                    "player.sub_size_down",
                    "Decrease subtitle size",
                    PlayerAction::SetSubFontSize(player.subtitle_font_size - 4.0),
                    "player.sub_size_up",
                    "Increase subtitle size",
                    PlayerAction::SetSubFontSize(player.subtitle_font_size + 4.0),
                ));
                items.push(menu_separator().into_any_element());
                items.push(menu_section_label("Audio track").into_any_element());
                if player.audio_tracks.is_empty() {
                    items.push(empty_note("No audio tracks reported for this video."));
                }
                for track in &player.audio_tracks {
                    let (label, description) = audio_label(track);
                    let id = format!("player.settings.audio.{}", track.id);
                    push_menu_item(
                        self,
                        cx,
                        &mut items,
                        &mut slot,
                        &id,
                        &label,
                        description,
                        Some(LucideIcon::AudioLines),
                        track.selected,
                        false,
                        None,
                        PlayerAction::SelectAudio(track.id),
                        false,
                    );
                }
                items.push(menu_separator().into_any_element());
                items.push(menu_section_label("Video information").into_any_element());
                items.push(media_information(player, media_item));
            }
            PlayerMenu::Shortcuts => {
                title = "Keyboard shortcuts";
                items.push(menu_section_label("Playback").into_any_element());
                items.push(shortcut_row(
                    "player.shortcut.space",
                    "Space",
                    "Play or pause",
                ));
                items.push(shortcut_row(
                    "player.shortcut.seek",
                    "← / →",
                    "Seek back / forward 10 seconds",
                ));
                items.push(shortcut_row(
                    "player.shortcut.volume",
                    "↑ / ↓",
                    "Volume up / down",
                ));
                items.push(shortcut_row(
                    "player.shortcut.fullscreen",
                    "F",
                    "Toggle fullscreen",
                ));
                items.push(shortcut_row(
                    "player.shortcut.escape",
                    "Esc",
                    "Close menu or panel, then leave fullscreen",
                ));
                items.push(menu_separator().into_any_element());
                items.push(menu_section_label("Tracks and episodes").into_any_element());
                items.push(shortcut_row("player.shortcut.mute", "M", "Mute or unmute"));
                items.push(shortcut_row(
                    "player.shortcut.subtitles",
                    "C",
                    "Toggle subtitles",
                ));
                items.push(shortcut_row(
                    "player.shortcut.episode",
                    "N / P",
                    "Next / previous episode",
                ));
                items.push(shortcut_row("player.shortcut.stop", "S", "Stop playback"));
                items.push(menu_separator().into_any_element());
                items.push(menu_section_label("Interface").into_any_element());
                items.push(shortcut_row(
                    "player.shortcut.help",
                    "?",
                    "Show or hide this list",
                ));
                items.push(shortcut_row(
                    "player.shortcut.tab",
                    "Tab",
                    "Move focus between controls",
                ));
                items.push(menu_separator().into_any_element());
                push_menu_item(
                    self,
                    cx,
                    &mut items,
                    &mut slot,
                    "player.shortcuts.close",
                    "Close",
                    None,
                    Some(LucideIcon::X),
                    false,
                    false,
                    Some("Esc".to_string()),
                    PlayerAction::CloseMenu,
                    true,
                );
            }
            PlayerMenu::More => {
                title = "More";
                push_menu_item(
                    self,
                    cx,
                    &mut items,
                    &mut slot,
                    "player.more.settings",
                    "Playback settings",
                    Some("Speed, subtitles, audio and video info".to_string()),
                    Some(LucideIcon::Settings2),
                    false,
                    false,
                    None,
                    PlayerAction::OpenMenu(PlayerMenu::Settings),
                    false,
                );
                push_menu_item(
                    self,
                    cx,
                    &mut items,
                    &mut slot,
                    "player.more.diagnostics",
                    "Diagnostics",
                    Some("Playback, media and torrent info".to_string()),
                    Some(LucideIcon::Activity),
                    self.player_diagnostics_open,
                    false,
                    None,
                    PlayerAction::ToggleDiagnostics,
                    false,
                );
                push_menu_item(
                    self,
                    cx,
                    &mut items,
                    &mut slot,
                    "player.more.shortcuts",
                    "Keyboard shortcuts",
                    Some("Every player shortcut".to_string()),
                    Some(LucideIcon::Keyboard),
                    self.player_menu == Some(PlayerMenu::Shortcuts),
                    false,
                    Some("?".to_string()),
                    PlayerAction::OpenMenu(PlayerMenu::Shortcuts),
                    false,
                );
                items.push(menu_separator().into_any_element());
                push_menu_item(
                    self,
                    cx,
                    &mut items,
                    &mut slot,
                    "player.stop",
                    "Stop playback",
                    None,
                    Some(LucideIcon::CircleStop),
                    false,
                    false,
                    Some("S".to_string()),
                    PlayerAction::StopPlayback,
                    false,
                );
            }
        }

        let panel = div()
            .id("player.menu")
            .occlude()
            .role(gpui::Role::Menu)
            .aria_label(format!("{title} menu"))
            .accessibility_id("player.menu")
            .debug_selector(|| "player.menu".to_string())
            .absolute()
            .w(px(width))
            .max_h(relative(0.72))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .p(px(8.0))
            .rounded(px(16.0))
            .bg(rgb(theme::player_surface()))
            .border_1()
            .border_color(rgba(theme::player_border()))
            .shadow_lg()
            .when(
                menu == PlayerMenu::More || menu == PlayerMenu::Shortcuts,
                |el| el.top(px(66.0)).right(px(inset)),
            )
            .when(
                menu != PlayerMenu::More && menu != PlayerMenu::Shortcuts,
                |el| {
                    el.bottom(px(if compact { 88.0 } else { 96.0 }))
                        .right(px(inset))
                },
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px(px(10.0))
                    .pt(px(8.0))
                    .pb(px(4.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::player_text()))
                            .child(title),
                    )
                    .child(player_menu_icon_button(
                        self,
                        cx,
                        "player.menu.close",
                        0,
                        "player.menu.close",
                        "Close menu",
                        LucideIcon::X,
                        PlayerAction::CloseMenu,
                    )),
            )
            .child(
                div()
                    .id("player.menu.body")
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .overflow_y_scroll()
                    .children(items),
            );

        let backdrop = div()
            .id("player.menu_backdrop")
            .occlude()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _, window, cx| {
                    view.close_player_menu(window, cx);
                }),
            );

        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(backdrop)
                .child(panel)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str, lang: Option<&str>, codec: Option<&str>, forced: bool) -> MediaTrack {
        MediaTrack {
            id: 1,
            title: title.into(),
            lang: lang.map(str::to_string),
            selected: false,
            external: false,
            codec: codec.map(str::to_string),
            forced,
        }
    }

    #[test]
    fn subtitle_and_audio_labels_use_reported_language_codec_and_forced_flag() {
        let sub = track("English", Some("en"), None, true);
        let (label, description) = subtitle_label(&sub);
        assert_eq!(label, "English (Forced)");
        assert_eq!(description, None);

        let audio = track("Main", Some("en"), Some("aac"), false);
        let (label, description) = audio_label(&audio);
        assert_eq!(label, "Main");
        assert_eq!(description.as_deref(), Some("English  ·  AAC"));

        let bare = track("en", Some("en"), Some("eac3"), false);
        let (label, description) = audio_label(&bare);
        assert_eq!(label, "English");
        assert_eq!(description.as_deref(), Some("EAC3"));
    }

    #[test]
    fn unavailable_tracks_are_not_invented() {
        let empty = PlayerState::default();
        assert!(empty.audio_tracks.is_empty());
        assert!(empty.subtitle_tracks.is_empty());
    }
}
