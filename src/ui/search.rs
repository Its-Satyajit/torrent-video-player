use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{
    ResultInspection, Screen, SearchSort, SearchState, format_bytes, format_date,
};
use crate::media::classify::{ConfidenceBand, confidence_band};
use crate::media::inspect::Inspection;
use crate::search::organize::content_categories;
use crate::search::{CATEGORIES, DiscoverEntry};
use crate::ui::theme;
use crate::ui::widgets::{button, card, chip, empty_state, ghost_button, primary_button};
use gpui::{AnyElement, Context, FontWeight, Window, div, img, prelude::*, px, rgb};

/// Nova category labels shown on the chips; the ids stay the Nova names.
fn category_label(category: &str) -> &'static str {
    match category {
        "all" => "All",
        "anime" => "Anime",
        "books" => "Books",
        "games" => "Games",
        "movies" => "Movies",
        "music" => "Music",
        "pictures" => "Pictures",
        "software" => "Software",
        "tv" => "TV",
        _ => "All",
    }
}

fn format_size(size_bytes: i64) -> String {
    if size_bytes <= 0 {
        "—".to_string()
    } else {
        format_bytes(size_bytes as u64)
    }
}

fn format_count(value: i64) -> String {
    if value < 0 {
        "—".to_string()
    } else {
        value.to_string()
    }
}

/// Small stat used in a result row ("Seeds 12").
fn stat(label: &str, value: String, color: u32) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_1()
        .text_xs()
        .child(
            div()
                .text_color(rgb(theme::TEXT_MUTED))
                .child(format!("{label} ")),
        )
        .child(div().text_color(rgb(color)).child(value))
        .into_any_element()
}

/// Confidence note used on cards and in details: never hides uncertainty.
pub fn confidence_note(confidence: f32) -> Option<&'static str> {
    match confidence_band(confidence) {
        ConfidenceBand::High => None,
        ConfidenceBand::Medium => Some("uncertain"),
        ConfidenceBand::Low => Some("low confidence"),
    }
}

fn subtitle_languages_text(inspection: Option<&Inspection>) -> Option<String> {
    let inspection = inspection?;
    let languages = inspection.subtitle_languages();
    if languages.is_empty() {
        return None;
    }
    let names: Vec<String> = languages
        .iter()
        .map(|code| {
            crate::media::subtitles::language_name(code)
                .unwrap_or(code.as_str())
                .to_string()
        })
        .collect();
    Some(format!("Subtitles: {}", names.join(", ")))
}

impl AppView {
    pub(crate) fn render_search(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let search = self.coordinator.state().search.clone();
        let show_adult = self.coordinator.state().settings.show_adult_content;
        let plugins: Vec<crate::search::InstalledPlugin> = self
            .coordinator
            .search_plugins()
            .iter()
            .filter(|plugin| plugin.last_error.is_none())
            .cloned()
            .collect();
        let enabled_count = plugins.iter().filter(|plugin| plugin.enabled).count();
        let runtime_error = self.coordinator.search_runtime_status().err();
        let summary = self.coordinator.discover_summary();
        let confirmed_count = summary.confirmed;
        let checking_count = summary.checking;

        let mut root = div()
            .id("search.screen")
            .role(gpui::Role::Group)
            .aria_label("Discover")
            .accessibility_id("search.screen")
            .debug_selector(|| "search.screen".to_string())
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .text_3xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT))
                            .child("Discover"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(
                                format!("{enabled_count} of {} plugin(s) enabled", plugins.len()),
                            ))
                            .child(button("search.manage_plugins", "Manage plugins").on_click(
                                cx.listener(|view, _, _, cx| {
                                    view.coordinator.navigate(Screen::SearchPlugins);
                                    cx.notify();
                                }),
                            )),
                    ),
            );

        // --- Query row --------------------------------------------------------
        let running = search.running;
        let mut query_row = div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w_0().child(self.search_input.clone()));
        if running {
            query_row = query_row.child(button("search.cancel", "Cancel").on_click(cx.listener(
                |view, _, _, cx| {
                    view.coordinator.execute(Command::SearchCancel);
                    cx.notify();
                },
            )));
        } else {
            query_row = query_row.child(primary_button("search.submit", "Search").on_click(
                cx.listener(|view, _, _, cx| {
                    let query = view.search_input.read(cx).text().to_string();
                    view.coordinator.execute(Command::SearchSetQuery { query });
                    view.coordinator.execute(Command::SearchRun);
                    cx.notify();
                }),
            ));
        }
        root = root.child(query_row);

        // --- Provider query category chips (what plugins are asked for) -------
        let mut category_row = div().flex().flex_wrap().items_center().gap_2().child(
            div()
                .w(px(64.0))
                .text_xs()
                .text_color(rgb(theme::TEXT_MUTED))
                .child("Ask for"),
        );
        for category in CATEGORIES {
            let label = category_label(category);
            let active = search.category == category;
            category_row = category_row.child(
                chip(format!("search.category.{category}"), label, active).on_click(cx.listener(
                    move |view, _, _, cx| {
                        view.coordinator.execute(Command::SearchSetCategory {
                            category: category.to_string(),
                        });
                        cx.notify();
                    },
                )),
            );
        }
        root = root.child(category_row);

        // --- Provider chips ---------------------------------------------------
        if !plugins.is_empty() {
            let mut provider_row = div().flex().flex_wrap().items_center().gap_2().child(
                div()
                    .w(px(64.0))
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("Source"),
            );
            provider_row = provider_row.child(
                chip("search.engine.all", "All enabled", search.engine.is_none()).on_click(
                    cx.listener(|view, _, _, cx| {
                        view.coordinator
                            .execute(Command::SearchSetEngine { engine: None });
                        cx.notify();
                    }),
                ),
            );
            for plugin in plugins.iter().filter(|plugin| plugin.enabled) {
                let engine = plugin.engine.clone();
                let active = search.engine.as_deref() == Some(plugin.engine.as_str());
                provider_row = provider_row.child(
                    chip(
                        format!("search.engine.{}", plugin.engine),
                        plugin.name.clone(),
                        active,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.coordinator.execute(Command::SearchSetEngine {
                            engine: Some(engine.clone()),
                        });
                        cx.notify();
                    })),
                );
            }
            root = root.child(provider_row);
        }

        // --- Runtime / empty states ------------------------------------------
        if let Some(error) = runtime_error.clone() {
            root = root.child(
                card().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme::DANGER_TEXT))
                                .child("Search plugins are unavailable"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(error),
                        ),
                ),
            );
        } else if plugins.is_empty() {
            root = root.child(empty_state(
                "search.empty_plugins",
                "No search plugins yet",
                "Search plugins are qBittorrent-compatible .py engines. Install one from a URL or a file, then search across your enabled sources.",
                Some(
                    primary_button("search.empty_manage_plugins", "Install search plugins")
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.coordinator.navigate(Screen::SearchPlugins);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
            ));
        }

        // --- Search status ----------------------------------------------------
        if let Some(engine_name) = &search.handoff_pending {
            root = root.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::ACCENT))
                    .child(format!("Fetching torrent through {engine_name}…")),
            );
        }
        if running {
            root = root.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::ACCENT))
                    .child(format!(
                        "Searching {} category…",
                        category_label(&search.category)
                    )),
            );
        }
        for report in &search.reports {
            if let Some(error) = &report.error {
                root = root.child(
                    div()
                        .id(format!("search.error.{}", report.engine))
                        .role(gpui::Role::Status)
                        .aria_label(format!("{} failed", report.engine_name))
                        .accessibility_id(format!("search.error.{}", report.engine))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_3()
                        .rounded(px(theme::RADIUS_MD))
                        .bg(rgb(theme::DANGER_BG))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme::DANGER_TEXT))
                                .child(format!("{} failed", report.engine_name)),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(error.clone()),
                        ),
                );
            }
        }

        // --- Content filters, sort, video-only toggle -------------------------
        if runtime_error.is_none() {
            let mut content_row = div().flex().flex_wrap().items_center().gap_2().child(
                div()
                    .w(px(64.0))
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("Show"),
            );
            for (id, label) in content_categories(show_adult) {
                let active = search.content_category == id;
                content_row = content_row.child(
                    chip(format!("search.content.{id}"), label, active).on_click(cx.listener(
                        move |view, _, _, cx| {
                            view.coordinator.execute(Command::SearchSetContentCategory {
                                category: id.to_string(),
                            });
                            cx.notify();
                        },
                    )),
                );
            }
            root = root.child(content_row);

            let mut sort_row = div().flex().flex_wrap().items_center().gap_2().child(
                div()
                    .w(px(64.0))
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("Sort"),
            );
            for sort in SearchSort::ALL {
                let active = search.sort == *sort;
                sort_row = sort_row.child(
                    chip(
                        format!("search.sort.{}", sort.as_str()),
                        sort.label(),
                        active,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.coordinator.execute(Command::SearchSetSort {
                            sort: sort.as_str().to_string(),
                        });
                        cx.notify();
                    })),
                );
            }
            sort_row = sort_row.child(
                chip(
                    "search.show_all",
                    if search.show_all {
                        "Showing all results"
                    } else {
                        "Video torrents only"
                    },
                    search.show_all,
                )
                .aria_toggled(gpui::Toggled::from(search.show_all))
                .on_click(cx.listener(|view, _, _, cx| {
                    let show_all = !view.coordinator.state().search.show_all;
                    view.coordinator
                        .execute(Command::SearchSetShowAll { show_all });
                    cx.notify();
                })),
            );
            root = root.child(sort_row);
        }

        // --- Inspect progress / summary --------------------------------------
        if !search.results.is_empty() {
            let ok_reports = search
                .reports
                .iter()
                .filter(|r| r.error.is_none() && !r.engine.is_empty())
                .count();
            let mut line = if search.cancelled {
                format!(
                    "{} confirmed video torrent(s) — search cancelled",
                    confirmed_count
                )
            } else {
                format!(
                    "{} confirmed video torrent(s) from {} source(s) in {} ms",
                    confirmed_count, ok_reports, search.elapsed_ms
                )
            };
            if checking_count > 0 {
                line.push_str(&format!(
                    "  •  checking video contents ({}/{})",
                    search.inspect_done, search.inspect_total
                ));
            }
            if summary.no_video > 0 {
                line.push_str(&format!("  •  {} without video", summary.no_video));
            }
            if summary.unavailable > 0 {
                line.push_str(&format!(
                    "  •  {} metadata unavailable",
                    summary.unavailable
                ));
            }
            if summary.hidden_adult > 0 {
                line.push_str(&format!("  •  {} adult hidden", summary.hidden_adult));
            }
            if summary.deferred > 0 {
                line.push_str(&format!("  •  {} not checked yet", summary.deferred));
            }
            let mut summary_row = div().flex().flex_wrap().items_center().gap_3().child(
                div()
                    .id("search.inspect_progress")
                    .role(gpui::Role::Status)
                    .aria_label(line.clone())
                    .accessibility_id("search.inspect_progress")
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(line),
            );
            if summary.deferred > 0 {
                summary_row = summary_row.child(
                    button("search.inspect_more", "Check next results").on_click(cx.listener(
                        |view, _, _, cx| {
                            view.coordinator.execute(Command::SearchInspectMore);
                            cx.notify();
                        },
                    )),
                );
            }
            root = root.child(summary_row);
        }

        // --- Results ----------------------------------------------------------
        let entries: Vec<DiscoverEntry> = summary.entries.clone();
        if !entries.is_empty() {
            let mut list = div().flex().flex_col().gap_2();
            for entry in &entries {
                list = list.child(self.render_search_result(entry, &search, cx));
            }
            root = root.child(list);
        } else if !running
            && let Some(query) = &search.last_query
            && search
                .reports
                .iter()
                .all(|r| r.error.is_none() || r.engine.is_empty())
        {
            if summary.checking > 0 {
                root = root.child(
                    card().child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Checking the video contents of the results…"),
                    ),
                );
            } else if summary.hidden_adult > 0 && summary.entries.is_empty() {
                let body = format!(
                    "{} adult result(s) for “{query}” are hidden. Turn on “Show adult content” under Settings → Content & Subtitles to include them in Discover.",
                    summary.hidden_adult
                );
                root = root.child(empty_state(
                    "search.no_results",
                    "Adult results hidden",
                    body,
                    None,
                ));
            } else {
                let body = if !search.results.is_empty() {
                    format!(
                        "Checked {} result(s) for “{query}”: no torrent with a supported video file was found. Widen the search, another category, or another source.",
                        search.results.len()
                    )
                } else {
                    format!(
                        "Nothing matched “{query}” in this category. Try a different spelling, a broader category, or another source."
                    )
                };
                let title = if !search.results.is_empty() {
                    "No supported video found"
                } else {
                    "No results"
                };
                root = root.child(empty_state("search.no_results", title, body, None));
            }
        }

        root.into_any_element()
    }

    fn render_search_result(
        &mut self,
        entry: &DiscoverEntry,
        search: &SearchState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let index = entry.index;
        let result = &entry.result;
        let link = result.link.clone();
        let link_library = result.link.clone();
        let engine = result.engine.clone();
        let engine_library = result.engine.clone();
        let desc_link = result.desc_link.clone();
        let key = crate::search::organize::result_key(result);
        let key_details = key.clone();
        let link_check = result.link.clone();
        let engine_check = result.engine.clone();
        let magnet = crate::search::is_magnet(&result.link);
        let busy = search.handoff_pending.is_some();

        let inspection = entry.inspection.inspection();
        let title = inspection
            .and_then(|i| i.classification.title.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| {
                if result.name.trim().is_empty() {
                    result.link.clone()
                } else {
                    result.name.clone()
                }
            });
        let show_original =
            !result.name.trim().is_empty() && result.name != title && inspection.is_some();

        // Inspection state line (never claims confirmed video for unchecked results).
        let (state_text, state_color, state_is_error) = match &entry.inspection {
            ResultInspection::Confirmed(_) => ("Video detected".to_string(), theme::SUCCESS, false),
            ResultInspection::Pending => ("Queued for checking…".to_string(), theme::ACCENT, false),
            ResultInspection::Resolving => (
                "Resolving magnet metadata and checking video contents…".to_string(),
                theme::ACCENT,
                false,
            ),
            ResultInspection::Deferred => ("Not checked yet".to_string(), theme::TEXT_MUTED, false),
            ResultInspection::NoVideo(_) => (
                "No supported video found".to_string(),
                theme::DANGER_TEXT,
                true,
            ),
            ResultInspection::Unavailable(message) => (
                format!("Metadata unavailable: {message}"),
                theme::DANGER_TEXT,
                true,
            ),
        };
        let play_enabled = !busy
            && !matches!(
                entry.inspection,
                ResultInspection::NoVideo(_) | ResultInspection::Unavailable(_)
            );

        let mut meta = div().flex().flex_wrap().items_center().gap_3();
        if let Some(inspection) = inspection {
            let classification = &inspection.classification;
            let category_text = match confidence_note(classification.confidence) {
                Some(note) => format!("{} ({note})", classification.primary_category.label()),
                None => classification.primary_category.label().to_string(),
            };
            meta = meta.child(
                div()
                    .px_2()
                    .py_0p5()
                    .rounded_sm()
                    .bg(rgb(theme::SELECTED_BG))
                    .text_xs()
                    .text_color(rgb(theme::ACCENT))
                    .child(category_text),
            );
            if classification.format != crate::media::VideoFormat::Unknown {
                meta = meta.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(classification.format.label()),
                );
            }
            if let Some(year) = classification.year {
                meta = meta.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(year.to_string()),
                );
            }
            if let Some(resolution) = &classification.resolution {
                meta = meta.child(
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .bg(rgb(theme::BG))
                        .text_xs()
                        .text_color(rgb(theme::TEXT))
                        .child(resolution.clone()),
                );
            }
            meta = meta
                .child(stat(
                    "Size",
                    format_bytes(inspection.total_size),
                    theme::TEXT,
                ))
                .child(stat("Seeds", format_count(result.seeds), theme::SUCCESS))
                .child(stat(
                    "Leechers",
                    format_count(result.leech),
                    theme::TEXT_MUTED,
                ));
            if inspection.videos.len() > 1 {
                meta = meta.child(stat(
                    "Videos",
                    inspection.videos.len().to_string(),
                    theme::TEXT_MUTED,
                ));
            }
            if let Some(subtitles) = subtitle_languages_text(Some(inspection)) {
                meta = meta.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(subtitles),
                );
            }
        } else {
            meta = meta
                .child(stat("Size", format_size(result.size_bytes), theme::TEXT))
                .child(stat("Seeds", format_count(result.seeds), theme::SUCCESS))
                .child(stat(
                    "Leechers",
                    format_count(result.leech),
                    theme::TEXT_MUTED,
                ));
        }
        if let Some(timestamp) = result.pub_date {
            meta = meta.child(stat("Added", format_date(timestamp), theme::TEXT_MUTED));
        }
        let provider_text = if entry.provider_count > 1 {
            format!("{} +{} more", result.engine_name, entry.provider_count - 1)
        } else {
            result.engine_name.clone()
        };
        meta = meta.child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_MUTED))
                .child(provider_text),
        );
        meta = meta.child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_MUTED))
                .child(if magnet {
                    "Magnet link"
                } else {
                    "Torrent file via plugin"
                }),
        );

        // Poster (only when validated local artwork exists).
        let preview: AnyElement = match &entry.poster {
            Some(path) => img(path.clone())
                .w(px(92.0))
                .h(px(132.0))
                .rounded(px(theme::RADIUS_MD))
                .object_fit(gpui::ObjectFit::Cover)
                .into_any_element(),
            None => div()
                .w(px(92.0))
                .h(px(132.0))
                .rounded(px(theme::RADIUS_MD))
                .bg(rgb(theme::BG))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    gpui::svg()
                        .path("icons/play.svg")
                        .size_6()
                        .text_color(rgb(theme::BORDER)),
                )
                .into_any_element(),
        };

        let mut actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                primary_button(format!("search.result.{index}.play"), "Play / Stream")
                    .aria_disabled(!play_enabled)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.coordinator.execute(Command::SearchOpenResult {
                            link: link.clone(),
                            engine: engine.clone(),
                            autoplay: true,
                        });
                        cx.notify();
                    })),
            )
            .child(
                button(format!("search.result.{index}.library"), "Add to Library")
                    .aria_disabled(!play_enabled)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.coordinator.execute(Command::SearchOpenResult {
                            link: link_library.clone(),
                            engine: engine_library.clone(),
                            autoplay: false,
                        });
                        cx.notify();
                    })),
            )
            .child(
                button(format!("search.result.{index}.details"), "View Details").on_click(
                    cx.listener(move |view, _, _, cx| {
                        view.coordinator.state_mut().search.details_key = Some(key_details.clone());
                        cx.notify();
                    }),
                ),
            );
        if matches!(entry.inspection, ResultInspection::Deferred) {
            actions = actions.child(
                ghost_button(format!("search.result.{index}.check"), "Check contents").on_click(
                    cx.listener(move |view, _, _, cx| {
                        view.coordinator.execute(Command::SearchInspectResult {
                            link: link_check.clone(),
                            engine: engine_check.clone(),
                        });
                        cx.notify();
                    }),
                ),
            );
        }
        if let Some(desc) = desc_link {
            actions = actions.child(
                ghost_button(format!("search.result.{index}.desc"), "Description").on_click(
                    cx.listener(move |view, _, _, cx| {
                        if let Err(error) = open_in_browser(&desc) {
                            view.coordinator.report_error(error);
                        }
                        cx.notify();
                    }),
                ),
            );
        }

        let mut body = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme::TEXT))
                                    .truncate()
                                    .child(title.clone()),
                            )
                            .when(show_original, |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .truncate()
                                        .child(result.name.clone()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .px_2()
                            .py_0p5()
                            .rounded_sm()
                            .bg(rgb(theme::SELECTED_BG))
                            .text_xs()
                            .text_color(rgb(theme::ACCENT))
                            .child(result.engine_name.clone()),
                    ),
            )
            .child(
                div()
                    .id(format!("search.result.{index}.state"))
                    .role(gpui::Role::Status)
                    .aria_label(state_text.clone())
                    .accessibility_id(format!("search.result.{index}.state"))
                    .text_xs()
                    .text_color(rgb(state_color))
                    .child(state_text),
            )
            .child(meta)
            .child(actions);
        if state_is_error {
            body = body.opacity(0.85);
        }

        div()
            .id(format!("search.result.{index}"))
            .role(gpui::Role::Group)
            .aria_label(title.clone())
            .accessibility_id(format!("search.result.{index}"))
            .flex()
            .gap_3()
            .p_4()
            .rounded(px(theme::RADIUS_LG))
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::ELEVATED))
            .hover(|style| style.border_color(rgb(theme::ACCENT)))
            .child(preview)
            .child(body)
            .into_any_element()
    }
}

/// Open a description page in the user's default browser.
///
/// Only http(s) URLs are handed to the system opener.
pub fn open_in_browser(url: &str) -> Result<(), String> {
    let parsed = url::Url::parse(url).map_err(|e| format!("invalid description URL: {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(format!(
            "unsupported description URL scheme: {}",
            parsed.scheme()
        ));
    }
    #[cfg(target_os = "linux")]
    let opener = "xdg-open";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(target_os = "windows")]
    let opener = "explorer";
    std::process::Command::new(opener)
        .arg(parsed.as_str())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot open the description page: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_counts_render_unknown_values_as_dash() {
        assert_eq!(format_size(-1), "—");
        assert_eq!(format_size(0), "—");
        assert_eq!(format_count(-1), "—");
        assert_eq!(format_count(42), "42");
        assert!(format_size(2048).contains("KB"));
    }

    #[test]
    fn category_labels_cover_every_nova_category() {
        for category in CATEGORIES {
            assert!(!category_label(category).is_empty());
        }
        assert_eq!(category_label("movies"), "Movies");
        assert_eq!(category_label("tv"), "TV");
    }

    #[test]
    fn browser_opener_rejects_non_http_urls() {
        assert!(open_in_browser("javascript:alert(1)").is_err());
        assert!(open_in_browser("file:///etc/passwd").is_err());
        assert!(open_in_browser("not a url").is_err());
    }

    #[test]
    fn confidence_notes_flag_uncertain_classifications() {
        assert_eq!(confidence_note(0.9), None);
        assert_eq!(confidence_note(0.6), Some("uncertain"));
        assert_eq!(confidence_note(0.2), Some("low confidence"));
    }
}
