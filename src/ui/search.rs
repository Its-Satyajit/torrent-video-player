use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{Screen, SearchState, format_bytes, format_date};
use crate::search::{CATEGORIES, SearchResult};
use crate::ui::theme;
use crate::ui::widgets::{button, card, chip, empty_state, ghost_button, primary_button};
use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px, rgb};

/// Category labels shown on the chips; the ids stay the Nova category names.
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

impl AppView {
    pub(crate) fn render_search(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let search = self.coordinator.state().search.clone();
        let plugins: Vec<crate::search::InstalledPlugin> = self
            .coordinator
            .search_plugins()
            .iter()
            .filter(|plugin| plugin.last_error.is_none())
            .cloned()
            .collect();
        let enabled_count = plugins.iter().filter(|plugin| plugin.enabled).count();
        let runtime_error = self.coordinator.search_runtime_status().err();

        let mut root = div()
            .id("search.screen")
            .role(gpui::Role::Group)
            .aria_label("Search")
            .accessibility_id("search.screen")
            .debug_selector(|| "search.screen".to_string())
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_5()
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
                            .child("Search"),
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

        // --- Category chips ---------------------------------------------------
        let mut category_row = div().flex().flex_wrap().items_center().gap_2().child(
            div()
                .w(px(64.0))
                .text_xs()
                .text_color(rgb(theme::TEXT_MUTED))
                .child("Category"),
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
        if let Some(error) = runtime_error {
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
            return root.into_any_element();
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

        // --- Results ----------------------------------------------------------
        if !search.results.is_empty() {
            let ok_reports: Vec<_> = search
                .reports
                .iter()
                .filter(|r| r.error.is_none() && !r.engine.is_empty())
                .collect();
            let summary = if search.cancelled {
                format!(
                    "Showing {} result(s) — search cancelled",
                    search.results.len()
                )
            } else {
                format!(
                    "{} result(s) from {} source(s) in {} ms",
                    search.results.len(),
                    ok_reports.len(),
                    search.elapsed_ms
                )
            };
            let mut list = div().flex().flex_col().gap_2().child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(summary),
            );
            for (index, result) in search.results.iter().enumerate() {
                list = list.child(self.render_search_result(index, result, &search, cx));
            }
            root = root.child(list);
        } else if !running
            && let Some(query) = &search.last_query
            && search
                .reports
                .iter()
                .all(|r| r.error.is_none() || r.engine.is_empty())
        {
            root = root.child(empty_state(
                "search.no_results",
                "No results",
                format!("Nothing matched “{query}” in this category. Try a different spelling, a broader category, or another source."),
                None,
            ));
        }

        root.into_any_element()
    }

    fn render_search_result(
        &mut self,
        index: usize,
        result: &SearchResult,
        search: &SearchState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let link = result.link.clone();
        let link_library = result.link.clone();
        let engine = result.engine.clone();
        let engine_library = result.engine.clone();
        let desc_link = result.desc_link.clone();
        let magnet = crate::search::is_magnet(&result.link);
        let busy = search.handoff_pending.is_some();

        let title = if result.name.trim().is_empty() {
            result.link.clone()
        } else {
            result.name.clone()
        };
        let mut meta = div().flex().flex_wrap().items_center().gap_3();
        meta = meta
            .child(stat("Size", format_size(result.size_bytes), theme::TEXT))
            .child(stat("Seeds", format_count(result.seeds), theme::SUCCESS))
            .child(stat(
                "Leechers",
                format_count(result.leech),
                theme::TEXT_MUTED,
            ));
        if let Some(timestamp) = result.pub_date {
            meta = meta.child(stat("Added", format_date(timestamp), theme::TEXT_MUTED));
        }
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

        let mut actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                primary_button(format!("search.result.{index}.play"), "Play / Stream")
                    .aria_disabled(busy)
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
                button(format!("search.result.{index}.library"), "Add to Library").on_click(
                    cx.listener(move |view, _, _, cx| {
                        view.coordinator.execute(Command::SearchOpenResult {
                            link: link_library.clone(),
                            engine: engine_library.clone(),
                            autoplay: false,
                        });
                        cx.notify();
                    }),
                ),
            );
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

        div()
            .id(format!("search.result.{index}"))
            .role(gpui::Role::Group)
            .aria_label(title.clone())
            .accessibility_id(format!("search.result.{index}"))
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .rounded(px(theme::RADIUS_LG))
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::ELEVATED))
            .hover(|style| style.border_color(rgb(theme::ACCENT)))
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
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::TEXT))
                            .truncate()
                            .child(title),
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
            .child(meta)
            .child(actions)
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
}
