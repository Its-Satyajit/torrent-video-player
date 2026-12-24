use crate::app::{AppView, DestructiveAction};
use crate::core::commands::Command;
use crate::core::state::{PluginTestState, Screen, format_date};
use crate::search::Reliability;
use crate::search::reliability::MIN_TRUSTED_SAMPLES;
use crate::ui::components;
use crate::ui::layout;
use crate::ui::search::{
    PLUGIN_SOURCE_NOTE, PYTHON_DOWNLOAD_URL, PYTHON_SETUP_BODY, PYTHON_SETUP_TITLE,
    open_in_browser, open_in_file_manager,
};
use crate::ui::theme;
use crate::ui::widgets::{
    button, button_with_icon, danger_button_with_icon, empty_state, ghost_button_with_icon, icon,
    primary_button_with_icon, progress_bar, tooltip_text,
};
use gpui::{
    AnyElement, Context, FontWeight, Role, Toggled, Window, div, prelude::*, px, relative, rgb,
    rgba,
};
use gpui_icons::LucideIcon;
use std::collections::HashMap;

/// Page subtitle: what plugins are for.
pub const PLUGINS_PURPOSE: &str = "Plugins supply search results for Discover. Each plugin is a small third-party Python engine you install and enable here.";

/// Best-known reliability per engine: the `all`-category score when it has
/// samples, otherwise the most-sampled category, ignoring untried rows.
fn best_reliability(rows: Vec<(String, String, Reliability)>) -> HashMap<String, Reliability> {
    let mut best: HashMap<String, (String, Reliability)> = HashMap::new();
    for (engine, category, score) in rows {
        if score.samples == 0 {
            continue;
        }
        match best.get(&engine) {
            Some((known_category, known)) => {
                let prefer = if category == "all" && known_category != "all" {
                    true
                } else {
                    known_category != "all" && score.samples > known.samples
                };
                if prefer {
                    best.insert(engine, (category, score));
                }
            }
            None => {
                best.insert(engine, (category, score));
            }
        }
    }
    best.into_iter()
        .map(|(engine, (_, score))| (engine, score))
        .collect()
}

fn format_latency(latency_ms: u64) -> String {
    if latency_ms >= 1_000 {
        format!("{:.1} s", latency_ms as f64 / 1_000.0)
    } else {
        format!("{latency_ms} ms")
    }
}

/// Desktop column measures for the provider list. The identity column takes
/// the remaining width so provider names stay readable.
const CATEGORIES_COLUMN: f32 = 148.0;
const STATE_COLUMN: f32 = 128.0;
const ACTIONS_COLUMN: f32 = 196.0;

/// Reliability panel: a compact score/trust summary on each installed plugin
/// row, with the outcome breakdown and latency behind a Details toggle.
fn render_reliability(
    engine: &str,
    reliability: Option<Reliability>,
    expanded: bool,
    cx: &mut Context<AppView>,
) -> AnyElement {
    let id = format!("plugins.{engine}.reliability");
    let debug_id = id.clone();
    let panel = div()
        .id(id.clone())
        .role(Role::Label)
        .accessibility_id(id)
        .debug_selector(move || debug_id.clone())
        .flex()
        .flex_col()
        .gap(px(4.0))
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(theme::RADIUS_MD))
        .bg(rgb(theme::elevated()))
        .border_1()
        .border_color(rgba(theme::subtle_border()));
    let Some(score) = reliability else {
        return panel
            .aria_label("Reliability not scored: fills in after your next search")
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::text_muted()))
                            .child("Reliability"),
                    )
                    .child(
                        div()
                            .text_color(rgb(theme::text_muted()))
                            .child("not scored"),
                    ),
            )
            .child(
                div()
                    .h(px(4.0))
                    .w_full()
                    .rounded_full()
                    .bg(rgb(theme::surface_elevated())),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("Fills in after your next search"),
            )
            .into_any_element();
    };

    let fraction = score.score.clamp(0.0, 1.0);
    let color = if score.score >= 0.6 {
        theme::success()
    } else if score.score >= 0.35 {
        theme::warning()
    } else {
        theme::danger_text()
    };
    let trusted = score.trusted();
    let trust_label = if trusted {
        "Trusted".to_string()
    } else {
        format!(
            "Learning {}/{}",
            score.samples.min(MIN_TRUSTED_SAMPLES),
            MIN_TRUSTED_SAMPLES
        )
    };
    let searches = format!(
        "{} search{}",
        score.samples,
        if score.samples == 1 { "" } else { "es" }
    );
    let has_breakdown = score.successes + score.failures > 0;
    let ok_label = format!("{} ok", score.successes);
    let failed_label = format!("{} failed", score.failures);
    let timeout_label = (score.timeouts > 0).then(|| format!("{} timed out", score.timeouts));
    let avg_label =
        (score.latency_ms > 0).then(|| format!("avg {}", format_latency(score.latency_ms)));
    let last_label = (score.last_latency_ms > 0)
        .then(|| format!("last {}", format_latency(score.last_latency_ms)));
    let last_results_label = has_breakdown.then(|| {
        format!(
            "{} last result{}",
            score.last_results,
            if score.last_results == 1 { "" } else { "s" }
        )
    });

    let mut aria_parts = vec![searches.clone()];
    if has_breakdown {
        aria_parts.push(ok_label.clone());
        aria_parts.push(failed_label.clone());
        if let Some(timeouts) = &timeout_label {
            aria_parts.push(timeouts.clone());
        }
    }
    if let Some(avg) = &avg_label {
        aria_parts.push(avg.clone());
    }
    if let Some(last) = &last_label {
        aria_parts.push(last.clone());
    }
    if let Some(last_results) = &last_results_label {
        aria_parts.push(last_results.clone());
    }
    let summary_aria = format!(
        "Reliability {:.0}% ({trust_label}), {searches}",
        score.score * 100.0,
    );
    let details_aria = format!(
        "Reliability {:.0}% ({trust_label}): {}",
        score.score * 100.0,
        aria_parts.join(", ")
    );

    let mut outcomes = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(8.0))
        .gap_y(px(1.0))
        .text_xs()
        .child(div().text_color(rgb(theme::text_muted())).child(searches));
    if has_breakdown {
        outcomes = outcomes
            .child(div().text_color(rgb(theme::success())).child(ok_label))
            .child(
                div()
                    .text_color(rgb(if score.failures > 0 {
                        theme::danger_text()
                    } else {
                        theme::text_muted()
                    }))
                    .child(failed_label),
            );
        if let Some(timeouts) = timeout_label {
            outcomes = outcomes.child(div().text_color(rgb(theme::warning())).child(timeouts));
        }
    }

    let mut performance = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(8.0))
        .gap_y(px(1.0))
        .text_xs()
        .text_color(rgb(theme::text_muted()));
    if let Some(avg) = avg_label {
        performance = performance.child(div().child(avg));
    }
    if let Some(last) = last_label {
        performance = performance.child(div().child(last));
    }
    if let Some(last_results) = last_results_label {
        performance = performance.child(div().child(last_results));
    }

    let toggle_id = format!("plugins.{engine}.reliability_toggle");
    let toggle_engine = engine.to_string();
    let toggle = ghost_button_with_icon(
        toggle_id,
        if expanded { "Hide details" } else { "Details" },
        if expanded {
            LucideIcon::ChevronUp
        } else {
            LucideIcon::ChevronDown
        },
    )
    .tooltip(tooltip_text("Show or hide the reliability breakdown"))
    .on_click(cx.listener(move |view, _, _, cx| {
        if !view.plugins_reliability_open.remove(&toggle_engine) {
            view.plugins_reliability_open.insert(toggle_engine.clone());
        }
        cx.notify();
    }));
    let summary = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .text_xs()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::text_muted()))
                        .child("Reliability"),
                )
                .child(
                    div()
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded(px(theme::RADIUS_SM))
                        .bg(rgb(if trusted {
                            theme::success_bg()
                        } else {
                            theme::warning_bg()
                        }))
                        .text_color(rgb(if trusted {
                            theme::success()
                        } else {
                            theme::warning()
                        }))
                        .child(trust_label),
                )
                .child(
                    div()
                        .font_family(theme::FONT_MONO)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(color))
                        .child(format!("{:.0}%", score.score * 100.0)),
                ),
        )
        .child(toggle);
    let panel = panel.aria_label(summary_aria).child(summary);
    if !expanded {
        return panel.into_any_element();
    }
    let details_id = format!("plugins.{engine}.reliability_details");
    let details_debug = details_id.clone();
    panel
        .child(
            div()
                .id(details_id.clone())
                .role(Role::Group)
                .aria_label(details_aria)
                .accessibility_id(details_id)
                .debug_selector(move || details_debug.clone())
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .h(px(4.0))
                        .w_full()
                        .rounded_full()
                        .bg(rgb(theme::surface_elevated()))
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .w(relative(fraction))
                                .bg(rgb(color)),
                        ),
                )
                .child(outcomes)
                .when(
                    score.latency_ms > 0 || score.last_latency_ms > 0 || has_breakdown,
                    |el| el.child(performance),
                ),
        )
        .into_any_element()
}

/// Manual plugin self-test panel: runs the predefined video-category queries
/// and shows one result line per tested category.
fn render_plugin_test(engine: &str, test: &PluginTestState) -> AnyElement {
    let id = format!("plugins.{engine}.test_result");
    let debug_id = id.clone();
    let mut panel = div()
        .id(id.clone())
        .role(Role::Status)
        .accessibility_id(id)
        .debug_selector(move || debug_id.clone())
        .flex()
        .flex_col()
        .gap(px(4.0))
        .w_full()
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(theme::RADIUS_MD))
        .bg(rgb(theme::elevated()))
        .border_1()
        .border_color(rgba(theme::subtle_border()));

    if test.running {
        return panel
            .aria_label("Testing plugin with predefined video searches")
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child(
                        icon(LucideIcon::LoaderCircle)
                            .size(px(13.0))
                            .text_color(rgb(theme::accent_soft())),
                    )
                    .child("Testing with predefined queries for movies, TV, anime and music…"),
            )
            .into_any_element();
    }

    if let Some(error) = &test.error {
        return panel
            .aria_label(format!("Plugin test failed: {error}"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .text_color(rgb(theme::danger_text()))
                    .child(icon(LucideIcon::CircleAlert).size(px(13.0)))
                    .child(format!("Plugin test failed: {error}")),
            )
            .into_any_element();
    }

    let Some(report) = &test.report else {
        return panel
            .aria_label("Plugin test not run")
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("Plugin test not run"),
            )
            .into_any_element();
    };

    if report.categories.is_empty() {
        return panel
            .aria_label(report.summary())
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child(report.summary()),
            )
            .into_any_element();
    }

    let all_passed = report.all_passed();
    let summary = report.summary();
    panel = panel.aria_label(format!("Plugin test: {summary}")).child(
        div()
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if all_passed {
                theme::success()
            } else {
                theme::danger_text()
            }))
            .child(
                icon(if all_passed {
                    LucideIcon::CircleCheck
                } else {
                    LucideIcon::CircleAlert
                })
                .size(px(13.0)),
            )
            .child(format!(
                "{} of {} category tests answered",
                report.passed_count(),
                report.categories.len()
            )),
    );
    for result in &report.categories {
        let row_id = format!("plugins.{engine}.test.{}", result.category);
        let row_debug = row_id.clone();
        let (text, color) = match &result.error {
            Some(error) => (
                format!(
                    "{} · \"{}\" · failed: {error}",
                    result.category, result.query
                ),
                theme::danger_text(),
            ),
            None => (
                format!(
                    "{} · \"{}\" · {} result{} · {}",
                    result.category,
                    result.query,
                    result.result_count,
                    if result.result_count == 1 { "" } else { "s" },
                    format_latency(result.elapsed_ms)
                ),
                if result.result_count > 0 {
                    theme::success()
                } else {
                    theme::warning()
                },
            ),
        };
        panel = panel.child(
            div()
                .id(row_id.clone())
                .role(Role::Label)
                .aria_label(text.clone())
                .accessibility_id(row_id)
                .debug_selector(move || row_debug.clone())
                .text_xs()
                .font_family(theme::FONT_MONO)
                .text_color(rgb(color))
                .child(text),
        );
    }
    panel.into_any_element()
}

/// Checkbox used by plugin list rows to add/remove a plugin from the bulk
/// selection. Selection is keyed by engine and survives query/filter changes.
fn selection_checkbox(engine: &str, name: &str, checked: bool) -> gpui::Stateful<gpui::Div> {
    let id = format!("plugins.{engine}.select");
    let debug_id = id.clone();
    let box_el = div()
        .id(id.clone())
        .role(Role::CheckBox)
        .aria_label(format!("Select {name}"))
        .aria_toggled(Toggled::from(checked))
        .accessibility_id(id)
        .debug_selector(move || debug_id.clone())
        .flex()
        .items_center()
        .justify_center()
        .size(px(18.0))
        .rounded(px(theme::RADIUS_SM))
        .border_1()
        .border_color(rgb(if checked {
            theme::accent()
        } else {
            theme::border()
        }))
        .bg(rgb(if checked {
            theme::accent()
        } else {
            theme::surface()
        }))
        .cursor_pointer()
        .when(checked, |el| {
            el.child(
                icon(LucideIcon::Check)
                    .size(px(12.0))
                    .text_color(rgb(theme::ink())),
            )
        });
    components::focusable(box_el)
}

/// Plugin list filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PluginsFilter {
    #[default]
    All,
    Enabled,
    Disabled,
}

impl PluginsFilter {
    pub fn matches(self, plugin: &crate::search::InstalledPlugin) -> bool {
        match self {
            Self::All => true,
            Self::Enabled => plugin.enabled,
            Self::Disabled => !plugin.enabled,
        }
    }

    pub fn tabs() -> &'static [(Self, &'static str, &'static str)] {
        &[
            (Self::All, "plugins.filter.all", "All"),
            (Self::Enabled, "plugins.filter.enabled", "Enabled"),
            (Self::Disabled, "plugins.filter.disabled", "Disabled"),
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
        }
    }
}

/// Sort order for the installed plugin list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PluginsSort {
    #[default]
    Name,
    Updated,
    Reliability,
}

impl PluginsSort {
    pub fn options() -> &'static [(Self, &'static str, &'static str)] {
        &[
            (Self::Name, "plugins.sort.name", "Name"),
            (Self::Updated, "plugins.sort.updated", "Updated"),
            (Self::Reliability, "plugins.sort.reliability", "Reliability"),
        ]
    }
}

fn plugin_name_order(
    a: &crate::search::InstalledPlugin,
    b: &crate::search::InstalledPlugin,
) -> std::cmp::Ordering {
    a.name
        .to_lowercase()
        .cmp(&b.name.to_lowercase())
        .then_with(|| a.engine.cmp(&b.engine))
}

fn sort_plugins(
    plugins: &mut [crate::search::InstalledPlugin],
    sort: PluginsSort,
    reliability: &HashMap<String, Reliability>,
) {
    use std::cmp::Ordering;
    match sort {
        PluginsSort::Name => plugins.sort_by(plugin_name_order),
        PluginsSort::Updated => plugins.sort_by(|a, b| {
            b.updated_at
                .cmp(&a.updated_at)
                .then_with(|| plugin_name_order(a, b))
        }),
        PluginsSort::Reliability => plugins.sort_by(|a, b| {
            let score_a = reliability.get(&a.engine).map(|score| score.score);
            let score_b = reliability.get(&b.engine).map(|score| score.score);
            let order = match (score_a, score_b) {
                (Some(a), Some(b)) => b.partial_cmp(&a).unwrap_or(Ordering::Equal),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            };
            order.then_with(|| plugin_name_order(a, b))
        }),
    }
}

fn plugins_scroll(content: impl IntoElement) -> AnyElement {
    div()
        .id("plugins.screen")
        .role(gpui::Role::Group)
        .aria_label("Plugins")
        .accessibility_id("plugins.screen")
        .debug_selector(|| "plugins.screen".to_string())
        .size_full()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .child(content)
        .into_any_element()
}

fn plugin_matches_query(plugin: &crate::search::InstalledPlugin, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    [
        Some(plugin.name.as_str()),
        Some(plugin.engine.as_str()),
        plugin.author.as_deref(),
        plugin.version.as_deref(),
        Some(plugin.site_url.as_str()),
        plugin.source_url.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|value| value.to_lowercase().contains(query))
        || plugin
            .categories
            .iter()
            .any(|category| category.to_lowercase().contains(query))
}

fn setup_step(id: &'static str, number: &'static str, text: &'static str) -> AnyElement {
    let aria = format!("Step {number}: {text}");
    div()
        .id(id)
        .role(Role::Label)
        .aria_label(aria)
        .accessibility_id(id)
        .debug_selector(move || id.to_string())
        .flex()
        .items_start()
        .gap_2()
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(px(18.0))
                .rounded_full()
                .bg(rgb(theme::selected_bg()))
                .text_xs()
                .font_family(theme::FONT_MONO)
                .text_color(rgb(theme::accent_soft()))
                .child(number),
        )
        .child(div().text_xs().text_color(rgb(theme::text())).child(text))
        .into_any_element()
}

fn setup_steps_panel() -> AnyElement {
    div()
        .id("plugins.setup_steps")
        .role(Role::Group)
        .aria_label("Set up search in 3 steps")
        .accessibility_id("plugins.setup_steps")
        .debug_selector(|| "plugins.setup_steps".to_string())
        .flex()
        .flex_col()
        .gap_2()
        .p_4()
        .rounded(px(theme::RADIUS_LG))
        .bg(rgb(theme::surface()))
        .border_1()
        .border_color(rgba(theme::subtle_border()))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::text()))
                .child("Set up search in 3 steps"),
        )
        .child(setup_step(
            "plugins.setup_step.1",
            "1",
            "Find a plugin you trust: a .py search engine supplied by you.",
        ))
        .child(setup_step(
            "plugins.setup_step.2",
            "2",
            "Install it from its direct URL or a .py file above and confirm the trust prompt.",
        ))
        .child(setup_step(
            "plugins.setup_step.3",
            "3",
            "Enable it, then search in Discover.",
        ))
        .child(
            div()
                .id("plugins.setup_example")
                .flex()
                .w_full()
                .pt(px(2.0))
                .child(crate::ui::search::plugin_install_example(
                    "plugins.setup_example.example",
                )),
        )
        .into_any_element()
}

impl AppView {
    pub(crate) fn render_search_plugins(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let viewport_width = window.viewport_size().width.as_f32();
        let compact = viewport_width < 720.0;
        let plugins: Vec<crate::search::InstalledPlugin> =
            self.coordinator.search_plugins().to_vec();
        let installed_engines: std::collections::HashSet<String> =
            plugins.iter().map(|plugin| plugin.engine.clone()).collect();
        self.plugins_selected
            .retain(|engine| installed_engines.contains(engine));
        self.plugins_reliability_open
            .retain(|engine| installed_engines.contains(engine));
        let reliability = best_reliability(self.coordinator.search_reliability());
        let runtime = self.coordinator.search_runtime_status();
        let message = self.coordinator.state().search.plugin_message.clone();
        let progress = self.coordinator.state().search.plugin_progress.clone();
        let installing = progress.is_some();
        let filter = self.plugins_filter;
        let sort = self.plugins_sort;
        let query = self
            .plugins_search_input
            .read(cx)
            .text()
            .trim()
            .to_lowercase();

        let header_actions = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                ghost_button_with_icon(
                    "plugins.open_search",
                    "Browse Discover",
                    LucideIcon::Compass,
                )
                .on_click(cx.listener(|view, _, _, cx| {
                    view.navigate(Screen::Search, cx);
                })),
            )
            .child(
                button_with_icon("plugins.refresh", "Reload plugins", LucideIcon::RotateCw)
                    .tooltip(tooltip_text("Re-read installed plugin files from disk"))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.coordinator.execute(Command::SearchRefreshPlugins);
                        cx.notify();
                    })),
            )
            .child(
                button_with_icon(
                    "plugins.check_updates",
                    "Check for updates",
                    LucideIcon::RefreshCw,
                )
                .tooltip(tooltip_text(
                    "Download newer versions of URL-installed plugins",
                ))
                .on_click(cx.listener(|view, _, _, cx| {
                    view.coordinator.execute(Command::SearchCheckPluginUpdates);
                    cx.notify();
                })),
            )
            .into_any_element();

        let mut content = div()
            .when(compact, |el| {
                el.p(px(layout::CONTENT_PADDING_COMPACT)).gap_5()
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
                "plugins.heading",
                "Plugins",
                PLUGINS_PURPOSE,
                Some(header_actions),
            ));

        // --- Runtime status ---------------------------------------------------
        match &runtime {
            Ok(version) => {
                content = content.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .child(
                            icon(LucideIcon::CircleCheck)
                                .size(px(14.0))
                                .text_color(rgb(theme::success())),
                        )
                        .child(format!("qBittorrent Nova 3 search runtime · {version}")),
                );
            }
            Err(error) => {
                content =
                    content.child(
                        div()
                            .id("plugins.runtime_error")
                            .role(gpui::Role::Status)
                            .aria_label(PYTHON_SETUP_TITLE)
                            .accessibility_id("plugins.runtime_error")
                            .flex()
                            .items_start()
                            .gap_3()
                            .p_4()
                            .rounded(px(theme::RADIUS_LG))
                            .bg(rgb(theme::danger_bg()))
                            .border_1()
                            .border_color(rgba(theme::danger_alpha(0x33)))
                            .child(
                                icon(LucideIcon::CircleAlert)
                                    .size(px(18.0))
                                    .text_color(rgb(theme::danger_text())),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(theme::danger_text()))
                                            .child(PYTHON_SETUP_TITLE),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(theme::text()))
                                            .child(PYTHON_SETUP_BODY),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(theme::FONT_MONO)
                                            .text_color(rgb(theme::text_muted()))
                                            .child(format!("Detail: {error}")),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                button_with_icon(
                                                    "plugins.python_help",
                                                    "Get Python",
                                                    LucideIcon::ExternalLink,
                                                )
                                                .on_click(cx.listener(|view, _, _, cx| {
                                                    if let Err(error) =
                                                        open_in_browser(PYTHON_DOWNLOAD_URL)
                                                    {
                                                        view.coordinator.report_error(error);
                                                        cx.notify();
                                                    }
                                                })),
                                            )
                                            .child(
                                                button_with_icon(
                                                    "plugins.python_recheck",
                                                    "Re-check",
                                                    LucideIcon::RefreshCw,
                                                )
                                                .on_click(cx.listener(|view, _, _, cx| {
                                                    view.coordinator
                                                        .execute(Command::SearchRecheckRuntime);
                                                    cx.notify();
                                                })),
                                            ),
                                    ),
                            ),
                    );
            }
        }

        // --- Trust warning ----------------------------------------------------
        content = content.child(
            div()
                .id("plugins.trust_warning")
                .role(gpui::Role::Status)
                .aria_label("Third-party code warning")
                .accessibility_id("plugins.trust_warning")
                .debug_selector(|| "plugins.trust_warning".to_string())
                .flex()
                .items_start()
                .gap_3()
                .p_4()
                .rounded(px(theme::RADIUS_LG))
                .bg(rgb(theme::warning_bg()))
                .border_1()
                .border_color(rgba(theme::warning_alpha(0x33)))
                .child(
                    icon(LucideIcon::CircleAlert)
                        .size(px(18.0))
                        .text_color(rgb(theme::warning())),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::warning()))
                                .child("Search plugins are third-party Python code"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::text()))
                                .child("Installed plugins run with your user permissions: they can read files you can read and make network requests. They run in a separate process with a timeout and a minimal environment, but this is not a sandbox. Install only plugins from sources you trust."),
                        ),
                ),
        );

        // --- Install panel ----------------------------------------------------
        content = content.child(
            div()
                .id("plugins.install_panel")
                .role(gpui::Role::Group)
                .aria_label("Install a plugin")
                .accessibility_id("plugins.install_panel")
                .flex()
                .flex_col()
                .gap_3()
                .p_4()
                .rounded(px(theme::RADIUS_LG))
                .bg(rgb(theme::surface()))
                .border_1()
                .border_color(rgba(theme::subtle_border()))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::text()))
                                .child("Install a plugin"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::text_muted()))
                                .child(PLUGIN_SOURCE_NOTE),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::text_muted()))
                                .child("Paste one or more direct links to plugin .py files, separated by commas or new lines, or choose a file you downloaded. You will be asked to confirm before anything runs."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .when(compact, |el| el.flex_col().items_start().gap_2())
                        .when(!compact, |el| el.items_center().gap_2())
                        .w_full()
                        .child(
                            div()
                                .when(compact, |el| el.w_full())
                                .when(!compact, |el| el.flex_1().min_w_0())
                                .child(self.plugin_url_input.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    primary_button_with_icon(
                                        "plugins.install_url",
                                        if installing { "Installing…" } else { "Install URLs" },
                                        if installing {
                                            LucideIcon::LoaderCircle
                                        } else {
                                            LucideIcon::Download
                                        },
                                    )
                                    .aria_disabled(installing)
                                    .when(installing, |el| el.opacity(0.6))
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        if view.coordinator.state().search.plugin_progress.is_some() {
                                            return;
                                        }
                                        let input =
                                            view.plugin_url_input.read(cx).text().to_string();
                                        view.request_plugin_install_urls(input, cx);
                                    })),
                                )
                                .child(
                                    button_with_icon(
                                        "plugins.install_file",
                                        "Choose .py file...",
                                        LucideIcon::FolderOpen,
                                    )
                                    .aria_disabled(installing)
                                    .when(installing, |el| el.opacity(0.6))
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        if view.coordinator.state().search.plugin_progress.is_some() {
                                            return;
                                        }
                                        view.prompt_install_plugin_file(cx);
                                    })),
                                ),
                        ),
                ),
        );

        if let Some(progress) = progress {
            let fraction = if progress.total == 0 {
                0.0
            } else {
                (progress.done as f32 / progress.total as f32).clamp(0.0, 1.0)
            };
            let count_label = format!("{} / {}", progress.done, progress.total);
            let mut aria = format!(
                "{}: {} of {}",
                progress.label, progress.done, progress.total
            );
            if !progress.current.is_empty() {
                aria.push_str(&format!(", {}", progress.current));
            }
            let mut panel = div()
                .id("plugins.progress")
                .role(gpui::Role::Status)
                .aria_label(aria)
                .accessibility_id("plugins.progress")
                .debug_selector(|| "plugins.progress".to_string())
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .p_4()
                .rounded(px(theme::RADIUS_LG))
                .bg(rgb(theme::surface()))
                .border_1()
                .border_color(rgba(theme::accent_alpha(0x4D)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .min_w_0()
                                .child(
                                    icon(LucideIcon::LoaderCircle)
                                        .size(px(16.0))
                                        .text_color(rgb(theme::accent_soft())),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(theme::text()))
                                        .child(format!("{}…", progress.label)),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_xs()
                                .font_family(theme::FONT_MONO)
                                .text_color(rgb(theme::text_muted()))
                                .child(count_label),
                        ),
                )
                .child(progress_bar(fraction));
            if !progress.current.is_empty() {
                panel = panel.child(
                    div()
                        .w_full()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .font_family(theme::FONT_MONO)
                        .text_color(rgb(theme::text_muted()))
                        .child(progress.current),
                );
            }
            content = content.child(panel);
        }

        if let Some((text, is_error)) = message {
            content = content.child(
                div()
                    .id("plugins.message")
                    .role(gpui::Role::Status)
                    .aria_label(text.clone())
                    .accessibility_id("plugins.message")
                    .debug_selector(|| "plugins.message".to_string())
                    .w_full()
                    .text_sm()
                    .text_color(rgb(if is_error {
                        theme::danger_text()
                    } else {
                        theme::success()
                    }))
                    .child(text),
            );
        }

        // --- Installed plugins ------------------------------------------------
        if plugins.is_empty() {
            content = content.child(setup_steps_panel());
            content = content.child(empty_state(
                "plugins.empty",
                "No plugins installed",
                "Search plugins are not bundled: find a .py search engine you trust yourself, then install it from its direct URL or a file to start discovering results.",
                Some(
                    ghost_button_with_icon(
                        "plugins.empty_discover",
                        "Browse Discover",
                        LucideIcon::Compass,
                    )
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.navigate(Screen::Search, cx);
                    }))
                    .into_any_element(),
                ),
            ));
            return plugins_scroll(content);
        }

        let mut filtered: Vec<crate::search::InstalledPlugin> = plugins
            .iter()
            .filter(|plugin| filter.matches(plugin) && plugin_matches_query(plugin, &query))
            .cloned()
            .collect();
        sort_plugins(&mut filtered, sort, &reliability);

        let sort_control = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("Sort"),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .p(px(2.0))
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::surface()))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .children(PluginsSort::options().iter().map(|(option, id, label)| {
                        components::segmented_option(*id, *label, sort == *option).on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.plugins_sort = *option;
                                cx.notify();
                            }),
                        )
                    })),
            );
        let toolbar_right = if compact {
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap_3()
                .w_full()
                .child(sort_control)
                .child(div().w_full().child(self.plugins_search_input.clone()))
        } else {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(sort_control)
                .child(div().w(px(230.0)).child(self.plugins_search_input.clone()))
        };
        let toolbar = div()
            .flex()
            .when(compact, |el| el.flex_col().items_start().gap_3())
            .when(!compact, |el| el.items_center().justify_between())
            .gap_4()
            .w_full()
            .child(div().flex().flex_wrap().items_center().gap_3().children(
                PluginsFilter::tabs().iter().map(|(option, id, label)| {
                    let count = plugins.iter().filter(|p| option.matches(p)).count();
                    components::underline_tab(*id, *label, filter == *option, None)
                        .child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(theme::RADIUS_SM))
                                .bg(rgb(theme::elevated()))
                                .text_xs()
                                .font_family(theme::FONT_MONO)
                                .text_color(rgb(theme::text_muted()))
                                .child(count.to_string()),
                        )
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.plugins_filter = *option;
                            cx.notify();
                        }))
                }),
            ))
            .child(toolbar_right);

        content = content.child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .text_size(px(theme::TYPE_SECTION_TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::text()))
                                .child(format!("Installed plugins ({})", plugins.len())),
                        )
                        .when(!query.is_empty() || filter != PluginsFilter::All, |el| {
                            el.child(
                                ghost_button_with_icon(
                                    "plugins.filter_reset",
                                    "Clear filters",
                                    LucideIcon::Eraser,
                                )
                                .on_click(cx.listener(
                                    |view, _, _, cx| {
                                        view.plugins_filter = PluginsFilter::All;
                                        view.plugins_search_input.update(cx, |input, cx| {
                                            input.set_text("", cx);
                                        });
                                        cx.notify();
                                    },
                                )),
                            )
                        }),
                )
                .child(toolbar),
        );

        let filtered_engines: Vec<String> = filtered
            .iter()
            .map(|plugin| plugin.engine.clone())
            .collect();
        let selected_plugins: Vec<(String, String)> = plugins
            .iter()
            .filter(|plugin| self.plugins_selected.contains(&plugin.engine))
            .map(|plugin| (plugin.engine.clone(), plugin.name.clone()))
            .collect();
        let selected_engines: Vec<String> = selected_plugins
            .iter()
            .map(|(engine, _)| engine.clone())
            .collect();
        let selected_names: Vec<String> = selected_plugins
            .iter()
            .map(|(_, name)| name.clone())
            .collect();
        let selected_count = selected_engines.len();
        let selected_visible = filtered
            .iter()
            .filter(|plugin| self.plugins_selected.contains(&plugin.engine))
            .count();
        let all_results_selected = !filtered_engines.is_empty()
            && filtered_engines
                .iter()
                .all(|engine| self.plugins_selected.contains(engine));
        let selection_label = if selected_count == 0 {
            "No plugins selected".to_string()
        } else if selected_count > selected_visible {
            format!(
                "{selected_count} plugin{} selected ({} outside current results)",
                if selected_count == 1 { "" } else { "s" },
                selected_count - selected_visible
            )
        } else {
            format!(
                "{selected_count} plugin{} selected",
                if selected_count == 1 { "" } else { "s" }
            )
        };
        let select_all_label = if all_results_selected {
            "All results selected"
        } else {
            "Select all results"
        };
        let select_all_disabled = filtered_engines.is_empty() || all_results_selected;
        let clear_disabled = selected_count == 0;
        let bulk_disabled = selected_count == 0;
        let select_all_targets = filtered_engines.clone();
        let enable_engines = selected_engines.clone();
        let disable_engines = selected_engines.clone();
        let remove_engines = selected_engines.clone();
        let remove_names = selected_names.clone();
        let selection_bar = div()
            .id("plugins.selection_bar")
            .role(Role::Group)
            .aria_label("Bulk plugin actions")
            .accessibility_id("plugins.selection_bar")
            .debug_selector(|| "plugins.selection_bar".to_string())
            .flex()
            .when(compact, |el| el.flex_col().items_start().gap_3())
            .when(!compact, |el| el.items_center().justify_between())
            .gap_3()
            .w_full()
            .p_3()
            .rounded(px(theme::RADIUS_LG))
            .bg(rgb(theme::surface()))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        ghost_button_with_icon(
                            "plugins.select_all",
                            select_all_label,
                            LucideIcon::ListChecks,
                        )
                        .aria_label(format!(
                            "Select all {} displayed plugin results",
                            filtered_engines.len()
                        ))
                        .aria_disabled(select_all_disabled)
                        .when(select_all_disabled, |el| el.opacity(0.5))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if select_all_targets.is_empty() {
                                return;
                            }
                            for engine in &select_all_targets {
                                view.plugins_selected.insert(engine.clone());
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        ghost_button_with_icon(
                            "plugins.clear_selection",
                            "Clear selection",
                            LucideIcon::X,
                        )
                        .aria_disabled(clear_disabled)
                        .when(clear_disabled, |el| el.opacity(0.5))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.plugins_selected.clear();
                            cx.notify();
                        })),
                    )
                    .child(
                        div()
                            .id("plugins.selection_count")
                            .role(Role::Label)
                            .aria_label(selection_label.clone())
                            .accessibility_id("plugins.selection_count")
                            .debug_selector(|| "plugins.selection_count".to_string())
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(selection_label),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        button_with_icon(
                            "plugins.bulk.enable",
                            "Enable selected",
                            LucideIcon::Check,
                        )
                        .aria_label(format!("Enable {selected_count} selected plugins"))
                        .aria_disabled(bulk_disabled)
                        .when(bulk_disabled, |el| el.opacity(0.5))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if enable_engines.is_empty() {
                                return;
                            }
                            view.coordinator.execute(Command::SearchSetPluginsEnabled {
                                engines: enable_engines.clone(),
                                enabled: true,
                            });
                            cx.notify();
                        })),
                    )
                    .child(
                        button_with_icon(
                            "plugins.bulk.disable",
                            "Disable selected",
                            LucideIcon::Ban,
                        )
                        .aria_label(format!("Disable {selected_count} selected plugins"))
                        .aria_disabled(bulk_disabled)
                        .when(bulk_disabled, |el| el.opacity(0.5))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if disable_engines.is_empty() {
                                return;
                            }
                            view.coordinator.execute(Command::SearchSetPluginsEnabled {
                                engines: disable_engines.clone(),
                                enabled: false,
                            });
                            cx.notify();
                        })),
                    )
                    .child(
                        danger_button_with_icon(
                            "plugins.bulk.remove",
                            "Remove selected",
                            LucideIcon::Trash,
                        )
                        .aria_label(format!("Remove {selected_count} selected plugins"))
                        .aria_disabled(bulk_disabled)
                        .when(bulk_disabled, |el| el.opacity(0.5))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            if remove_engines.is_empty() {
                                return;
                            }
                            view.request_confirmation(
                                DestructiveAction::RemovePlugins {
                                    engines: remove_engines.clone(),
                                    names: remove_names.clone(),
                                },
                                cx,
                            );
                        })),
                    ),
            );
        content = content.child(selection_bar);

        if filtered.is_empty() {
            content = content.child(
                div()
                    .id("plugins.no_matches")
                    .role(gpui::Role::Group)
                    .aria_label("No matching plugins")
                    .accessibility_id("plugins.no_matches")
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .py(px(34.0))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(rgb(theme::surface()))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::text()))
                            .child(format!("No {} plugins match", filter.label())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child("Try a different search or clear the filters."),
                    ),
            );
            return plugins_scroll(content);
        }

        let count = filtered.len();
        let rows: Vec<AnyElement> = filtered
            .iter()
            .enumerate()
            .map(|(index, plugin)| {
                self.render_plugin_row(
                    plugin,
                    reliability.get(&plugin.engine).copied(),
                    compact,
                    index + 1 == count,
                    cx,
                )
            })
            .collect();
        // Column names are stated once above the list and share the row
        // measures, so the state and action columns line up down the list.
        let column_header = (!compact).then(|| {
            let head = |label: &'static str, width: f32, end: bool| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .when(end, |el| el.justify_end())
                    .w(px(width))
                    .text_size(px(theme::TYPE_CAPTION))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::text_muted()))
                    .child(label)
            };
            div()
                .id("plugins.columns")
                .debug_selector(|| "plugins.columns".to_string())
                .flex()
                .items_center()
                .gap(px(12.0))
                .w_full()
                .px(px(16.0))
                .pb(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .flex_1()
                        .min_w_0()
                        .child(div().w(px(20.0)).flex_none())
                        .child(div().w(px(30.0)).flex_none())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(theme::TYPE_CAPTION))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme::text_muted()))
                                .child("Provider"),
                        )
                        .child(head("Categories", CATEGORIES_COLUMN, false))
                        .child(head("State", STATE_COLUMN, false)),
                )
                .child(head("Actions", ACTIONS_COLUMN, true))
        });
        plugins_scroll(
            content
                .when_some(column_header, |el, header| el.child(header))
                .child(
                    div()
                        .id("plugins.list")
                        .role(Role::Group)
                        .aria_label("Installed plugins")
                        .accessibility_id("plugins.list")
                        .debug_selector(|| "plugins.list".to_string())
                        .flex()
                        .flex_col()
                        .w_full()
                        .rounded(px(theme::RADIUS_LG))
                        .bg(rgb(theme::surface()))
                        .border_1()
                        .border_color(rgba(theme::subtle_border()))
                        .overflow_hidden()
                        .children(rows),
                ),
        )
    }

    /// The plugin state chip: one label per real state (enabled, disabled, load
    /// error), each with its own colour and icon so the state never relies on
    /// colour alone. Exposed to accessibility as a status with the full meaning.
    fn plugin_state_chip(
        plugin: &crate::search::InstalledPlugin,
        label: &'static str,
        aria: &'static str,
        background: u32,
        foreground: u32,
        icon_kind: LucideIcon,
    ) -> AnyElement {
        let id = format!("plugins.{}.state", plugin.engine);
        let debug_id = id.clone();
        div()
            .id(id.clone())
            .role(Role::Status)
            .aria_label(aria)
            .accessibility_id(id)
            .debug_selector(move || debug_id.clone())
            .flex()
            .items_center()
            .gap(px(4.0))
            .flex_shrink_0()
            .px(px(7.0))
            .py(px(2.0))
            .rounded(px(theme::RADIUS_SM))
            .bg(rgb(background))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(foreground))
            .child(
                icon(icon_kind)
                    .size(px(11.0))
                    .flex_none()
                    .text_color(rgb(foreground)),
            )
            .child(label)
            .into_any_element()
    }

    fn render_plugin_row(
        &mut self,
        plugin: &crate::search::InstalledPlugin,
        reliability: Option<Reliability>,
        compact: bool,
        last: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let engine = plugin.engine.clone();
        let engine_toggle = plugin.engine.clone();
        let engine_update = plugin.engine.clone();
        let engine_test = plugin.engine.clone();
        let select_engine = plugin.engine.clone();
        let selected = self.plugins_selected.contains(&plugin.engine);
        let plugin_test = self
            .coordinator
            .state()
            .search
            .plugin_tests
            .get(&plugin.engine)
            .cloned();
        let test_running = plugin_test.as_ref().is_some_and(|test| test.running);
        let plugin_name_reset = plugin.name.clone();
        let plugin_name_remove = plugin.name.clone();
        let has_source = plugin.source_url.is_some();
        let row_id = format!("plugins.{}.row", plugin.engine);
        let debug_id = row_id.clone();
        let accessibility_id = row_id.clone();
        // Three separate plugin states, three separate labels: a plugin that
        // failed to load is not "disabled", and a disabled plugin is not an
        // error (spec §8.8).
        let (state_label, state_aria, state_bg, state_fg, state_icon) =
            if plugin.last_error.is_some() {
                (
                    "Load error",
                    "Load error: this plugin did not load",
                    theme::danger_bg(),
                    theme::danger_text(),
                    LucideIcon::CircleAlert,
                )
            } else if plugin.enabled {
                (
                    "Enabled",
                    "Enabled: loaded and included in searches",
                    theme::success_bg(),
                    theme::success(),
                    LucideIcon::CircleCheck,
                )
            } else {
                (
                    "Disabled",
                    "Disabled: loaded but left out of searches",
                    theme::elevated(),
                    theme::text_muted(),
                    LucideIcon::CircleSlash,
                )
            };

        // Quiet provider facts: author, version, site (engine is shown with
        // the title line).
        let mut secondary_text: Vec<String> = Vec::new();
        if let Some(author) = &plugin.author {
            secondary_text.push(author.clone());
        }
        if let Some(version) = &plugin.version {
            secondary_text.push(format!("v{version}"));
        }
        if !plugin.site_url.is_empty() {
            secondary_text.push(plugin.site_url.clone());
        }

        let updated_date = format_date(plugin.updated_at);
        let updated_id = format!("plugins.{}.updated", plugin.engine);
        let updated_debug = updated_id.clone();
        let updated_aria = format!("Last updated {updated_date}");
        let updated_row = div()
            .id(updated_id.clone())
            .role(gpui::Role::Label)
            .aria_label(updated_aria)
            .accessibility_id(updated_id)
            .debug_selector(move || updated_debug.clone())
            .flex()
            .items_center()
            .gap_1()
            .text_xs()
            .child(
                icon(LucideIcon::Clock)
                    .size(px(12.0))
                    .flex_none()
                    .text_color(rgb(theme::accent())),
            )
            .child(div().text_color(rgb(theme::text_muted())).child("Updated"))
            .child(
                div()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::text()))
                    .child(updated_date),
            );

        let installed_date = format_date(plugin.installed_at);
        let installed_id = format!("plugins.{}.installed", plugin.engine);
        let installed_debug = installed_id.clone();
        let installed_row = div()
            .id(installed_id.clone())
            .role(gpui::Role::Label)
            .aria_label(format!("Installed {installed_date}"))
            .accessibility_id(installed_id)
            .debug_selector(move || installed_debug.clone())
            .flex()
            .items_center()
            .gap_1()
            .text_xs()
            .child(
                icon(LucideIcon::Calendar)
                    .size(px(12.0))
                    .flex_none()
                    .text_color(rgb(theme::accent())),
            )
            .child(
                div()
                    .text_color(rgb(theme::text_muted()))
                    .child("Installed"),
            )
            .child(
                div()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::text()))
                    .child(installed_date),
            );

        let source_id = format!("plugins.{}.source", plugin.engine);
        let source_debug = source_id.clone();
        let source_aria = match &plugin.source_url {
            Some(url) => format!("Update source: {url}"),
            None => "Installed from a local file with no update source".to_string(),
        };
        let source_row = div()
            .id(source_id.clone())
            .role(gpui::Role::Label)
            .aria_label(source_aria)
            .accessibility_id(source_id)
            .debug_selector(move || source_debug.clone())
            .flex()
            .items_center()
            .gap_1()
            .w_full()
            .min_w_0()
            .text_xs()
            .child(
                icon(LucideIcon::RefreshCw)
                    .size(px(12.0))
                    .flex_none()
                    .text_color(rgb(theme::accent())),
            );
        let source_row = match &plugin.source_url {
            Some(url) => source_row
                .child(
                    div()
                        .flex_none()
                        .text_color(rgb(theme::text_muted()))
                        .child("Source"),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(theme::FONT_MONO)
                        .text_color(rgb(theme::text()))
                        .child(url.clone()),
                ),
            None => source_row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(rgb(theme::text_muted()))
                    .child("Local file — no update source"),
            ),
        };

        let mut categories_block = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .text_xs()
            .child(
                div()
                    .text_color(rgb(theme::text_muted()))
                    .child("Categories"),
            );
        if plugin.categories.is_empty() {
            categories_block = categories_block.child(
                div()
                    .text_color(rgb(theme::text_muted()))
                    .child("All-category searches only"),
            );
        } else {
            categories_block =
                categories_block.children(plugin.categories.iter().map(|category| {
                    let id = format!("plugins.{}.category.{category}", plugin.engine);
                    let debug_id = id.clone();
                    div()
                        .id(id.clone())
                        .role(gpui::Role::Label)
                        .aria_label(category.clone())
                        .accessibility_id(id)
                        .debug_selector(move || debug_id.clone())
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded(px(theme::RADIUS_SM))
                        .bg(rgb(theme::elevated()))
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .child(category.clone())
                }));
        }

        // Secondary facts keep their existing ids but sit on one quiet line.
        let categories_cell = {
            let mut cell = div()
                .flex()
                .items_center()
                .gap_1()
                .flex_none()
                .w(px(CATEGORIES_COLUMN))
                .overflow_hidden();
            if plugin.categories.is_empty() {
                cell = cell.child(
                    div()
                        .text_size(px(theme::TYPE_CAPTION))
                        .text_color(rgb(theme::text_muted()))
                        .child("All categories"),
                );
            } else {
                for category in plugin.categories.iter().take(2) {
                    cell = cell.child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(theme::RADIUS_SM))
                            .bg(rgb(theme::elevated()))
                            .text_size(px(theme::TYPE_CAPTION))
                            .text_color(rgb(theme::text_muted()))
                            .child(category.clone()),
                    );
                }
                let extra = plugin.categories.len().saturating_sub(2);
                if extra > 0 {
                    cell = cell.child(
                        div()
                            .text_size(px(theme::TYPE_CAPTION))
                            .text_color(rgb(theme::text_muted()))
                            .child(format!("+{extra}")),
                    );
                }
            }
            cell
        };

        let details = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(12.0))
            .gap_y(px(2.0))
            .flex_1()
            .min_w_0()
            .child(updated_row)
            .child(installed_row)
            .child(categories_block)
            .child(source_row);

        let mut info = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_size(px(theme::TYPE_CARD_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::text()))
                    .truncate()
                    .child(plugin.name.clone()),
            )
            .child(
                div()
                    .text_size(px(theme::TYPE_CAPTION))
                    .text_color(rgb(theme::text_muted()))
                    .truncate()
                    .child(format!(
                        "{} · {}",
                        plugin.engine,
                        secondary_text.join(" · ")
                    )),
            );
        if let Some(error) = &plugin.last_error {
            info = info.child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(theme::RADIUS_SM))
                    .bg(rgb(theme::danger_bg()))
                    .text_size(px(theme::TYPE_CAPTION))
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::danger_text()))
                    .child(icon(LucideIcon::CircleAlert).size(px(13.0)))
                    .child(error.clone()),
            );
        }

        let reliability_open = self.plugins_reliability_open.contains(&plugin.engine);
        let reliability_panel =
            render_reliability(&plugin.engine, reliability, reliability_open, cx);
        let reliability_column = div()
            .flex_none()
            .when(compact, |el| el.w_full())
            .when(!compact, |el| el.w(px(236.0)))
            .child(reliability_panel);

        let checkbox = selection_checkbox(&plugin.engine, &plugin.name, selected).on_click(
            cx.listener(move |view, _, _, cx| {
                if !view.plugins_selected.insert(select_engine.clone()) {
                    view.plugins_selected.remove(&select_engine);
                }
                cx.notify();
            }),
        );
        let provider_icon = div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(30.0))
            .flex_shrink_0()
            .rounded(px(theme::RADIUS_MD))
            .bg(rgb(theme::selected_bg()))
            .border_1()
            .border_color(rgba(theme::accent_alpha(0x4D)))
            .child(
                icon(LucideIcon::Plug)
                    .size(px(15.0))
                    .text_color(rgb(theme::accent_soft())),
            );

        // Primary trailing action: the enable/disable switch; removal stays
        // next to it but styled as a destructive icon action.
        let primary_action = button(
            format!("plugins.{}.toggle", plugin.engine),
            if plugin.enabled { "Disable" } else { "Enable" },
        )
        .aria_label(format!(
            "{} {}",
            if plugin.enabled { "Disable" } else { "Enable" },
            plugin.name
        ))
        .aria_toggled(Toggled::from(plugin.enabled))
        .on_click(cx.listener(move |view, _, _, cx| {
            let enabled = view
                .coordinator
                .search_plugins()
                .iter()
                .find(|p| p.engine == engine_toggle)
                .map(|p| !p.enabled)
                .unwrap_or(true);
            view.coordinator.execute(Command::SearchSetPluginEnabled {
                engine: engine_toggle.clone(),
                enabled,
            });
            cx.notify();
        }));
        let remove_action = components::card_icon_action(
            format!("plugins.{}.remove", plugin.engine),
            "Remove",
            LucideIcon::Trash,
            true,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            view.request_confirmation(
                DestructiveAction::RemovePlugin {
                    engine: engine.clone(),
                    name: plugin_name_remove.clone(),
                },
                cx,
            );
        }));

        let primary_actions_row = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(8.0))
            .flex_shrink_0()
            .when(!compact, |el| el.w(px(ACTIONS_COLUMN)))
            .child(primary_action)
            .child(remove_action);

        let secondary_actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .child(
                ghost_button_with_icon(
                    format!("plugins.{}.test", plugin.engine),
                    if test_running { "Testing…" } else { "Test" },
                    LucideIcon::FlaskConical,
                )
                .aria_label(format!(
                    "Test {} with predefined video searches",
                    plugin.name
                ))
                .aria_disabled(test_running)
                .when(test_running, |el| el.opacity(0.6))
                .on_click(cx.listener(move |view, _, _, cx| {
                    if view
                        .coordinator
                        .state()
                        .search
                        .plugin_tests
                        .get(&engine_test)
                        .is_some_and(|test| test.running)
                    {
                        return;
                    }
                    view.coordinator.execute(Command::SearchTestPlugin {
                        engine: engine_test.clone(),
                    });
                    cx.notify();
                })),
            )
            .child(
                ghost_button_with_icon(
                    format!("plugins.{}.folder", plugin.engine),
                    "Open folder",
                    LucideIcon::FolderOpen,
                )
                .aria_label(format!("Open plugin folder for {}", plugin.name))
                .tooltip(tooltip_text(
                    "Open the plugin folder to edit files or add a JSON config",
                ))
                .on_click(cx.listener(move |view, _, _, cx| {
                    let folder = view.coordinator.search_plugins_dir().to_path_buf();
                    if let Err(error) = open_in_file_manager(&folder) {
                        view.coordinator.report_error(error);
                    }
                    cx.notify();
                })),
            )
            .when(has_source, |el| {
                el.child(
                    ghost_button_with_icon(
                        format!("plugins.{}.update", plugin.engine),
                        "Update",
                        LucideIcon::RefreshCw,
                    )
                    .aria_label(format!("Update {} from its source URL", plugin.name))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.coordinator.execute(Command::SearchUpdatePlugin {
                            engine: engine_update.clone(),
                        });
                        cx.notify();
                    })),
                )
            })
            .when(reliability.is_some(), |el| {
                let engine = plugin.engine.clone();
                el.child(
                    ghost_button_with_icon(
                        format!("plugins.{}.reset_score", plugin.engine),
                        "Reset score",
                        LucideIcon::RotateCcw,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.request_confirmation(
                            DestructiveAction::ResetPluginScore {
                                engine: engine.clone(),
                                name: plugin_name_reset.clone(),
                            },
                            cx,
                        );
                    })),
                )
            });

        let test_panel = plugin_test
            .as_ref()
            .map(|test| render_plugin_test(&plugin.engine, test));

        let row = if compact {
            div()
                .id(row_id)
                .role(Role::ListItem)
                .aria_label(plugin.name.clone())
                .accessibility_id(accessibility_id)
                .debug_selector(move || debug_id.clone())
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .px(px(12.0))
                .py(px(10.0))
                .when(!last, |el| {
                    el.border_b_1().border_color(rgba(theme::subtle_border()))
                })
                .hover(|style| style.bg(rgb(theme::surface_elevated())))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(10.0))
                        .w_full()
                        .child(checkbox)
                        .child(provider_icon)
                        .child(info)
                        .child(Self::plugin_state_chip(
                            plugin,
                            state_label,
                            state_aria,
                            state_bg,
                            state_fg,
                            state_icon,
                        )),
                )
                .child(details)
                .child(primary_actions_row)
                .child(secondary_actions)
                .child(reliability_column)
        } else {
            div()
                .id(row_id)
                .role(Role::ListItem)
                .aria_label(plugin.name.clone())
                .accessibility_id(accessibility_id)
                .debug_selector(move || debug_id.clone())
                .flex()
                .flex_col()
                .gap(px(8.0))
                .w_full()
                .px(px(16.0))
                .py(px(10.0))
                .when(!last, |el| {
                    el.border_b_1().border_color(rgba(theme::subtle_border()))
                })
                .hover(|style| style.bg(rgb(theme::surface_elevated())))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .w_full()
                        .child(checkbox)
                        .child(provider_icon)
                        .child(info)
                        .child(categories_cell)
                        .child(div().flex_none().w(px(STATE_COLUMN)).child(
                            Self::plugin_state_chip(
                                plugin,
                                state_label,
                                state_aria,
                                state_bg,
                                state_fg,
                                state_icon,
                            ),
                        ))
                        .child(primary_actions_row),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .w_full()
                        .child(details)
                        .child(secondary_actions)
                        .child(reliability_column),
                )
        };
        let mut row = row;
        if let Some(panel) = test_panel {
            row = row.child(panel);
        }
        row.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(value: f32, samples: u32) -> Reliability {
        Reliability::from_parts(value, samples, 1_000)
    }

    fn installed(engine: &str, name: &str, updated_at: i64) -> crate::search::InstalledPlugin {
        crate::search::InstalledPlugin {
            engine: engine.to_string(),
            name: name.to_string(),
            site_url: String::new(),
            categories: Vec::new(),
            version: None,
            author: None,
            source_url: None,
            enabled: true,
            installed_at: 0,
            updated_at,
            last_error: None,
        }
    }

    #[test]
    fn plugins_sort_by_name_updated_and_reliability() {
        let mut plugins = vec![
            installed("beta", "Beta", 10),
            installed("alpha", "Alpha", 30),
            installed("gamma", "Gamma", 20),
        ];
        let mut reliability = HashMap::new();
        reliability.insert("beta".to_string(), score(0.9, 5));
        reliability.insert("gamma".to_string(), score(0.4, 5));

        sort_plugins(&mut plugins, PluginsSort::Name, &reliability);
        assert_eq!(
            plugins
                .iter()
                .map(|plugin| plugin.engine.as_str())
                .collect::<Vec<_>>(),
            vec!["alpha", "beta", "gamma"]
        );

        sort_plugins(&mut plugins, PluginsSort::Updated, &reliability);
        assert_eq!(
            plugins
                .iter()
                .map(|plugin| plugin.engine.as_str())
                .collect::<Vec<_>>(),
            vec!["alpha", "gamma", "beta"]
        );

        sort_plugins(&mut plugins, PluginsSort::Reliability, &reliability);
        assert_eq!(
            plugins
                .iter()
                .map(|plugin| plugin.engine.as_str())
                .collect::<Vec<_>>(),
            vec!["beta", "gamma", "alpha"],
            "highest score first and unscored plugins last"
        );
    }

    #[test]
    fn best_reliability_prefers_the_all_category_and_ignores_untried_rows() {
        let rows = vec![
            ("engine".to_string(), "movies".to_string(), score(0.9, 9)),
            ("engine".to_string(), "all".to_string(), score(0.6, 2)),
            ("engine".to_string(), "tv".to_string(), score(0.0, 0)),
            ("other".to_string(), "anime".to_string(), score(0.0, 0)),
        ];
        let best = best_reliability(rows);
        assert_eq!(best["engine"].score, 0.6, "the all-category row wins");
        assert!(
            !best.contains_key("other"),
            "an engine with no finished search has no score"
        );
    }

    #[test]
    fn best_reliability_falls_back_to_the_most_sampled_category() {
        let rows = vec![
            ("engine".to_string(), "movies".to_string(), score(0.4, 2)),
            ("engine".to_string(), "tv".to_string(), score(0.8, 7)),
        ];
        let best = best_reliability(rows);
        assert_eq!(best["engine"].score, 0.8);
        assert_eq!(format_latency(1_500), "1.5 s");
        assert_eq!(format_latency(250), "250 ms");
    }

    #[test]
    fn purpose_copy_says_plugins_supply_discover_results_without_links() {
        assert!(PLUGINS_PURPOSE.contains("search results for Discover"));
        assert!(!PLUGINS_PURPOSE.contains("http"));
        assert!(!PLUGINS_PURPOSE.contains("github"));
    }
}
