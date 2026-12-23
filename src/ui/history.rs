use crate::app::{AppView, DestructiveAction};
use crate::core::state::{HistoryEntry, Screen, format_human_date, format_time};
use crate::ui::components;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{
    button_with_icon, card, danger_button_with_icon, empty_state, primary_button_with_icon,
    progress_bar, tooltip_text,
};
use gpui::{
    AnyElement, Context, FontWeight, ObjectFit, Window, div, img, prelude::*, px, rgb, rgba,
};
use gpui_icons::LucideIcon;

/// Cleaned title and optional secondary file name for a history entry.
pub(crate) fn history_display_title(
    entry: &HistoryEntry,
    media_title: Option<&str>,
) -> (String, Option<String>) {
    let raw = entry.title.trim();
    // Torrent stream labels are `torrent name — file path`; the file path is
    // what a viewer recognizes as the filename.
    let file = raw.rsplit(" — ").next().unwrap_or(raw).trim();
    let cleaned = crate::media::classify::clean_title(file);
    let title = media_title
        .map(str::to_string)
        .or(cleaned)
        .unwrap_or_else(|| raw.to_string());
    let secondary = (!file.is_empty() && file != title).then(|| file.to_string());
    (title, secondary)
}

impl AppView {
    pub(crate) fn render_history(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let history = self.coordinator.state().history.clone();

        let has_history = !history.is_empty();
        let history_count = history.len();
        let content = div()
            .px(px(layout::CONTENT_PADDING_X))
            .py(px(layout::CONTENT_PADDING_Y))
            .flex()
            .flex_col()
            .gap(px(layout::SECTION_GAP))
            .w_full()
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .id("history.heading")
                                    .role(gpui::Role::Heading)
                                    .aria_label("History")
                                    .accessibility_id("history.heading")
                                    .debug_selector(|| "history.heading".to_string())
                                    .text_3xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .child("History"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(theme::text_muted()))
                                    .child("Resume videos you have played, including torrents that are no longer in the library."),
                            ),
                    )
                    .when(has_history, |el| {
                        el.child(
                            danger_button_with_icon(
                                "history.clear",
                                "Clear history",
                                LucideIcon::Trash,
                            )
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.request_confirmation(
                                    DestructiveAction::ClearHistory {
                                        count: history_count,
                                    },
                                    cx,
                                );
                            })),
                        )
                    }),
            );

        if history.is_empty() {
            return history_scroll(content.child(empty_state(
                "history.empty",
                "Nothing played yet",
                "Open a local video or play a torrent, and it will appear here with its saved position.",
                Some(
                    primary_button_with_icon(
                        "history.browse_library",
                        "Browse Library",
                        LucideIcon::Library,
                    )
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.navigate(Screen::Library, cx);
                    }))
                    .into_any_element(),
                ),
            )));
        }

        let mut rows = div().flex().flex_col().w_full();
        let mut list = card().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .id("history.list_heading")
                        .role(gpui::Role::Heading)
                        .aria_label("Watch history")
                        .accessibility_id("history.list_heading")
                        .debug_selector(|| "history.list_heading".to_string())
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::text()))
                        .child("Watch history"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::text_muted()))
                        .child(format!(
                            "{} {}",
                            history.len(),
                            if history.len() == 1 {
                                "entry"
                            } else {
                                "entries"
                            }
                        )),
                ),
        );

        for (row_index, entry) in history.iter().enumerate() {
            let (display_title, file_name) = self.history_display(entry);
            let entry_click = entry.clone();
            let entry_id = entry.id;
            let entry_title = display_title.clone();
            let title_id = format!("history.entry.{}.title", entry.id);
            let title_debug = title_id.clone();
            let title_aria = display_title.clone();
            let played_text = format!(
                "{} / {}  •  Last played {}",
                format_time(entry.position),
                format_time(entry.duration),
                format_human_date(entry.last_played_at)
            );
            let played_id = format!("history.entry.{}.last_played", entry.id);
            let played_debug = played_id.clone();
            let played_aria = played_text.clone();
            let progress = if entry.duration > 0.0 {
                (entry.position / entry.duration).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            let artwork = self.history_artwork(entry);
            let preview: AnyElement = match &artwork {
                Some(path) => img(path.clone())
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                None => components::poster_placeholder(&display_title, LucideIcon::Film, false),
            };
            let title_tooltip = display_title.clone();
            let row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap_4()
                .w_full()
                .py(px(10.0))
                .when(row_index > 0, |el| {
                    el.border_t_1().border_color(rgba(theme::subtle_border()))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex_shrink_0()
                                .w(px(84.0))
                                .h(px(48.0))
                                .rounded(px(theme::RADIUS_SM))
                                .overflow_hidden()
                                .bg(rgb(theme::elevated()))
                                .child(preview),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(
                                    div()
                                        .id(title_id.clone())
                                        .role(gpui::Role::Label)
                                        .aria_label(title_aria)
                                        .accessibility_id(title_id)
                                        .debug_selector(move || title_debug.clone())
                                        .text_size(px(theme::TYPE_BODY))
                                        .text_color(rgb(theme::text()))
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .truncate()
                                        .tooltip(tooltip_text(title_tooltip))
                                        .child(display_title),
                                )
                                .when_some(file_name, |el, file_name| {
                                    let file_id = format!("history.entry.{}.file", entry.id);
                                    let file_debug = file_id.clone();
                                    let file_aria = file_name.clone();
                                    el.child(
                                        div()
                                            .id(file_id.clone())
                                            .role(gpui::Role::Label)
                                            .aria_label(file_aria)
                                            .accessibility_id(file_id)
                                            .debug_selector(move || file_debug.clone())
                                            .font_family(theme::FONT_MONO)
                                            .text_xs()
                                            .text_color(rgb(theme::text_muted()))
                                            .truncate()
                                            .child(file_name),
                                    )
                                })
                                .child(
                                    div()
                                        .id(played_id.clone())
                                        .role(gpui::Role::Label)
                                        .aria_label(played_aria)
                                        .accessibility_id(played_id)
                                        .debug_selector(move || played_debug.clone())
                                        .font_family(theme::FONT_MONO)
                                        .text_xs()
                                        .text_color(rgb(theme::text_muted()))
                                        .child(played_text),
                                )
                                .child(div().max_w(px(320.0)).child(progress_bar(progress))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .flex_shrink_0()
                        .child(
                            components::card_icon_action(
                                format!("history.entry.{}.remove", entry.id),
                                "Remove",
                                LucideIcon::Trash,
                                true,
                            )
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.request_confirmation(
                                        DestructiveAction::RemoveHistoryEntry {
                                            id: entry_id,
                                            title: entry_title.clone(),
                                        },
                                        cx,
                                    );
                                },
                            )),
                        )
                        .child(
                            primary_button_with_icon(
                                format!("history.entry.{}.continue", entry.id),
                                "Continue",
                                LucideIcon::Play,
                            )
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.coordinator.continue_history(&entry_click);
                                    cx.notify();
                                },
                            )),
                        ),
                );
            rows = rows.child(row);
        }
        list = list.child(rows);

        history_scroll(content.child(list).child(div().flex().gap_2().child(
            button_with_icon("history.open_library", "Open Library", LucideIcon::Library).on_click(
                cx.listener(|view, _, _, cx| {
                    view.navigate(Screen::Library, cx);
                }),
            ),
        )))
    }
}

fn history_scroll(content: impl IntoElement) -> AnyElement {
    div()
        .id("history.screen")
        .role(gpui::Role::Group)
        .aria_label("History")
        .accessibility_id("history.screen")
        .debug_selector(|| "history.screen".to_string())
        .size_full()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .child(content)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str) -> HistoryEntry {
        HistoryEntry {
            id: 1,
            torrent_id: None,
            file_index: None,
            title: title.to_string(),
            source_path: None,
            fallback_path: None,
            position: 0.0,
            duration: 0.0,
            last_played_at: 0,
        }
    }

    #[test]
    fn display_title_cleans_filenames_and_keeps_the_file_secondary() {
        let raw = entry("Another.Movie.2021.1080p.mkv");
        assert_eq!(
            history_display_title(&raw, None),
            (
                "Another Movie".to_string(),
                Some("Another.Movie.2021.1080p.mkv".to_string())
            )
        );

        let stream = entry("My.Show.S01 — My.Show.S01E01.1080p.mkv");
        assert_eq!(
            history_display_title(&stream, None),
            (
                "My Show".to_string(),
                Some("My.Show.S01E01.1080p.mkv".to_string())
            )
        );

        let metadata = entry("Another.Movie.2021.1080p.mkv");
        assert_eq!(
            history_display_title(&metadata, Some("The Real Title")),
            (
                "The Real Title".to_string(),
                Some("Another.Movie.2021.1080p.mkv".to_string())
            )
        );

        let plain = entry("First local clip");
        assert_eq!(
            history_display_title(&plain, None),
            ("First local clip".to_string(), None)
        );
    }
}
