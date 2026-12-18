use crate::app::AppView;
use crate::ui::widgets::{button, card, primary_button};
use gpui::{AnyElement, Context, FontWeight, Stateful, Window, div, prelude::*, rgb};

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
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_MUTED))
                .child(title),
        )
}

impl AppView {
    pub(crate) fn render_settings(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let draft = self.settings_draft.clone();

        let toggle_button = |id: &'static str,
                             label: &'static str,
                             value: bool,
                             field: fn(&mut crate::core::state::AppSettings) -> &mut bool,
                             cx: &mut Context<Self>| {
            let text = format!("{label}: {}", if value { "On" } else { "Off" });
            let mut el = button(id, text).aria_toggled(gpui::Toggled::from(value));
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

        let general_section = settings_section("settings.section.general", "General").child(
            card().child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().child("Download directory"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(self.settings_download_dir.clone()),
                            )
                            .child(button("settings.choose_dir", "Choose...").on_click(
                                cx.listener(|view, _, _, cx| view.prompt_download_dir(cx)),
                            )),
                    ),
            ),
        );

        let downloads_section = settings_section("settings.section.downloads", "Downloads").child(
            card()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_sm().child("Max concurrent downloads"))
                        .child(self.settings_max_concurrent.clone()),
                )
                .child(div().flex().flex_wrap().gap_2().child(toggle_button(
                    "settings.resume_toggle",
                    "Resume downloads on start",
                    draft.resume_downloads_on_start,
                    |s| &mut s.resume_downloads_on_start,
                    cx,
                ))),
        );

        let network_section = settings_section("settings.section.network", "Network")
            .child(
                card()
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .flex_1()
                                    .child(div().text_sm().child("Download speed limit (KB/s)"))
                                    .child(self.settings_dl_limit.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .flex_1()
                                    .child(div().text_sm().child("Upload speed limit (KB/s)"))
                                    .child(self.settings_ul_limit.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(
                                "Speed limits are applied when a torrent is added. Changes to the queue limit take effect immediately.",
                            ),
                    ),
            );

        let playback_section = settings_section("settings.section.playback", "Playback").child(
            card().child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(toggle_button(
                        "settings.restore_pos_toggle",
                        "Restore playback position",
                        draft.restore_playback_position,
                        |s| &mut s.restore_playback_position,
                        cx,
                    ))
                    .child(toggle_button(
                        "settings.autoplay_toggle",
                        "Autoplay on open",
                        draft.autoplay_on_open,
                        |s| &mut s.autoplay_on_open,
                        cx,
                    )),
            ),
        );

        let about_section = settings_section("settings.section.about", "About").child(
            card()
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::FONT_MONO)
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(format!(
                            "Torrent Video Player {}  •  Licence: GPL-2.0-or-later",
                            env!("CARGO_PKG_VERSION")
                        )),
                )
                .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(
                    "Video playback uses system libmpv; no separate player process is launched.",
                )),
        );

        let body = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Settings"),
                    )
                    .child(primary_button("settings.save", "Save Settings").on_click(
                        cx.listener(|view, _, _, cx| view.apply_settings_from_inputs(cx)),
                    )),
            )
            .child(general_section)
            .child(downloads_section)
            .child(network_section)
            .child(playback_section)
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
