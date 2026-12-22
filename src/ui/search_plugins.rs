use crate::app::{AppView, DestructiveAction};
use crate::core::commands::Command;
use crate::core::state::{Screen, format_date};
use crate::search::Reliability;
use crate::search::reliability::MIN_TRUSTED_SAMPLES;
use crate::ui::components;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{
    button, button_with_icon, danger_button_with_icon, empty_state, ghost_button_with_icon, icon,
    primary_button_with_icon,
};
use gpui::{
    AnyElement, Context, FontWeight, Role, Toggled, Window, div, prelude::*, px, relative, rgb,
    rgba,
};
use gpui_icons::LucideIcon;
use std::collections::HashMap;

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

/// Reliability panel: score, trust state, outcome breakdown and latency,
/// shown on each installed plugin card.
fn render_reliability(engine: &str, reliability: Option<Reliability>) -> AnyElement {
    let id = format!("plugins.{engine}.reliability");
    let debug_id = id.clone();
    let panel = div()
        .id(id.clone())
        .role(Role::Label)
        .accessibility_id(id)
        .debug_selector(move || debug_id.clone())
        .flex()
        .flex_col()
        .gap(px(7.0))
        .p_3()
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
    let aria_label = format!(
        "Reliability {:.0}% ({trust_label}): {}",
        score.score * 100.0,
        aria_parts.join(", ")
    );

    let mut outcomes = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(10.0))
        .gap_y(px(2.0))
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
        .gap_x(px(10.0))
        .gap_y(px(2.0))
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

    panel
        .aria_label(aria_label)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .text_xs()
                .child(
                    div()
                        .flex()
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
                        ),
                )
                .child(
                    div()
                        .font_family(theme::FONT_MONO)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(color))
                        .child(format!("{:.0}%", score.score * 100.0)),
                ),
        )
        .child(
            div()
                .h(px(5.0))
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
        )
        .into_any_element()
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
        let reliability = best_reliability(self.coordinator.search_reliability());
        let runtime = self.coordinator.search_runtime_status();
        let message = self.coordinator.state().search.plugin_message.clone();
        let filter = self.plugins_filter;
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
                    view.coordinator.navigate(Screen::Search);
                    cx.notify();
                })),
            )
            .child(
                button_with_icon("plugins.refresh", "Check plugins", LucideIcon::RotateCw)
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
                "Extend your application with additional providers and integrations.",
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
                content = content.child(
                    div()
                        .id("plugins.runtime_error")
                        .role(gpui::Role::Status)
                        .aria_label("Search runtime unavailable")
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
                                .gap_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme::danger_text()))
                                        .child("Search plugins are unavailable"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme::text_muted()))
                                        .child(error.clone()),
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
                                    primary_button_with_icon("plugins.install_url", "Install URLs", LucideIcon::Download)
                                        .on_click(cx.listener(|view, _, _, cx| {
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
                                        .on_click(cx.listener(|view, _, _, cx| {
                                            view.prompt_install_plugin_file(cx);
                                        })),
                                ),
                        ),
                ),
        );

        if let Some((text, is_error)) = message {
            content = content.child(
                div()
                    .id("plugins.message")
                    .role(gpui::Role::Status)
                    .aria_label(text.clone())
                    .accessibility_id("plugins.message")
                    .debug_selector(|| "plugins.message".to_string())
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
            content = content.child(empty_state(
                "plugins.empty",
                "No plugins installed",
                "Install a qBittorrent-compatible search plugin (.py) from a URL or from a file to start discovering results from more sources.",
                Some(
                    ghost_button_with_icon(
                        "plugins.empty_discover",
                        "Browse Discover",
                        LucideIcon::Compass,
                    )
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.coordinator.navigate(Screen::Search);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
            ));
            return plugins_scroll(content);
        }

        let filtered: Vec<crate::search::InstalledPlugin> = plugins
            .iter()
            .filter(|plugin| filter.matches(plugin) && plugin_matches_query(plugin, &query))
            .cloned()
            .collect();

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
            .when(!compact, |el| {
                el.child(div().w(px(250.0)).child(self.plugins_search_input.clone()))
            })
            .when(compact, |el| {
                el.child(div().w_full().child(self.plugins_search_input.clone()))
            });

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
                                .text_lg()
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

        let content_width = viewport_width;
        let horizontal_padding = if compact {
            layout::CONTENT_PADDING_COMPACT * 2.0
        } else {
            layout::CONTENT_PADDING_X * 2.0
        };
        let available = (content_width - horizontal_padding).max(320.0);
        let columns = layout::responsive_columns(content_width, 360.0, 16.0, 4);
        let gap = 16.0;
        let card_width = ((available - gap * (columns.saturating_sub(1) as f32)) / columns as f32)
            .max(300.0)
            .min(available);
        let cards: Vec<AnyElement> = filtered
            .iter()
            .map(|plugin| {
                div()
                    .w(px(card_width))
                    .flex_none()
                    .child(self.render_plugin_card(
                        plugin,
                        reliability.get(&plugin.engine).copied(),
                        cx,
                    ))
                    .into_any_element()
            })
            .collect();
        plugins_scroll(
            content.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_4()
                    .w_full()
                    .children(cards),
            ),
        )
    }

    fn render_plugin_card(
        &mut self,
        plugin: &crate::search::InstalledPlugin,
        reliability: Option<Reliability>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let engine = plugin.engine.clone();
        let engine_toggle = plugin.engine.clone();
        let engine_update = plugin.engine.clone();
        let plugin_name_reset = plugin.name.clone();
        let plugin_name_remove = plugin.name.clone();
        let has_source = plugin.source_url.is_some();
        let healthy = plugin.last_error.is_none();
        let card_id = format!("plugins.{}.card", plugin.engine);
        let debug_id = card_id.clone();
        let accessibility_id = card_id.clone();
        let status = if healthy {
            if plugin.enabled { "Ready" } else { "Disabled" }
        } else {
            "Load error"
        };

        let mut meta = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .text_xs()
            .text_color(rgb(theme::text_muted()));
        if let Some(author) = &plugin.author {
            meta = meta.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(icon(LucideIcon::User).size(px(12.0)))
                    .child(author.clone()),
            );
        }
        if let Some(version) = &plugin.version {
            meta = meta.child(format!("v{version}"));
        }
        if !plugin.site_url.is_empty() {
            meta = meta.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .min_w_0()
                    .child(icon(LucideIcon::Globe).size(px(12.0)))
                    .child(
                        div()
                            .max_w(px(220.0))
                            .truncate()
                            .child(plugin.site_url.clone()),
                    ),
            );
        }

        let mut body = div().flex().flex_col().gap_3().min_w_0().flex_1().child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(38.0))
                                .flex_shrink_0()
                                .rounded(px(theme::RADIUS_MD))
                                .bg(rgb(theme::selected_bg()))
                                .border_1()
                                .border_color(rgba(theme::accent_alpha(0x4D)))
                                .child(
                                    icon(LucideIcon::Plug)
                                        .size(px(18.0))
                                        .text_color(rgb(theme::accent_soft())),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(theme::text()))
                                        .truncate()
                                        .child(plugin.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::FONT_MONO)
                                        .text_color(rgb(theme::text_muted()))
                                        .truncate()
                                        .child(plugin.engine.clone()),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(theme::RADIUS_SM))
                        .bg(if !healthy {
                            rgb(theme::danger_bg())
                        } else if plugin.enabled {
                            rgb(theme::success_bg())
                        } else {
                            rgb(theme::elevated())
                        })
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(if !healthy {
                            theme::danger_text()
                        } else if plugin.enabled {
                            theme::success()
                        } else {
                            theme::text_muted()
                        }))
                        .child(status),
                ),
        );
        if !plugin.site_url.is_empty() || plugin.version.is_some() || plugin.author.is_some() {
            body = body.child(meta);
        }
        let updated_date = format_date(plugin.updated_at);
        let updated_id = format!("plugins.{}.updated", plugin.engine);
        let updated_debug = updated_id.clone();
        let updated_aria = format!("Last updated {updated_date}");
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
            .gap_2()
            .w_full()
            .min_w_0()
            .text_xs()
            .child(
                icon(LucideIcon::RefreshCw)
                    .size(px(13.0))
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
        let updated_row = div()
            .id(updated_id.clone())
            .role(gpui::Role::Label)
            .aria_label(updated_aria)
            .accessibility_id(updated_id)
            .debug_selector(move || updated_debug.clone())
            .flex()
            .items_center()
            .gap_2()
            .text_xs()
            .child(
                icon(LucideIcon::Clock)
                    .size(px(13.0))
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
        let categories_block =
            if plugin.categories.is_empty() {
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("All-category searches only")
            } else {
                div().flex().flex_wrap().items_center().gap_2().children(
                    plugin.categories.iter().map(|category| {
                        let id = format!("plugins.{}.category.{category}", plugin.engine);
                        let debug_id = id.clone();
                        div()
                            .id(id.clone())
                            .role(gpui::Role::Label)
                            .aria_label(category.clone())
                            .accessibility_id(id)
                            .debug_selector(move || debug_id.clone())
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(theme::RADIUS_SM))
                            .bg(rgb(theme::elevated()))
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(category.clone())
                    }),
                )
            };
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded(px(theme::RADIUS_MD))
                .bg(rgb(theme::bg()))
                .border_1()
                .border_color(rgba(theme::subtle_border()))
                .child(updated_row)
                .child(source_row)
                .child(categories_block),
        );
        body = body.child(render_reliability(&plugin.engine, reliability));
        if let Some(error) = &plugin.last_error {
            body = body.child(
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .p_2()
                    .rounded(px(theme::RADIUS_SM))
                    .bg(rgb(theme::danger_bg()))
                    .text_xs()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::danger_text()))
                    .child(icon(LucideIcon::CircleAlert).size(px(13.0)))
                    .child(error.clone()),
            );
        }

        let footer = div()
            .flex()
            .flex_col()
            .gap_3()
            .pt_3()
            .border_t_1()
            .border_color(rgba(theme::subtle_border()))
            .child({
                let installed_id = format!("plugins.{}.installed", plugin.engine);
                let installed_debug = installed_id.clone();
                let installed_date = format_date(plugin.installed_at);
                div()
                    .id(installed_id.clone())
                    .role(gpui::Role::Label)
                    .aria_label(format!("Installed {installed_date}"))
                    .accessibility_id(installed_id)
                    .debug_selector(move || installed_debug.clone())
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child(
                        icon(LucideIcon::Calendar)
                            .size(px(12.0))
                            .text_color(rgb(theme::text_muted())),
                    )
                    .child(format!("Installed {installed_date}"))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .w_full()
                    .when(has_source, |el| {
                        el.child(
                            button_with_icon(
                                format!("plugins.{}.update", plugin.engine),
                                "Update",
                                LucideIcon::RefreshCw,
                            )
                            .aria_label(format!("Update {} from its source URL", plugin.name))
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.coordinator.execute(Command::SearchUpdatePlugin {
                                        engine: engine_update.clone(),
                                    });
                                    cx.notify();
                                },
                            )),
                        )
                    })
                    .child(
                        button(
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
                        })),
                    )
                    .when(reliability.is_some(), |el| {
                        let engine = plugin.engine.clone();
                        el.child(
                            ghost_button_with_icon(
                                format!("plugins.{}.reset_score", plugin.engine),
                                "Reset score",
                                LucideIcon::RotateCcw,
                            )
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.request_confirmation(
                                        DestructiveAction::ResetPluginScore {
                                            engine: engine.clone(),
                                            name: plugin_name_reset.clone(),
                                        },
                                        cx,
                                    );
                                },
                            )),
                        )
                    })
                    .child(
                        danger_button_with_icon(
                            format!("plugins.{}.remove", plugin.engine),
                            "Remove",
                            LucideIcon::Trash,
                        )
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.request_confirmation(
                                DestructiveAction::RemovePlugin {
                                    engine: engine.clone(),
                                    name: plugin_name_remove.clone(),
                                },
                                cx,
                            );
                        })),
                    ),
            );

        div()
            .id(card_id)
            .role(gpui::Role::Group)
            .aria_label(plugin.name.clone())
            .accessibility_id(accessibility_id)
            .debug_selector(move || debug_id.clone())
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .p_4()
            .rounded(px(theme::RADIUS_LG))
            .bg(rgb(theme::surface()))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .hover(|style| style.border_color(rgba(theme::accent_alpha(0x66))))
            .child(body)
            .child(footer)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(value: f32, samples: u32) -> Reliability {
        Reliability::from_parts(value, samples, 1_000)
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
}
