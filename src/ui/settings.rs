use crate::app::AppView;
use crate::ui::widgets::{button, card, chip, primary_button};
use gpui::{AnyElement, Context, FontWeight, Stateful, Window, div, prelude::*, px, rgb};

use crate::ui::theme;

/// Labelled Settings group carrying a stable debug/accessibility ID.
fn settings_section(id: &'static str, title: &'static str) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .role(gpui::Role::Group)
        .aria_label(title)
        .accessibility_id(id)
        .debug_selector(move || id.to_string())
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_MUTED))
                .child(title),
        )
}

/// A setting row: label and one-line explanation on the left, control on the
/// right.
fn setting_row(label: &'static str, description: &'static str, control: AnyElement) -> AnyElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::TEXT))
                        .child(label),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(description),
                ),
        )
        .child(div().flex_shrink_0().child(control))
        .into_any_element()
}

impl AppView {
    pub(crate) fn render_settings(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let draft = self.settings_draft.clone();

        // The row label already names the setting, so the control shows only
        // its state. Assistive tech still reads the full label.
        let toggle_button = |id: &'static str,
                             label: &'static str,
                             value: bool,
                             field: fn(&mut crate::core::state::AppSettings) -> &mut bool,
                             cx: &mut Context<Self>| {
            let text = if value { "On" } else { "Off" };
            let mut el = button(id, text)
                .aria_label(format!("{label}: {text}"))
                .aria_toggled(gpui::Toggled::from(value));
            if value {
                el = el
                    .bg(rgb(theme::SUCCESS_BG))
                    .border_color(rgb(theme::SUCCESS));
            }
            el.on_click(cx.listener(move |view, _, _, cx| {
                let v = field(&mut view.settings_draft);
                *v = !*v;
                cx.notify();
            }))
        };

        let playback_section = settings_section("settings.section.playback", "Playback").child(
            card()
                .child(setting_row(
                    "Restore playback position",
                    "Resume from where you left off when reopening the app or a video.",
                    div()
                        .child(toggle_button(
                            "settings.restore_pos_toggle",
                            "Restore playback position",
                            draft.restore_playback_position,
                            |s| &mut s.restore_playback_position,
                            cx,
                        ))
                        .into_any_element(),
                ))
                .child(setting_row(
                    "Autoplay",
                    "Start playing as soon as a video opens.",
                    div()
                        .child(toggle_button(
                            "settings.autoplay_toggle",
                            "Autoplay on open",
                            draft.autoplay_on_open,
                            |s| &mut s.autoplay_on_open,
                            cx,
                        ))
                        .into_any_element(),
                )),
        );

        let downloads_section =
            settings_section("settings.section.downloads", "Downloads").child(
                card()
                    .child(setting_row(
                        "Download folder",
                        "Where downloaded videos are saved.",
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(div().w(px(260.0)).child(self.settings_download_dir.clone()))
                            .child(button("settings.choose_dir", "Choose...").on_click(
                                cx.listener(|view, _, _, cx| view.prompt_download_dir(cx)),
                            ))
                            .into_any_element(),
                    ))
                    .child(setting_row(
                        "Simultaneous downloads",
                        "How many torrents download at the same time.",
                        div()
                            .w(px(96.0))
                            .child(self.settings_max_concurrent.clone())
                            .into_any_element(),
                    ))
                    .child(setting_row(
                        "Resume unfinished downloads",
                        "Continue unfinished downloads when the app opens.",
                        div()
                            .child(toggle_button(
                                "settings.resume_toggle",
                                "Resume downloads on start",
                                draft.resume_downloads_on_start,
                                |s| &mut s.resume_downloads_on_start,
                                cx,
                            ))
                            .into_any_element(),
                    )),
            );

        let network_section = settings_section("settings.section.network", "Network").child(
            card()
                .child(setting_row(
                    "Download speed limit (KB/s)",
                    "Leave empty for unlimited. Applied when a torrent is added.",
                    div()
                        .w(px(140.0))
                        .child(self.settings_dl_limit.clone())
                        .into_any_element(),
                ))
                .child(setting_row(
                    "Upload speed limit (KB/s)",
                    "Leave empty for unlimited. Applied when a torrent is added.",
                    div()
                        .w(px(140.0))
                        .child(self.settings_ul_limit.clone())
                        .into_any_element(),
                )),
        );

        // Search: default category for the Search screen and a shortcut to
        // plugin management (plugins themselves live on their own screen).
        let mut category_chips = div().flex().flex_wrap().items_center().gap_2();
        for category in crate::search::CATEGORIES {
            let active = draft.search_default_category == category;
            let label = match category {
                "all" => "All",
                "anime" => "Anime",
                "books" => "Books",
                "games" => "Games",
                "movies" => "Movies",
                "music" => "Music",
                "pictures" => "Pictures",
                "software" => "Software",
                "tv" => "TV",
                other => other,
            };
            category_chips = category_chips.child(
                chip(
                    format!("settings.search_category.{category}"),
                    label,
                    active,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.settings_draft.search_default_category = category.to_string();
                    cx.notify();
                })),
            );
        }
        let search_section = settings_section("settings.section.search", "Search").child(
            card()
                .child(setting_row(
                    "Default search category",
                    "Pre-selected category on the Search screen.",
                    category_chips.into_any_element(),
                ))
                .child(setting_row(
                    "Search plugins",
                    "Install, enable and remove qBittorrent-compatible search plugins.",
                    div()
                        .child(
                            button("settings.manage_plugins", "Manage plugins…").on_click(
                                cx.listener(|view, _, _, cx| {
                                    view.coordinator
                                        .navigate(crate::core::state::Screen::SearchPlugins);
                                    cx.notify();
                                }),
                            ),
                        )
                        .into_any_element(),
                )),
        );

        // Content: adult visibility, subtitles, artwork rules and metadata enrichment.
        let mut language_chips = div().flex().flex_wrap().items_center().gap_2().child(
            chip(
                "settings.subtitle_lang.none",
                "No preference",
                draft.preferred_subtitle_language.is_none(),
            )
            .on_click(cx.listener(|view, _, _, cx| {
                view.settings_draft.preferred_subtitle_language = None;
                cx.notify();
            })),
        );
        for (code, name) in [
            ("en", "English"),
            ("hi", "Hindi"),
            ("ja", "Japanese"),
            ("es", "Spanish"),
            ("fr", "French"),
            ("de", "German"),
            ("ko", "Korean"),
            ("zh", "Chinese"),
            ("bn", "Bengali"),
        ] {
            let active = draft.preferred_subtitle_language.as_deref() == Some(code);
            language_chips = language_chips.child(
                chip(format!("settings.subtitle_lang.{code}"), name, active).on_click(cx.listener(
                    move |view, _, _, cx| {
                        view.settings_draft.preferred_subtitle_language = Some(code.to_string());
                        cx.notify();
                    },
                )),
            );
        }
        let external_status =
            crate::media::external::ExternalConfig::from_env(draft.external_metadata_enabled)
                .status_line();
        let content_section = settings_section("settings.section.content", "Content & Subtitles")
            .child(
                card()
                    .child(setting_row(
                        "Show adult content",
                        "Include Adult / NSFW classified results in Discover. Hidden by default.",
                        div()
                            .child(toggle_button(
                                "settings.adult_toggle",
                                "Show adult content",
                                draft.show_adult_content,
                                |s| &mut s.show_adult_content,
                                cx,
                            ))
                            .into_any_element(),
                    ))
                    .child(setting_row(
                        "Auto-select subtitles",
                        "Pick the preferred subtitle language automatically when a video plays.",
                        div()
                            .child(toggle_button(
                                "settings.auto_subtitles_toggle",
                                "Auto-select subtitles",
                                draft.auto_subtitles,
                                |s| &mut s.auto_subtitles,
                                cx,
                            ))
                            .into_any_element(),
                    ))
                    .child(setting_row(
                        "Preferred subtitle language",
                        "Used for embedded and external subtitle tracks when subtitles are selected automatically.",
                        language_chips.into_any_element(),
                    ))
                    .child(setting_row(
                        "Video extensions",
                        "Comma-separated list of extensions treated as video files. Leave empty for the defaults.",
                        div()
                            .w(px(360.0))
                            .child(self.settings_video_extensions.clone())
                            .into_any_element(),
                    ))
                    .child(setting_row(
                        "External metadata",
                        "Optional TMDB-compatible lookup for titles, descriptions and posters. Requires TVP_TMDB_API_KEY; disabled by default and never blocks searching.",
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(external_status),
                            )
                            .child(toggle_button(
                                "settings.external_metadata_toggle",
                                "External metadata",
                                draft.external_metadata_enabled,
                                |s| &mut s.external_metadata_enabled,
                                cx,
                            ))
                            .into_any_element(),
                    )),
            );

        let about_section = settings_section("settings.section.about", "About").child(
            card()
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::FONT_MONO)
                        .text_color(rgb(theme::TEXT))
                        .child(format!(
                            "Torrent Video Player {}  •  GPL-2.0-or-later",
                            env!("CARGO_PKG_VERSION")
                        )),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child("Uses system libmpv; no separate player process. Peer connections are direct, so your IP address is visible to peers."),
                ),
        );

        // Changes edit a draft; say so instead of leaving the Save button's
        // effect ambiguous.
        let dirty = draft != self.coordinator.state().settings;
        let save_area =
            if dirty {
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::WARNING))
                            .child("Unsaved changes"),
                    )
                    .child(primary_button("settings.save", "Save changes").on_click(
                        cx.listener(|view, _, _, cx| view.apply_settings_from_inputs(cx)),
                    ))
                    .into_any_element()
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(primary_button("settings.save", "Save changes").on_click(
                        cx.listener(|view, _, _, cx| view.apply_settings_from_inputs(cx)),
                    ))
                    .into_any_element()
            };

        let body = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_3xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT))
                            .child("Settings"),
                    )
                    .child(save_area),
            )
            .child(playback_section)
            .child(downloads_section)
            .child(network_section)
            .child(search_section)
            .child(content_section)
            .child(about_section);

        div()
            .id("settings.screen")
            .role(gpui::Role::Group)
            .aria_label("Settings")
            .accessibility_id("settings.screen")
            .debug_selector(|| "settings.screen".to_string())
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(body)
            .into_any_element()
    }
}
