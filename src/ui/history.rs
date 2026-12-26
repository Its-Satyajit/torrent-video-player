use crate::app::{AppView, DestructiveAction};
use crate::core::state::{HistoryEntry, Screen, format_human_date, format_time};
use crate::ui::components;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{
    button_with_icon, danger_button_with_icon, empty_state, primary_button_with_icon, tooltip_text,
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
    // Torrent stream labels are `torrent name - file path`; the file path is
    // what a viewer recognizes as the filename.
    let file = raw.rsplit(" - ").next().unwrap_or(raw).trim();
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let history = self.coordinator.state().history.clone();
        let compact = window.viewport_size().width.as_f32() < 720.0;

        let has_history = !history.is_empty();
        let history_count = history.len();
        let clear_button = has_history.then(|| {
            danger_button_with_icon("history.clear", "Clear history", LucideIcon::Trash)
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.request_confirmation(
                        DestructiveAction::ClearHistory {
                            count: history_count,
                        },
                        cx,
                    );
                }))
                .into_any_element()
        });
        let content = div()
            .when(compact, |el| {
                el.px(px(layout::CONTENT_PADDING_COMPACT))
                    .py(px(layout::CONTENT_PADDING_COMPACT))
                    .gap(px(20.0))
            })
            .when(!compact, |el| {
                el.px(px(layout::CONTENT_PADDING_X))
                    .py(px(layout::CONTENT_PADDING_Y))
                    .gap(px(layout::SECTION_GAP))
            })
            .flex()
            .flex_col()
            .w_full()
            .flex_shrink_0()
            .child(components::page_header(
                "history.heading",
                "History",
                "Resume videos you have played, including torrents that are no longer in the library.",
                clear_button,
            ));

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

        // Section heading and the entry count share one line above the list.
        let count_text = format!(
            "{} {}",
            history.len(),
            if history.len() == 1 {
                "entry"
            } else {
                "entries"
            }
        );
        let mut list = div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .rounded(px(theme::RADIUS_LG))
            .overflow_hidden()
            .bg(rgb(theme::surface()))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .w_full()
                    .px(px(16.0))
                    .py(px(14.0))
                    .child(
                        div()
                            .id("history.list_heading")
                            .role(gpui::Role::Heading)
                            .aria_label("Watch history")
                            .accessibility_id("history.list_heading")
                            .debug_selector(|| "history.list_heading".to_string())
                            .text_size(px(theme::TYPE_SUBSECTION_TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .child("Watch history"),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TYPE_LABEL))
                            .font_features(theme::tabular_numbers())
                            .text_color(rgb(theme::text_muted()))
                            .child(count_text),
                    ),
            );

        // Column names are stated once above the rows instead of being repeated
        // inside every entry.
        if !compact {
            let head = |label: &'static str, width: Option<f32>, end: bool| {
                let mut el = div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .text_size(px(theme::TYPE_CAPTION))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::text_muted()))
                    .child(label);
                if let Some(width) = width {
                    el = el.w(px(width));
                }
                if end {
                    el = el.justify_end();
                }
                el
            };
            list = list.child(
                div()
                    .id("history.columns")
                    .debug_selector(|| "history.columns".to_string())
                    .flex()
                    .items_center()
                    .gap(px(COLUMN_GAP))
                    .w_full()
                    .px(px(16.0))
                    .pb(px(10.0))
                    .child(div().w(px(THUMB_WIDTH)).flex_none())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(theme::TYPE_CAPTION))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::text_muted()))
                            .child("Title"),
                    )
                    .child(head("Last played", Some(DATE_COLUMN), false))
                    .child(head("Progress", Some(PROGRESS_COLUMN), false))
                    .child(head("Actions", Some(ACTIONS_COLUMN), true)),
            );
        }

        let mut rows = div().flex().flex_col().w_full();
        for (row_index, entry) in history.iter().enumerate() {
            let (display_title, file_name) = self.history_display(entry);
            let entry_click = entry.clone();
            let entry_id = entry.id;
            let entry_title = display_title.clone();
            let title_id = format!("history.entry.{}.title", entry.id);
            let title_debug = title_id.clone();
            let title_aria = display_title.clone();
            let played_aria = format!(
                "{} / {}  •  Last played {}",
                format_time(entry.position),
                format_time(entry.duration),
                format_human_date(entry.last_played_at)
            );
            let played_id = format!("history.entry.{}.last_played", entry.id);
            let played_debug = played_id.clone();
            let date_id = format!("history.entry.{}.date", entry.id);
            let date_debug = date_id.clone();
            let date_text = format_human_date(entry.last_played_at);
            let date_aria = date_text.clone();
            let times_text = format!(
                "{} / {}",
                format_time(entry.position),
                format_time(entry.duration)
            );
            let progress = if entry.duration > 0.0 {
                (entry.position / entry.duration).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            let artwork = self.history_artwork_state(entry);
            let preview: AnyElement = match &artwork {
                crate::core::state::ArtworkState::Ready(path) => img(path.clone())
                    .size_full()
                    .rounded(px(theme::RADIUS_SM))
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                crate::core::state::ArtworkState::Pending => components::artwork_skeleton(
                    if compact { 64.0 } else { 72.0 },
                    if compact { 36.0 } else { 40.0 },
                    theme::RADIUS_SM,
                ),
                crate::core::state::ArtworkState::Unavailable => {
                    components::poster_placeholder(&display_title, LucideIcon::Film, false)
                }
            };
            let title_tooltip = display_title.clone();
            let thumbnail = div()
                .flex_shrink_0()
                .w(px(if compact { 64.0 } else { THUMB_WIDTH }))
                .h(px(if compact { 36.0 } else { THUMB_HEIGHT }))
                .rounded(px(theme::RADIUS_SM))
                .overflow_hidden()
                .bg(rgb(theme::elevated()))
                .border_1()
                .border_color(rgba(theme::subtle_border()))
                .child(preview);
            let identity = div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .flex_1()
                .min_w_0()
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
                            .text_size(px(theme::TYPE_CAPTION))
                            .text_color(rgb(theme::text_muted()))
                            .truncate()
                            .child(file_name),
                    )
                });
            let date_cell = div()
                .id(date_id.clone())
                .role(gpui::Role::Label)
                .aria_label(date_aria)
                .accessibility_id(date_id)
                .debug_selector(move || date_debug.clone())
                .flex_none()
                .when(!compact, |el| el.w(px(DATE_COLUMN)))
                .text_size(px(theme::TYPE_LABEL))
                .font_features(theme::tabular_numbers())
                .text_color(rgb(theme::text_muted()))
                .child(date_text);
            let progress_cell = div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .flex_none()
                .when(!compact, |el| el.w(px(PROGRESS_COLUMN)))
                .when(compact, |el| el.w_full())
                .child(crate::ui::animation::progress::animated_progress_bar(
                    format!("history.progress.{}", entry.id),
                    progress,
                ))
                .child(
                    div()
                        .id(played_id.clone())
                        .role(gpui::Role::Label)
                        .aria_label(played_aria)
                        .accessibility_id(played_id)
                        .debug_selector(move || played_debug.clone())
                        .font_family(theme::FONT_MONO)
                        .font_features(theme::tabular_numbers())
                        .text_size(px(theme::TYPE_CAPTION))
                        .text_color(rgb(theme::text_muted()))
                        .child(times_text),
                );
            let actions = div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .flex_shrink_0()
                .when(!compact, |el| el.w(px(ACTIONS_COLUMN)).justify_end())
                .child(
                    components::card_icon_action(
                        format!("history.entry.{}.remove", entry.id),
                        "Remove",
                        LucideIcon::Trash,
                        true,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.request_confirmation(
                            DestructiveAction::RemoveHistoryEntry {
                                id: entry_id,
                                title: entry_title.clone(),
                            },
                            cx,
                        );
                    })),
                )
                .child(
                    primary_button_with_icon(
                        format!("history.entry.{}.continue", entry.id),
                        "Continue",
                        LucideIcon::Play,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.coordinator.continue_history(&entry_click);
                        cx.notify();
                    })),
                );

            let row = if compact {
                // Narrow window: the row stacks into identity, then viewing
                // information, then the actions, so the title keeps its width.
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .w_full()
                    .px(px(14.0))
                    .py(px(12.0))
                    .when(row_index > 0, |el| {
                        el.border_t_1().border_color(rgba(theme::subtle_border()))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .w_full()
                            .child(thumbnail)
                            .child(identity),
                    )
                    .child(progress_cell)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .w_full()
                            .child(date_cell)
                            .child(actions),
                    )
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap(px(COLUMN_GAP))
                    .w_full()
                    .px(px(16.0))
                    .h(px(ROW_HEIGHT))
                    .when(row_index > 0, |el| {
                        el.border_t_1().border_color(rgba(theme::subtle_border()))
                    })
                    .child(thumbnail)
                    .child(identity)
                    .child(date_cell)
                    .child(progress_cell)
                    .child(actions)
            };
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

/// Fixed desktop measures for the history list; the identity column takes the
/// remaining width so titles stay readable.
const THUMB_WIDTH: f32 = 72.0;
const THUMB_HEIGHT: f32 = 40.0;
const DATE_COLUMN: f32 = 120.0;
const PROGRESS_COLUMN: f32 = 192.0;
const ACTIONS_COLUMN: f32 = 156.0;
const COLUMN_GAP: f32 = 12.0;
const ROW_HEIGHT: f32 = 68.0;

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

        let stream = entry("My.Show.S01 - My.Show.S01E01.1080p.mkv");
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
