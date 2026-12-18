use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{Screen, format_date};
use crate::ui::theme;
use crate::ui::widgets::{button, card, chip, danger_button, empty_state, ghost_button};
use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px, rgb};

impl AppView {
    pub(crate) fn render_search_plugins(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let plugins: Vec<crate::search::InstalledPlugin> =
            self.coordinator.search_plugins().to_vec();
        let runtime = self.coordinator.search_runtime_status();
        let message = self.coordinator.state().search.plugin_message.clone();

        let mut root = div()
            .id("plugins.screen")
            .role(gpui::Role::Group)
            .aria_label("Search plugins")
            .accessibility_id("plugins.screen")
            .debug_selector(|| "plugins.screen".to_string())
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
                            .child("Search plugins"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(ghost_button("plugins.back", "Back to Search").on_click(
                                cx.listener(|view, _, _, cx| {
                                    view.coordinator.navigate(Screen::Search);
                                    cx.notify();
                                }),
                            ))
                            .child(button("plugins.refresh", "Check plugins").on_click(
                                cx.listener(|view, _, _, cx| {
                                    view.coordinator.execute(Command::SearchRefreshPlugins);
                                    cx.notify();
                                }),
                            ))
                            .child(ghost_button("plugins.open_search", "Search").on_click(
                                cx.listener(|view, _, _, cx| {
                                    view.coordinator.navigate(Screen::Search);
                                    cx.notify();
                                }),
                            )),
                    ),
            );

        // --- Runtime status ---------------------------------------------------
        match &runtime {
            Ok(version) => {
                root = root.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(format!("qBittorrent Nova 3 search runtime · {version}")),
                );
            }
            Err(error) => {
                root = root.child(
                    div()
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
                                .child("Search plugins are unavailable"),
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

        // --- Trust warning ----------------------------------------------------
        root = root.child(
            div()
                .id("plugins.trust_warning")
                .role(gpui::Role::Status)
                .aria_label("Third-party code warning")
                .accessibility_id("plugins.trust_warning")
                .flex()
                .flex_col()
                .gap_1()
                .p_4()
                .rounded(px(theme::RADIUS_LG))
                .bg(rgb(theme::WARNING_BG))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::WARNING))
                        .child("Search plugins are third-party Python code"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT))
                        .child("Installed plugins run with your user permissions: they can read files you can read and make network requests. They run in a separate process with a timeout and a minimal environment, but this is not a sandbox. Install only plugins from sources you trust."),
                ),
        );

        // --- Install row ------------------------------------------------------
        root = root.child(
            card()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::TEXT))
                        .child("Install a plugin"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(self.plugin_url_input.clone()),
                        )
                        .child(
                            button("plugins.install_url", "Install from URL…").on_click(
                                cx.listener(|view, _, _, cx| {
                                    let url = view.plugin_url_input.read(cx).text().to_string();
                                    view.request_plugin_install_url(url, cx);
                                }),
                            ),
                        )
                        .child(
                            button("plugins.install_file", "Install .py file…").on_click(
                                cx.listener(|view, _, _, cx| {
                                    view.prompt_install_plugin_file(cx);
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child("Paste a direct link to a plugin .py file, or choose a file you downloaded. You will be asked to confirm before anything runs."),
                ),
        );

        if let Some((text, is_error)) = message {
            root = root.child(
                div()
                    .text_sm()
                    .id("plugins.message")
                    .text_color(rgb(if is_error {
                        theme::DANGER_TEXT
                    } else {
                        theme::SUCCESS
                    }))
                    .child(text),
            );
        }

        // --- Installed plugins ------------------------------------------------
        if plugins.is_empty() {
            root = root.child(empty_state(
                "plugins.empty",
                "No plugins installed",
                "Install a qBittorrent-compatible search plugin (.py) from a URL or from a file to start searching.",
                None,
            ));
            return root.into_any_element();
        }

        let mut list = div().flex().flex_col().gap_2().child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT_MUTED))
                .child(format!("Installed plugins ({})", plugins.len())),
        );
        for plugin in &plugins {
            list = list.child(self.render_plugin_card(plugin, cx));
        }
        root.child(list).into_any_element()
    }

    fn render_plugin_card(
        &mut self,
        plugin: &crate::search::InstalledPlugin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let engine = plugin.engine.clone();
        let engine_toggle = plugin.engine.clone();
        let healthy = plugin.last_error.is_none();
        let mut card_el = card().child(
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
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme::TEXT))
                                .truncate()
                                .child(plugin.name.clone()),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_family(theme::FONT_MONO)
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(plugin.engine.clone()),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(rgb(if healthy {
                            theme::SUCCESS
                        } else {
                            theme::DANGER_TEXT
                        }))
                        .child(if healthy { "Ready" } else { "Load error" }),
                ),
        );
        if !plugin.site_url.is_empty() || plugin.version.is_some() || plugin.author.is_some() {
            let mut meta = div().flex().flex_wrap().items_center().gap_3();
            if let Some(version) = &plugin.version {
                meta = meta.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(format!("v{version}")),
                );
            }
            if let Some(author) = &plugin.author {
                meta = meta.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(author.clone()),
                );
            }
            if !plugin.site_url.is_empty() {
                meta = meta.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .truncate()
                        .child(plugin.site_url.clone()),
                );
            }
            card_el = card_el.child(meta);
        }
        if let Some(source) = &plugin.source_url {
            card_el = card_el.child(
                div()
                    .text_xs()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::TEXT_MUTED))
                    .truncate()
                    .child(source.clone()),
            );
        }
        let mut categories = div().flex().flex_wrap().items_center().gap_2();
        if plugin.categories.is_empty() {
            categories = categories.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("All-category searches only"),
            );
        } else {
            for category in &plugin.categories {
                categories = categories.child(chip(
                    format!("plugins.{}.category.{category}", plugin.engine),
                    category.clone(),
                    false,
                ));
            }
        }
        card_el = card_el.child(categories);
        if let Some(error) = &plugin.last_error {
            card_el = card_el.child(
                div()
                    .text_xs()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::DANGER_TEXT))
                    .child(error.clone()),
            );
        }
        card_el
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(format!(
                                "{} · installed {}",
                                if plugin.enabled {
                                    "Enabled"
                                } else {
                                    "Disabled"
                                },
                                format_date(plugin.installed_at)
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                button(
                                    format!("plugins.{}.toggle", plugin.engine),
                                    if plugin.enabled { "Disable" } else { "Enable" },
                                )
                                .aria_toggled(gpui::Toggled::from(plugin.enabled))
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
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
                                    },
                                )),
                            )
                            .child(
                                danger_button(
                                    format!("plugins.{}.remove", plugin.engine),
                                    "Remove",
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.coordinator.execute(Command::SearchRemovePlugin {
                                            engine: engine.clone(),
                                        });
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            )
            .into_any_element()
    }
}
