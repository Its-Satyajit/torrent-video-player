use crate::app::{AppView, SearchSubmit};
use crate::core::commands::Command;
use crate::core::state::DEFAULT_MIN_SEEDERS;
use crate::core::state::RESULT_PAGE_SIZE;
use crate::core::state::{
    DiscoverAudioLanguage, DiscoverSizeFilter, Screen, SearchChrome, SearchSort,
};
use crate::search::organize::content_categories;
use crate::search::{DiscoverSummary, InstalledPlugin};
use crate::ui::components;
use crate::ui::discover_card::render_discover_skeleton_row;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{button_with_icon, icon, tooltip_text};
use gpui::{
    AnyElement, Context, FontWeight, Role, ScrollHandle, ScrollWheelEvent, Stateful, Window, div,
    linear_color_stop, linear_gradient, prelude::*, px, rgb, rgba, uniform_list,
};
use gpui_icons::LucideIcon;

/// Explains the plugin-free default: the app ships no search engine, does not
/// recommend one and does not link to any plugin directory. Users supply
/// their own trusted plugin URL or file.
pub const PLUGIN_SOURCE_NOTE: &str = "Search plugins are small .py search engines supplied by you: the app does not include, recommend or link to any. Find a plugin you trust yourself, then install it from its direct URL or a file you downloaded.";
pub const PYTHON_DOWNLOAD_URL: &str = "https://www.python.org/downloads/";
pub const PYTHON_SETUP_TITLE: &str = "Search needs Python 3.13 or newer";
pub const PYTHON_SETUP_BODY: &str = "Search plugins are small Python engines you choose and install yourself - none come bundled with the app. Install Python 3.13 or newer from python.org or your package manager (for example: sudo apt install python3.13), then choose Re-check.";

/// Minimum seeder preset options shown in the advanced filter drawer.
const MIN_SEEDER_OPTIONS: [(i64, &str); 7] = [
    (0, "Any"),
    (1, "1+"),
    (5, "5+"),
    (10, "10+"),
    (25, "25+"),
    (50, "50+"),
    (100, "100+"),
];

/// Nova category labels; the ids stay the Nova names. Discover categories use
/// the shared definition so Settings and Discover can never disagree.
fn category_label(category: &str) -> &'static str {
    if let Some(option) = crate::search::discover_category(category) {
        return option.label;
    }
    match category {
        "books" => "Books",
        "games" => "Games",
        "pictures" => "Pictures",
        "software" => "Software",
        _ => "All",
    }
}

/// Enabled-source filter search only appears once the list is too long to
/// scan as a plain chip row.
const SOURCE_SEARCH_THRESHOLD: usize = 8;

fn source_matches(plugin: &InstalledPlugin, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return true;
    }
    let name = plugin.name.to_lowercase();
    let engine = plugin.engine.to_lowercase();
    query
        .split_whitespace()
        .all(|term| name.contains(term) || engine.contains(term))
}

fn format_thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn source_count_label(enabled: usize, total: usize) -> String {
    let noun = if total == 1 { "source" } else { "sources" };
    if enabled == total {
        format!("{enabled} {noun} enabled")
    } else {
        format!("{enabled} of {total} {noun} enabled")
    }
}

/// Plain-language status for the results summary. Never includes an engine
/// count or elapsed time, and never contradicts the enabled-source label.
fn discover_summary_line(search: &SearchChrome, summary: &DiscoverSummary) -> String {
    let torrent_word = if summary.confirmed == 1 {
        "torrent"
    } else {
        "torrents"
    };
    let mut line = if search.cancelled {
        if summary.confirmed > 0 {
            format!(
                "Search cancelled · {} video {} found",
                summary.confirmed, torrent_word
            )
        } else {
            "Search cancelled".to_string()
        }
    } else if summary.confirmed > 0 {
        format!("{} video {} found", summary.confirmed, torrent_word)
    } else if summary.checking > 0 || summary.deferred > 0 {
        "No video torrents yet".to_string()
    } else {
        "No video torrents found".to_string()
    };
    let mut clauses: Vec<String> = Vec::new();
    if summary.checking > 0 {
        clauses.push(format!(
            "checking {}/{}",
            search.inspect_done, search.inspect_total
        ));
    }
    if summary.no_video > 0 {
        clauses.push(format!("{} without video", summary.no_video));
    }
    if summary.unavailable > 0 {
        clauses.push(format!("{} unavailable", summary.unavailable));
    }
    if summary.hidden_adult > 0 {
        clauses.push(format!(
            "{} adult hidden",
            format_thousands(summary.hidden_adult)
        ));
    }
    if summary.deferred > 0 {
        clauses.push(format!(
            "{} not checked",
            format_thousands(summary.deferred)
        ));
    }
    if !clauses.is_empty() {
        line.push_str(" · ");
        line.push_str(&clauses.join(" · "));
    }
    line
}

/// Number of advanced filters differing from their defaults, used for the
/// Filters button badge and active state.
fn active_filter_count(search: &SearchChrome) -> usize {
    let mut count = 0;
    if search.engine.is_some() {
        count += 1;
    }
    if search.content_category != "all" {
        count += 1;
    }
    if search.min_seeders != DEFAULT_MIN_SEEDERS {
        count += 1;
    }
    if search.size_filter != DiscoverSizeFilter::Any {
        count += 1;
    }
    if search.audio_language != DiscoverAudioLanguage::Any {
        count += 1;
    }
    if search.sort != SearchSort::Recommended {
        count += 1;
    }
    if search.show_all {
        count += 1;
    }
    count
}

fn filter_option(id: String, label: impl Into<String>, active: bool) -> Stateful<gpui::Div> {
    let label = label.into();
    let debug_id = id.clone();
    let mut el = div()
        .id(id.clone())
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_selected(active)
        .aria_toggled(gpui::Toggled::from(active))
        .accessibility_id(id)
        .debug_selector(move || debug_id.clone())
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(7.0))
        .border_1()
        .text_xs()
        .cursor_pointer();
    if active {
        el = el
            .flex()
            .items_center()
            .gap(px(5.0))
            .bg(rgba(theme::accent_alpha(0x2E)))
            .border_color(rgba(theme::accent_alpha(0x99)))
            .text_color(rgb(theme::text()))
            .font_weight(FontWeight::MEDIUM)
            .child(
                icon(LucideIcon::Check)
                    .size(px(12.0))
                    .text_color(rgb(theme::accent())),
            )
            .child(label);
    } else {
        el = el
            .bg(rgb(theme::elevated()))
            .border_color(rgb(theme::border()))
            .text_color(rgb(theme::text_muted()))
            .hover(|style| {
                style
                    .bg(rgb(theme::surface_elevated()))
                    .text_color(rgb(theme::text()))
            })
            .child(label);
    }
    components::focusable(el)
}

fn filter_group(title: &'static str, options: Vec<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::text_muted()))
                .child(title),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .children(options),
        )
        .into_any_element()
}

fn search_scroll(
    content: impl IntoElement,
    scroll: &ScrollHandle,
    on_wheel: WheelListener,
) -> AnyElement {
    let on_wheel = move |event: &ScrollWheelEvent, window: &mut Window, app: &mut gpui::App| {
        on_wheel(event, window, app)
    };
    div()
        .id("search.screen")
        .role(Role::Group)
        .aria_label("Discover")
        .accessibility_id("search.screen")
        .debug_selector(|| "search.screen".to_string())
        .size_full()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(scroll)
        .on_scroll_wheel(on_wheel)
        .child(content)
        .into_any_element()
}

/// Page shell for the results view: the header block stays put and the row
/// list under it owns the scroll, so no outer scroll container is needed.
fn search_page(content: impl IntoElement) -> AnyElement {
    div()
        .id("search.screen")
        .role(Role::Group)
        .aria_label("Discover")
        .accessibility_id("search.screen")
        .debug_selector(|| "search.screen".to_string())
        .size_full()
        .overflow_hidden()
        .child(content)
        .into_any_element()
}

/// Distance from the bottom of the Discover list at which the next page of
/// results is revealed automatically.
const INFINITE_SCROLL_MARGIN: f32 = 320.0;

/// Scroll-wheel listener attached to the Discover list.
type WheelListener = Box<dyn Fn(&ScrollWheelEvent, &mut Window, &mut gpui::App) + 'static>;

/// A concrete example of a valid plugin install input, shown wherever the app
/// asks the user for a plugin. Plain monospace text on the reserved
/// `example.org` domain: the app still bundles, recommends and links to no
/// plugin source, and this string is never submitted or prefilled.
pub(crate) fn plugin_install_example(id: &'static str) -> AnyElement {
    const EXAMPLE: &str = "https://example.org/mysite.py";
    div()
        .id(id)
        .role(Role::Label)
        .aria_label(format!(
            "A valid install input is the direct link to a plugin .py file, for example {EXAMPLE}, or the .py file itself."
        ))
        .accessibility_id(id)
        .debug_selector(move || id.to_string())
        .flex()
        .flex_col()
        .items_center()
        .gap_0p5()
        .child(
            div()
                .max_w(px(420.0))
                .text_center()
                .text_xs()
                .text_color(rgb(theme::text_muted()))
                .child(
                    "A valid install input is the direct link to a plugin file, or the file itself:",
                ),
        )
        .child(
            div()
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(theme::RADIUS_SM))
                .bg(rgb(theme::elevated()))
                .text_xs()
                .font_family(theme::FONT_MONO)
                .text_color(rgb(theme::accent_soft()))
                .child(EXAMPLE),
        )
        .into_any_element()
}

fn discover_empty_state(
    id: &'static str,
    title: impl Into<String>,
    body: impl Into<String>,
    action: Option<AnyElement>,
    hint: Option<AnyElement>,
    icon_kind: LucideIcon,
) -> AnyElement {
    let title = title.into();
    let body = body.into();
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(title.clone())
        .accessibility_id(id)
        .debug_selector(|| id.to_string())
        .flex()
        .w_full()
        .justify_center()
        .child(
            div()
                .relative()
                .overflow_hidden()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.0))
                .w_full()
                .px(px(24.0))
                .py(px(44.0))
                .rounded(px(20.0))
                .bg(linear_gradient(
                    135.0,
                    linear_color_stop(rgb(theme::surface_elevated()), 0.0),
                    linear_color_stop(rgb(theme::elevated()), 1.0),
                ))
                .border_1()
                .border_color(rgba(theme::subtle_border()))
                .child(
                    div()
                        .absolute()
                        .top(px(-110.0))
                        .right(px(-70.0))
                        .size(px(260.0))
                        .rounded_full()
                        .bg(rgba(theme::accent_alpha(0x14))),
                )
                .child(
                    div()
                        .absolute()
                        .bottom(px(-130.0))
                        .left(px(-50.0))
                        .size(px(220.0))
                        .rounded_full()
                        .bg(rgba(theme::accent_alpha(0x0A))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(58.0))
                        .rounded(px(18.0))
                        .bg(linear_gradient(
                            135.0,
                            linear_color_stop(rgba(theme::accent_alpha(0x3D)), 0.0),
                            linear_color_stop(rgba(theme::accent_alpha(0x14)), 1.0),
                        ))
                        .border_1()
                        .border_color(rgba(theme::accent_alpha(0x66)))
                        .child(
                            icon(icon_kind)
                                .size(px(25.0))
                                .text_color(rgb(theme::accent())),
                        ),
                )
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child(title),
                )
                .child(
                    div()
                        .max_w(px(460.0))
                        .text_center()
                        .text_sm()
                        .text_color(rgb(theme::text_muted()))
                        .child(body),
                )
                .when_some(hint, |el, hint| el.child(hint))
                .when_some(action, |el, action| el.child(action)),
        )
        .into_any_element()
}

fn discover_alert(
    id: Option<String>,
    title: String,
    body: String,
    detail: Option<String>,
    action: Option<AnyElement>,
) -> AnyElement {
    let title_row = div()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::danger_text()))
        .child(title.clone());
    let body_row = div().text_xs().text_color(rgb(theme::text())).child(body);
    let mut rows: Vec<AnyElement> = vec![title_row.into_any_element(), body_row.into_any_element()];
    if let Some(detail) = detail {
        rows.push(
            div()
                .text_xs()
                .font_family(theme::FONT_MONO)
                .text_color(rgb(theme::text_muted()))
                .child(detail)
                .into_any_element(),
        );
    }
    if let Some(action) = action {
        rows.push(div().pt(px(2.0)).child(action).into_any_element());
    }
    let base = div()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .w_full()
        .p(px(14.0))
        .rounded(px(10.0))
        .bg(rgb(theme::danger_bg()))
        .border_1()
        .border_color(rgba(theme::danger_alpha(0x33)))
        .children(rows);
    match id {
        Some(id) => {
            let debug_id = id.clone();
            base.id(id.clone())
                .role(Role::Status)
                .aria_label(title)
                .accessibility_id(id)
                .debug_selector(move || debug_id.clone())
                .into_any_element()
        }
        None => base.into_any_element(),
    }
}

/// Column names for the comparison list, rendered once above the rows so the
/// names are not repeated inside every row. The measure is shared with the
/// rows: fixed-width numeric columns and an identity column that takes the
/// remaining space.
/// Layers the advanced-filters dialog over the Discover page.
fn with_search_dialog(base: AnyElement, dialog: Option<AnyElement>) -> AnyElement {
    match dialog {
        Some(dialog) => div()
            .relative()
            .size_full()
            .w_full()
            .child(base)
            .child(dialog)
            .into_any_element(),
        None => base,
    }
}

fn discover_column_header(wide: bool) -> AnyElement {
    let cell = |label: &'static str, width: f32, align_end: bool| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .when(align_end, |el| el.justify_end())
            .when(!align_end, |el| el.justify_start())
            .w(px(width))
            .text_size(px(theme::TYPE_CAPTION))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(theme::text_muted()))
            .child(label)
    };
    div()
        .id("search.results.columns")
        .debug_selector(|| "search.results.columns".to_string())
        .flex()
        .items_center()
        .gap(px(layout::COLUMN_GAP))
        .w_full()
        .px(px(theme::SPACE_4))
        .pb(px(8.0))
        .border_b_1()
        .border_color(rgba(theme::subtle_border()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(theme::TYPE_CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::text_muted()))
                .child("Title"),
        )
        .child(cell("Quality", 84.0, false))
        .child(cell("Size", 88.0, true))
        .child(cell("Seeders", 84.0, true))
        .when(wide, |el| el.child(cell("Leechers", 84.0, true)))
        .child(cell("Actions", 300.0, true))
        .into_any_element()
}

fn render_discover_skeleton_list() -> AnyElement {
    div()
        .id("search.skeleton_grid")
        .role(Role::Group)
        .aria_label("Loading results")
        .accessibility_id("search.skeleton_grid")
        .debug_selector(|| "search.skeleton_grid".to_string())
        .flex()
        .flex_col()
        .gap(px(8.0))
        .w_full()
        .children((0..6).map(render_discover_skeleton_row))
        .into_any_element()
}

impl AppView {
    fn run_discover_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search_input.read(cx).text().to_string();
        self.coordinator.execute(Command::SearchSetQuery { query });
        self.coordinator.execute(Command::SearchRun);
        cx.notify();
    }

    /// Change the Nova category used for searches. When a query is already
    /// present (or was the last search), re-run it immediately so the category
    /// tabs actually update the results instead of only changing a visual tab.
    fn select_discover_category(&mut self, category: &'static str, cx: &mut Context<Self>) {
        if self.coordinator.state().search.category == category {
            return;
        }
        self.coordinator.execute(Command::SearchSetCategory {
            category: category.to_string(),
        });
        let input = self.search_input.read(cx).text().trim().to_string();
        let query = if input.is_empty() {
            self.coordinator
                .state()
                .search
                .last_query
                .clone()
                .unwrap_or_default()
        } else {
            input
        };
        let has_enabled_source = self
            .coordinator
            .search_plugins()
            .iter()
            .any(|plugin| plugin.enabled && plugin.last_error.is_none());
        if !query.is_empty() && has_enabled_source {
            self.coordinator.execute(Command::SearchSetQuery { query });
            self.coordinator.execute(Command::SearchRun);
        }
        cx.notify();
    }

    fn render_discover_category_nav(
        &self,
        category: &str,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let gap = if compact { 20.0 } else { 28.0 };
        let mut row = div()
            .id("search.categories")
            .flex()
            .flex_row()
            .flex_nowrap()
            .items_center()
            .gap(px(gap))
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .restrict_scroll_to_axis()
            .border_b_1()
            .border_color(rgba(theme::subtle_border()));
        for option in crate::search::DISCOVER_CATEGORIES {
            let name = option.id;
            let label = option.label;
            let active = category == name;
            let id = format!("search.category.{name}");
            let debug_id = id.clone();
            let tab = div()
                .id(id.clone())
                .role(Role::Button)
                .aria_label(label)
                .aria_selected(active)
                .aria_toggled(gpui::Toggled::from(active))
                .accessibility_id(id)
                .debug_selector(move || debug_id.clone())
                .flex_none()
                .pt(px(2.0))
                .pb(px(10.0))
                .border_b_2()
                .border_color(if active {
                    rgb(theme::accent())
                } else {
                    rgba(0xFFFFFF00)
                })
                .text_sm()
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    rgb(theme::text())
                } else {
                    rgb(theme::text_muted())
                })
                .cursor_pointer()
                .hover(|style| style.text_color(rgb(theme::text())))
                .child(label)
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.select_discover_category(name, cx);
                }));
            row = row.child(components::focusable(tab));
        }
        row.into_any_element()
    }

    /// One toolbar under the search field: category tabs on the left and the
    /// existing Filters disclosure on the right. Sort and filter options stay
    /// inside that panel; nothing new is added here.
    fn render_discover_toolbar(
        &self,
        search: &SearchChrome,
        categories: AnyElement,
        _compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active_count = active_filter_count(search);
        let open = self.discover_filters_open;
        let filters_button = div()
            .id("search.filters_toggle")
            .role(Role::Button)
            .aria_label("Filters")
            .aria_toggled(gpui::Toggled::from(open))
            .accessibility_id("search.filters_toggle")
            .debug_selector(|| "search.filters_toggle".to_string())
            .flex()
            .items_center()
            .gap(px(8.0))
            .flex_shrink_0()
            .h(px(layout::CONTROL_HEIGHT))
            .px(px(12.0))
            .rounded(px(layout::CONTROL_HEIGHT / 3.0))
            .bg(if open {
                rgb(theme::elevated())
            } else {
                rgb(theme::surface())
            })
            .border_1()
            .border_color(if active_count > 0 || open {
                rgba(theme::accent_alpha(0x80))
            } else {
                rgb(theme::border())
            })
            .text_size(px(theme::TYPE_LABEL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(if open || active_count > 0 {
                theme::text()
            } else {
                theme::text_muted()
            }))
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(rgb(theme::elevated()))
                    .text_color(rgb(theme::text()))
            })
            .child(
                icon(LucideIcon::SlidersHorizontal)
                    .size(px(15.0))
                    .text_color(rgb(if open || active_count > 0 {
                        theme::accent()
                    } else {
                        theme::text_muted()
                    })),
            )
            .child("Filters")
            .when(active_count > 0, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .min_w(px(18.0))
                        .h(px(18.0))
                        .px(px(4.0))
                        .rounded(px(5.0))
                        .bg(rgb(theme::accent()))
                        .text_size(px(theme::TYPE_CAPTION))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::ink()))
                        .child(active_count.to_string()),
                )
            })
            .on_click(cx.listener(|view, _, _, cx| {
                view.discover_filters_open = !view.discover_filters_open;
                cx.notify();
            }));
        let filters_button = components::focusable(filters_button);

        div()
            .flex()
            .items_center()
            .gap(px(16.0))
            .w_full()
            .child(div().flex_1().min_w_0().child(categories))
            .child(div().flex_none().child(filters_button))
            .into_any_element()
    }

    fn render_discover_filters(
        &self,
        search: &SearchChrome,
        plugins: &[InstalledPlugin],
        show_adult: bool,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let enabled_plugins: Vec<&InstalledPlugin> =
            plugins.iter().filter(|plugin| plugin.enabled).collect();
        let source_query = self.discover_source_filter.read(cx).text();
        let source_count_text = if source_query.trim().is_empty() {
            source_count_label(enabled_plugins.len(), enabled_plugins.len())
        } else {
            let noun = if enabled_plugins.len() == 1 {
                "source"
            } else {
                "sources"
            };
            format!(
                "{} of {} {noun}",
                enabled_plugins
                    .iter()
                    .filter(|plugin| source_matches(plugin, source_query))
                    .count(),
                enabled_plugins.len()
            )
        };
        let show_source_search = enabled_plugins.len() > SOURCE_SEARCH_THRESHOLD;
        let all_sources = filter_option(
            "search.engine.all".to_string(),
            "All enabled",
            search.engine.is_none(),
        )
        .on_click(cx.listener(|view, _, _, cx| {
            view.coordinator
                .execute(Command::SearchSetEngine { engine: None });
            cx.notify();
        }))
        .into_any_element();
        let filtered_plugins: Vec<&InstalledPlugin> = enabled_plugins
            .iter()
            .copied()
            .filter(|plugin| source_matches(plugin, source_query))
            .collect();
        let no_source_matches =
            show_source_search && filtered_plugins.is_empty() && !enabled_plugins.is_empty();
        let source_chips: Vec<AnyElement> = filtered_plugins
            .into_iter()
            .map(|plugin| {
                let engine = plugin.engine.clone();
                let active = search.engine.as_deref() == Some(plugin.engine.as_str());
                filter_option(
                    format!("search.engine.{}", plugin.engine),
                    plugin.name.clone(),
                    active,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.coordinator.execute(Command::SearchSetEngine {
                        engine: Some(engine.clone()),
                    });
                    cx.notify();
                }))
                .into_any_element()
            })
            .collect();
        let sources_group: AnyElement = if show_source_search {
            let count_id = "search.source_filter_count".to_string();
            let count_debug = count_id.clone();
            div()
                .flex()
                .flex_col()
                // items_start keeps the "All enabled" chip content-sized; the
                // search row and list still span the section via w_full.
                .items_start()
                .gap(px(8.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::text_muted()))
                        .child("Torrent sources"),
                )
                // Filtering the source list belongs at the top of the section,
                // above the options it narrows.
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .w_full()
                        .pt(px(2.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .max_w(px(280.0))
                                .child(self.discover_source_filter.clone()),
                        )
                        .child(
                            div()
                                .id(count_id.clone())
                                .role(Role::Status)
                                .aria_label(source_count_text.clone())
                                .accessibility_id(count_id)
                                .debug_selector(move || count_debug.clone())
                                .text_xs()
                                .text_color(rgb(theme::text_muted()))
                                .child(source_count_text),
                        ),
                )
                .child(all_sources)
                .child(
                    div()
                        .id("search.engine.list")
                        .role(Role::Group)
                        .aria_label("Torrent sources")
                        .accessibility_id("search.engine.list")
                        .debug_selector(|| "search.engine.list".to_string())
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .w_full()
                        .max_h(px(132.0))
                        .overflow_y_scroll()
                        .restrict_scroll_to_axis()
                        .children(source_chips),
                )
                .when(no_source_matches, |el| {
                    el.child(
                        div()
                            .id("search.engine.no_match")
                            .role(Role::Status)
                            .aria_label(format!("No sources match “{}”.", source_query.trim()))
                            .accessibility_id("search.engine.no_match")
                            .debug_selector(|| "search.engine.no_match".to_string())
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(format!("No sources match “{}”.", source_query.trim())),
                    )
                })
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::text_muted()))
                        .child("Torrent sources"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(all_sources)
                        .children(source_chips),
                )
                .into_any_element()
        };

        let mut content_options: Vec<AnyElement> = Vec::new();
        for (id, label) in content_categories(show_adult) {
            let category = id.to_string();
            let active = search.content_category == id;
            content_options.push(
                filter_option(format!("search.content.{id}"), label, active)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.coordinator.execute(Command::SearchSetContentCategory {
                            category: category.clone(),
                        });
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }

        let mut seeder_options: Vec<AnyElement> = Vec::new();
        for (value, label) in MIN_SEEDER_OPTIONS {
            let active = search.min_seeders == value;
            seeder_options.push(
                filter_option(format!("search.min_seeders.{value}"), label, active)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.coordinator
                            .execute(Command::SearchSetMinSeeders { min_seeders: value });
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }

        let mut size_options: Vec<AnyElement> = Vec::new();
        for filter in DiscoverSizeFilter::ALL {
            let active = search.size_filter == *filter;
            size_options.push(
                filter_option(
                    format!("search.size.{}", filter.as_str()),
                    filter.label(),
                    active,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.coordinator.execute(Command::SearchSetSizeFilter {
                        filter: filter.as_str().to_string(),
                    });
                    cx.notify();
                }))
                .into_any_element(),
            );
        }

        let mut language_options: Vec<AnyElement> = Vec::new();
        for language in DiscoverAudioLanguage::ALL {
            let active = search.audio_language == *language;
            language_options.push(
                filter_option(
                    format!("search.audio_language.{}", language.as_str()),
                    language.label(),
                    active,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.coordinator.execute(Command::SearchSetAudioLanguage {
                        language: language.as_str().to_string(),
                    });
                    cx.notify();
                }))
                .into_any_element(),
            );
        }

        let mut sort_options: Vec<AnyElement> = Vec::new();
        for sort in SearchSort::ALL {
            let active = search.sort == *sort;
            sort_options.push(
                filter_option(
                    format!("search.sort.{}", sort.as_str()),
                    sort.label(),
                    active,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.coordinator.execute(Command::SearchSetSort {
                        sort: sort.as_str().to_string(),
                    });
                    cx.notify();
                }))
                .into_any_element(),
            );
        }

        let video_only = !search.show_all;
        let video_only_toggle = div()
            .id("search.video_only")
            .role(Role::Button)
            .aria_label("Video torrents only")
            .aria_selected(video_only)
            .aria_toggled(gpui::Toggled::from(video_only))
            .accessibility_id("search.video_only")
            .debug_selector(|| "search.video_only".to_string())
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .w_full()
            .cursor_pointer()
            .on_click(cx.listener(|view, _, _, cx| {
                let show_all = !view.coordinator.state().search.show_all;
                view.coordinator
                    .execute(Command::SearchSetShowAll { show_all });
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::text()))
                            .child("Video torrents only"),
                    )
                    .child(
                        div()
                            .id("search.video_only_note")
                            .role(Role::Status)
                            .aria_label(
                                "Hide results without video, unavailable metadata and results not checked yet.",
                            )
                            .accessibility_id("search.video_only_note")
                            .debug_selector(|| "search.video_only_note".to_string())
                            .text_xs()
                            .whitespace_normal()
                            .text_color(rgb(theme::text_muted()))
                            .child(
                                "Hide results without video, unavailable metadata and results not checked yet.",
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_none()
                    .w(px(38.0))
                    .h(px(20.0))
                    .p(px(2.0))
                    .rounded_full()
                    .bg(rgb(if video_only {
                        theme::accent()
                    } else {
                        theme::elevated()
                    }))
                    .border_1()
                    .border_color(if video_only {
                        rgba(theme::accent_alpha(0x99))
                    } else {
                        rgba(theme::subtle_border())
                    })
                    .when(video_only, |el| el.justify_end())
                    .child(div().size(px(14.0)).rounded_full().bg(rgb(if video_only {
                        theme::text()
                    } else {
                        theme::text_muted()
                    }))),
            )
            .into_any_element();

        let reset_button = div()
            .id("search.filters_reset")
            .role(Role::Button)
            .aria_label("Reset filters")
            .accessibility_id("search.filters_reset")
            .debug_selector(|| "search.filters_reset".to_string())
            .flex()
            .items_center()
            .gap(px(5.0))
            .px(px(10.0))
            .py(px(5.0))
            .rounded(px(7.0))
            .text_xs()
            .text_color(rgb(theme::text_muted()))
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(rgb(theme::elevated()))
                    .text_color(rgb(theme::text()))
            })
            .child(
                icon(LucideIcon::RotateCcw)
                    .size(px(12.0))
                    .text_color(rgb(theme::text_muted())),
            )
            .child("Reset")
            .on_click(cx.listener(|view, _, _, cx| {
                view.coordinator
                    .execute(Command::SearchSetEngine { engine: None });
                view.coordinator.execute(Command::SearchSetContentCategory {
                    category: "all".to_string(),
                });
                view.coordinator.execute(Command::SearchSetMinSeeders {
                    min_seeders: DEFAULT_MIN_SEEDERS,
                });
                view.discover_source_filter.update(cx, |input, cx| {
                    input.set_text("", cx);
                });
                view.coordinator.execute(Command::SearchSetSizeFilter {
                    filter: "any".to_string(),
                });
                view.coordinator.execute(Command::SearchSetAudioLanguage {
                    language: "any".to_string(),
                });
                view.coordinator.execute(Command::SearchSetSort {
                    sort: "recommended".to_string(),
                });
                view.coordinator
                    .execute(Command::SearchSetShowAll { show_all: false });
                cx.notify();
            }));
        let reset_button = components::focusable(reset_button);

        let close_button = div()
            .id("search.filters_close")
            .role(Role::Button)
            .aria_label("Done")
            .accessibility_id("search.filters_close")
            .debug_selector(|| "search.filters_close".to_string())
            .flex()
            .items_center()
            .gap(px(5.0))
            .px(px(12.0))
            .py(px(5.0))
            .rounded(px(7.0))
            .bg(rgb(theme::elevated()))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(theme::text()))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::surface_elevated())))
            .child(
                icon(LucideIcon::Check)
                    .size(px(12.0))
                    .text_color(rgb(theme::text())),
            )
            .child("Done")
            .on_click(cx.listener(|view, _, _, cx| {
                view.discover_filters_open = false;
                cx.notify();
            }));
        let close_button = components::focusable(close_button);

        // Each filter group is one entry here: the dialog shows a section rail
        // beside the selected group's controls, so another group can be added
        // without touching the layout.
        let sections: [(&'static str, AnyElement); 7] = [
            ("Sources", sources_group),
            (
                "Content types",
                filter_group("Content types", content_options),
            ),
            (
                "Minimum seeders",
                filter_group("Minimum seeders", seeder_options),
            ),
            ("File size", filter_group("File size", size_options)),
            ("Sort by", filter_group("Sort by", sort_options)),
            (
                "Visibility",
                filter_group("Visibility", vec![video_only_toggle]),
            ),
            (
                "Audio language",
                filter_group("Audio language", language_options),
            ),
        ];
        let selected_section = self
            .discover_filters_section
            .min(sections.len().saturating_sub(1));
        let rail = div()
            .id("search.filters.sections")
            .flex()
            .when(compact, |el| el.flex_row().flex_wrap().gap(px(6.0)))
            .when(!compact, |el| {
                el.flex_col().gap(px(2.0)).w(px(200.0)).flex_shrink_0()
            })
            .children(sections.iter().enumerate().map(|(index, (label, _))| {
                let active = index == selected_section;
                let section_id = format!("search.filters.section.{index}");
                let debug_id = section_id.clone();
                let button = div()
                    .id(section_id.clone())
                    .role(Role::Button)
                    .aria_label(*label)
                    .aria_selected(active)
                    .accessibility_id(section_id)
                    .debug_selector(move || debug_id.clone())
                    .flex()
                    .items_center()
                    .when(compact, |el| {
                        el.h(px(30.0)).px(px(10.0)).rounded(px(theme::RADIUS_MD))
                    })
                    .when(!compact, |el| {
                        el.h(px(38.0))
                            .w_full()
                            .pl(px(12.0))
                            .pr(px(10.0))
                            .rounded(px(theme::RADIUS_MD))
                    })
                    .text_size(px(theme::TYPE_LABEL))
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(rgb(if active {
                        theme::text()
                    } else {
                        theme::text_muted()
                    }))
                    .cursor_pointer()
                    .when(active, |el| el.bg(rgb(theme::selected_bg())))
                    .when(!active, |el| {
                        el.hover(|style| {
                            style
                                .bg(rgb(theme::surface_elevated()))
                                .text_color(rgb(theme::text()))
                        })
                    })
                    .child(label.to_string())
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.discover_filters_section = index;
                        cx.notify();
                    }));
                components::focusable(button)
            }));

        let active_content = sections
            .into_iter()
            .nth(selected_section)
            .map(|(_, content)| content)
            .unwrap_or_else(|| div().into_any_element());
        let body = div()
            .flex()
            .when(compact, |el| el.flex_col().gap(px(12.0)))
            .when(!compact, |el| el.flex_row().gap(px(20.0)))
            .flex_1()
            .min_h_0()
            .w_full()
            .child(rail)
            .child(
                div()
                    .id("search.filters_body")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .restrict_scroll_to_axis()
                    .gap(px(14.0))
                    .child(active_content),
            );

        div()
            .id("search.filters_panel")
            .role(Role::Group)
            .aria_label("Advanced filters")
            .accessibility_id("search.filters_panel")
            .debug_selector(|| "search.filters_panel".to_string())
            .flex()
            .flex_col()
            .gap(px(18.0))
            .w_full()
            .max_w(px(880.0))
            .max_h(px(660.0))
            .p(px(if compact { 16.0 } else { 20.0 }))
            .rounded(px(theme::RADIUS_XL))
            .bg(rgba(theme::glass_strong()))
            .backdrop_blur(px(20.0))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .child("Advanced filters"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(reset_button)
                            .child(close_button),
                    ),
            )
            .child(body)
            .into_any_element()
    }

    /// Wraps the advanced-filters panel in a modal: a scrim over the whole
    /// page with the panel centred and scrollable.
    fn render_discover_filters_dialog(
        &mut self,
        search: &SearchChrome,
        plugins: &[InstalledPlugin],
        show_adult: bool,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let panel = self.render_discover_filters(search, plugins, show_adult, compact, cx);
        div()
            .id("search.filters_overlay")
            .debug_selector(|| "search.filters_overlay".to_string())
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p(px(if compact { 12.0 } else { 32.0 }))
            .bg(rgba(theme::scrim()))
            .occlude()
            .child(panel)
            .into_any_element()
    }

    pub(crate) fn render_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let viewport_width = window.viewport_size().width.as_f32();
        let compact = viewport_width < 720.0;
        // The leechers column only appears when there is room for it beside a
        // readable identity column; below that the counts fold into the
        // identity's secondary line.
        let wide = viewport_width >= 1440.0;
        // Organising every result is the single most expensive thing this
        // screen could do per frame, so use the cached view. The small clone
        // below keeps the render helpers' `&SearchState` signatures intact.
        let summary = self.discover_summary_cached();
        let search = self.coordinator.state().search.chrome();
        let show_adult = self.coordinator.state().settings.show_adult_content;
        let plugins: Vec<InstalledPlugin> = self
            .coordinator
            .search_plugins()
            .iter()
            .filter(|plugin| plugin.last_error.is_none())
            .cloned()
            .collect();
        let enabled_count = plugins.iter().filter(|plugin| plugin.enabled).count();
        let source_label = source_count_label(enabled_count, plugins.len());
        let runtime_error = self.coordinator.search_runtime_status().err();
        // Only the revealed page is rendered: a 1000-result search keeps 20
        // cards on screen until the user scrolls or asks for more.
        let visible = search.results_visible.max(RESULT_PAGE_SIZE);
        let entry_count = summary.entries.len().min(visible);
        let remaining = search.results_len.saturating_sub(visible);
        let scroll_handle = self.discover_scroll.clone();
        let on_wheel: WheelListener =
            Box::new(cx.listener(|view, _: &ScrollWheelEvent, _window, cx| {
                let handle = &view.discover_scroll;
                let from_bottom = handle.max_offset().y + handle.offset().y;
                if from_bottom <= px(INFINITE_SCROLL_MARGIN) {
                    view.coordinator.execute(Command::SearchShowMoreResults);
                    cx.notify();
                }
            }));
        let on_results_wheel: WheelListener =
            Box::new(cx.listener(|view, _: &ScrollWheelEvent, _window, cx| {
                let from_bottom = {
                    let state = view.discover_list_scroll.0.borrow();
                    let handle = &state.base_handle;
                    handle.max_offset().y + handle.offset().y
                };
                if from_bottom <= px(INFINITE_SCROLL_MARGIN) {
                    view.coordinator.execute(Command::SearchShowMoreResults);
                    cx.notify();
                }
            }));

        // Set when the results pane renders as a lazy list instead of a plain
        // column of every card.
        let mut results_pane: Option<AnyElement> = None;

        let mut content = div()
            .flex()
            .flex_col()
            .w_full()
            .flex_shrink_0()
            .when(compact, |el| {
                el.p(px(layout::CONTENT_PADDING_COMPACT)).gap(px(12.0))
            })
            .when(!compact, |el| {
                el.px(px(layout::CONTENT_PADDING_X))
                    .py(px(layout::CONTENT_PADDING_Y))
                    .gap(px(14.0))
            });

        // --- Header ---------------------------------------------------------
        let header_left = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .min_w_0()
            .child(
                div()
                    .id("search.heading")
                    .role(Role::Group)
                    .aria_label("Discover")
                    .accessibility_id("search.heading")
                    .debug_selector(|| "search.heading".to_string())
                    .text_size(px(theme::TYPE_PAGE_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::text()))
                    .child("Discover"),
            )
            .child(
                div()
                    .id("search.subtitle")
                    .role(Role::Group)
                    .aria_label("Find something worth watching.")
                    .accessibility_id("search.subtitle")
                    .debug_selector(|| "search.subtitle".to_string())
                    .text_sm()
                    .text_color(rgb(theme::text_muted()))
                    .child("Find something worth watching."),
            );
        let manage_plugins = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .id("search.source_count")
                    .role(Role::Status)
                    .aria_label(source_label.clone())
                    .accessibility_id("search.source_count")
                    .debug_selector(|| "search.source_count".to_string())
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child(source_label),
            )
            .child(components::focusable(
                div()
                    .id("search.manage_plugins")
                    .role(Role::Button)
                    .aria_label("Manage plugins")
                    .accessibility_id("search.manage_plugins")
                    .debug_selector(|| "search.manage_plugins".to_string())
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(8.0))
                    .py(px(4.0))
                    .rounded(px(7.0))
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .cursor_pointer()
                    .hover(|style| {
                        style
                            .bg(rgb(theme::elevated()))
                            .text_color(rgb(theme::text()))
                    })
                    .child(
                        icon(LucideIcon::Plug)
                            .size(px(13.0))
                            .text_color(rgb(theme::text_muted())),
                    )
                    .child("Manage plugins")
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.navigate(Screen::SearchPlugins, cx);
                    })),
            ))
            .into_any_element();

        // --- Search section -------------------------------------------------
        let running = search.running;
        let mut query_row = div()
            .key_context("DiscoverSearch")
            .on_action(cx.listener(|view, _: &SearchSubmit, _window, cx| {
                view.run_discover_search(cx);
            }))
            .flex()
            .items_center()
            .gap(px(12.0))
            .flex_1()
            .min_w_0()
            .child(div().flex_1().min_w_0().child(self.search_input.clone()));
        if running {
            let cancel_button = div()
                .id("search.cancel")
                .role(Role::Button)
                .aria_label("Cancel")
                .accessibility_id("search.cancel")
                .debug_selector(|| "search.cancel".to_string())
                .flex()
                .items_center()
                .justify_center()
                .h(px(52.0))
                .px(px(20.0))
                .rounded(px(14.0))
                .bg(rgb(theme::surface()))
                .border_1()
                .border_color(rgba(theme::subtle_border()))
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::text()))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::elevated())))
                .child("Cancel")
                .on_click(cx.listener(|view, _, _, cx| {
                    view.coordinator.execute(Command::SearchCancel);
                    cx.notify();
                }));
            query_row = query_row.child(components::focusable(cancel_button));
        } else {
            let submit_button = div()
                .id("search.submit")
                .role(Role::Button)
                .aria_label("Search")
                .accessibility_id("search.submit")
                .debug_selector(|| "search.submit".to_string())
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .h(px(52.0))
                .px(px(22.0))
                .rounded(px(14.0))
                .bg(rgb(theme::accent()))
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme::ink()))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::accent_hover())))
                .active(|style| style.bg(rgb(theme::accent_active())))
                .child(
                    icon(LucideIcon::Search)
                        .size(px(16.0))
                        .text_color(rgb(theme::ink())),
                )
                .child("Search")
                .on_click(cx.listener(|view, _, _, cx| view.run_discover_search(cx)));
            query_row = query_row.child(components::focusable(submit_button));
        }
        // Reading order: page header (title + source utilities), then the
        // search field as the dominant full-width control, then the toolbar.
        content = content.child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(px(16.0))
                .w_full()
                .child(header_left)
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .child(manage_plugins),
                ),
        );
        content = content.child(
            div()
                .w_full()
                .when(compact, |el| el.gap(px(8.0)))
                .child(query_row),
        );

        if let Some(error) = runtime_error.clone() {
            let actions = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(
                    button_with_icon("search.python_help", "Get Python", LucideIcon::ExternalLink)
                        .on_click(cx.listener(|view, _, _, cx| {
                            if let Err(error) = open_in_browser(PYTHON_DOWNLOAD_URL) {
                                view.coordinator.report_error(error);
                                cx.notify();
                            }
                        })),
                )
                .child(
                    button_with_icon("search.python_recheck", "Re-check", LucideIcon::RefreshCw)
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.coordinator.execute(Command::SearchRecheckRuntime);
                            cx.notify();
                        })),
                );
            content = content.child(discover_alert(
                Some("search.runtime_error".to_string()),
                PYTHON_SETUP_TITLE.to_string(),
                PYTHON_SETUP_BODY.to_string(),
                Some(format!("Detail: {error}")),
                Some(actions.into_any_element()),
            ));
        }

        if plugins.is_empty() {
            let install = components::focusable(
                div()
                    .id("search.empty_manage_plugins")
                    .role(Role::Button)
                    .aria_label("Install search plugins")
                    .accessibility_id("search.empty_manage_plugins")
                    .debug_selector(|| "search.empty_manage_plugins".to_string())
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(16.0))
                    .py(px(8.0))
                    .rounded(px(9.0))
                    .bg(rgb(theme::accent()))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ink()))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::accent_hover())))
                    .child("Install search plugins")
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.navigate(Screen::SearchPlugins, cx);
                    })),
            )
            .into_any_element();
            content = content.child(discover_empty_state(
                "search.empty_plugins",
                "No sources connected",
                "Search plugins are small .py search engines you install yourself - none come bundled with the app. A plugin runs locally, searches its own site and returns torrent results here.",
                Some(install),
                Some(plugin_install_example("search.empty_plugins.example")),
                LucideIcon::Search,
            ));
            return search_scroll(content, &scroll_handle, Box::new(|_, _, _| {}));
        }

        if enabled_count == 0 {
            let manage = components::focusable(
                div()
                    .id("search.empty_manage_plugins")
                    .role(Role::Button)
                    .aria_label("Manage search plugins")
                    .accessibility_id("search.empty_manage_plugins")
                    .debug_selector(|| "search.empty_manage_plugins".to_string())
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(16.0))
                    .py(px(8.0))
                    .rounded(px(9.0))
                    .bg(rgb(theme::accent()))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::ink()))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::accent_hover())))
                    .child("Manage search plugins")
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.navigate(Screen::SearchPlugins, cx);
                    })),
            )
            .into_any_element();
            content = content.child(discover_empty_state(
                "search.no_sources",
                "No enabled sources",
                "All installed search plugins are disabled. Enable a plugin or install another source to start searching.",
                Some(manage),
                None,
                LucideIcon::SlidersHorizontal,
            ));
            return search_scroll(content, &scroll_handle, Box::new(|_, _, _| {}));
        }

        let categories = self.render_discover_category_nav(&search.category, compact, cx);
        content = content.child(self.render_discover_toolbar(&search, categories, compact, cx));
        // The advanced filters live in a modal dialog over the results.
        let filters_dialog = if self.discover_filters_open {
            Some(self.render_discover_filters_dialog(&search, &plugins, show_adult, compact, cx))
        } else {
            None
        };

        // A whole-search failure (no runtime, no matching plugin) deserves a
        // banner; one engine failing does not. Engine errors are logged and
        // named in a single muted note instead of a card per engine.
        if let Some(error) = &search.whole_search_error {
            content = content.child(discover_alert(
                None,
                "Search".to_string(),
                error.clone(),
                None,
                None,
            ));
        }
        let failed_engines: Vec<&str> = search.failed_engines.iter().map(String::as_str).collect();
        let failed_chip: Option<AnyElement> = if failed_engines.is_empty() {
            None
        } else {
            let noun = if failed_engines.len() == 1 {
                "source"
            } else {
                "sources"
            };
            let detail = format!(
                "{} {noun} didn’t respond: {}. Continuing with the other sources - details are in the app log.",
                failed_engines.len(),
                failed_engines.join(", ")
            );
            Some(
                div()
                    .id("search.sources_failed")
                    .role(Role::Status)
                    .aria_label(detail.clone())
                    .accessibility_id("search.sources_failed")
                    .debug_selector(|| "search.sources_failed".to_string())
                    .flex()
                    .items_center()
                    .flex_none()
                    .gap(px(5.0))
                    .px(px(7.0))
                    .py(px(3.0))
                    .rounded(px(6.0))
                    .bg(rgb(theme::elevated()))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .tooltip(tooltip_text(detail))
                    .child(
                        icon(LucideIcon::CircleAlert)
                            .size(px(12.0))
                            .text_color(rgb(theme::warning())),
                    )
                    .child(format!("{} {noun} didn’t respond", failed_engines.len()))
                    .into_any_element(),
            )
        };
        if let Some(engine_name) = &search.handoff_pending {
            content = content.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_sm()
                    .text_color(rgb(theme::accent()))
                    .child(div().size(px(6.0)).rounded_full().bg(rgb(theme::accent())))
                    .child(format!("Fetching torrent through {engine_name}…")),
            );
        }

        let has_summary = search.results_len > 0 || summary.checking > 0 || summary.deferred > 0;
        if has_summary || failed_chip.is_some() || remaining > 0 {
            let mut status_row = div()
                .id("search.status_bar")
                .role(Role::Group)
                .aria_label("Search status")
                .accessibility_id("search.status_bar")
                .debug_selector(|| "search.status_bar".to_string())
                .flex()
                .items_center()
                .gap(px(8.0))
                .w_full()
                .min_w_0()
                .flex_shrink_0();
            if has_summary {
                let line = discover_summary_line(&search, &summary);
                let line_tooltip = line.clone();
                status_row = status_row.child(
                    div()
                        .id("search.inspect_progress")
                        .role(Role::Status)
                        .aria_label(line.clone())
                        .accessibility_id("search.inspect_progress")
                        .debug_selector(|| "search.inspect_progress".to_string())
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .tooltip(tooltip_text(line_tooltip))
                        .child(line),
                );
            }
            if let Some(chip) = failed_chip {
                status_row = status_row.child(chip);
            }
            if remaining > 0 {
                let noun = if remaining == 1 { "result" } else { "results" };
                let full_label = format!("Show more results ({remaining} {noun} left)");
                let next_page = remaining.min(RESULT_PAGE_SIZE);
                let show_more = div()
                    .id("search.show_more")
                    .role(Role::Button)
                    .aria_label(full_label.clone())
                    .accessibility_id("search.show_more")
                    .debug_selector(|| "search.show_more".to_string())
                    .flex()
                    .items_center()
                    .flex_none()
                    .gap(px(4.0))
                    .h(px(24.0))
                    .px(px(8.0))
                    .rounded(px(6.0))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::accent()))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgba(theme::accent_alpha(0x14))))
                    .tooltip(tooltip_text(full_label))
                    .child(if next_page == 1 {
                        "Show 1 more".to_string()
                    } else {
                        format!("Show {next_page} more")
                    })
                    .child(
                        icon(LucideIcon::ChevronDown)
                            .size(px(12.0))
                            .text_color(rgb(theme::accent())),
                    )
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.coordinator.execute(Command::SearchShowMoreResults);
                        cx.notify();
                    }));
                status_row = status_row.child(components::focusable(show_more));
            }
            if entry_count > 0 {
                let hint_text = "Play now starts playback right away. Add to library downloads without playing.";
                status_row = status_row.child(
                    div()
                        .id("search.results_hint")
                        .role(Role::Group)
                        .aria_label(hint_text)
                        .accessibility_id("search.results_hint")
                        .debug_selector(|| "search.results_hint".to_string())
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_none()
                        .size(px(20.0))
                        .rounded(px(5.0))
                        .text_color(rgb(theme::text_muted()))
                        .hover(|style| style.bg(rgb(theme::elevated())))
                        .tooltip(tooltip_text(hint_text.to_string()))
                        .child(
                            icon(LucideIcon::Info)
                                .size(px(13.0))
                                .text_color(rgb(theme::text_muted())),
                        ),
                );
            }
            content = content.child(status_row);
        }

        if entry_count > 0 {
            // Only rows in view are built: a long result list keeps a screenful
            // of rows alive instead of every revealed result. The cached summary
            // is shared by reference instead of cloning every revealed entry on
            // each frame, and rendering has no side effects: more results are
            // revealed by the wheel-at-bottom handler or the Show more button,
            // never from inside a row render.
            let entries = summary.clone();
            let busy = search.handoff_pending.is_some();
            let row_entries = entries.clone();
            let page_entries = entry_count;
            let view_handle = cx.entity().downgrade();
            let results_rows = uniform_list(
                "search.results_grid",
                page_entries,
                move |range, _window, cx| {
                    let mut rows = Vec::with_capacity(range.len());
                    let updated =
                        view_handle.update(cx, |view, cx| {
                            for row in range {
                                let entry = &row_entries.entries[row];
                                rows.push(
                                    div()
                                        .id(format!("search.results.row.{row}"))
                                        .debug_selector({
                                            let id = format!("search.results.row.{row}");
                                            move || id.clone()
                                        })
                                        .pb(px(8.0))
                                        .w_full()
                                        .child(view.render_discover_result_row(
                                            entry, busy, compact, wide, cx,
                                        ))
                                        .into_any_element(),
                                );
                            }
                        });
                    debug_assert!(updated.is_ok(), "the view is available while rows render");
                    rows
                },
            )
            .track_scroll(&self.discover_list_scroll)
            .on_scroll_wheel(on_results_wheel)
            .flex_1()
            .min_h_0()
            .w_full();
            let column_header = if compact {
                None
            } else {
                Some(discover_column_header(wide))
            };
            results_pane = Some(
                div()
                    .id("search.results_grid_wrap")
                    .role(Role::Group)
                    .aria_label("Search results")
                    .accessibility_id("search.results_grid")
                    .debug_selector(|| "search.results_grid".to_string())
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when_some(column_header, |el, header| el.child(header))
                    .child(results_rows)
                    .into_any_element(),
            );
        } else if running {
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().size(px(7.0)).rounded_full().bg(rgb(theme::accent())))
                            .child(div().text_sm().text_color(rgb(theme::text_muted())).child(
                                if search.engines_total > 0 {
                                    format!(
                                        "Searching {} for “{}”… {}/{} sources done",
                                        category_label(&search.category),
                                        search.last_query.as_deref().unwrap_or_default(),
                                        search.engines_done.min(search.engines_total),
                                        search.engines_total
                                    )
                                } else {
                                    format!(
                                        "Searching {} for “{}”…",
                                        category_label(&search.category),
                                        search.last_query.as_deref().unwrap_or_default()
                                    )
                                },
                            )),
                    )
                    .child(render_discover_skeleton_list()),
            );
        } else if let Some(query) = &search.last_query
            && search.reports_ok
        {
            if summary.checking > 0 {
                content = content.child(discover_empty_state(
                    "search.checking",
                    "Checking video contents",
                    format!("Confirming which results for “{query}” contain playable video…"),
                    None,
                    None,
                    LucideIcon::Play,
                ));
            } else if summary.hidden_adult > 0 && summary.entries.is_empty() {
                let body = format!(
                    "{} adult result(s) for “{query}” are hidden. Turn on “Show adult content” under Settings → Content & Subtitles to include them in Discover.",
                    summary.hidden_adult
                );
                content = content.child(discover_empty_state(
                    "search.no_results",
                    "Adult results hidden",
                    body,
                    None,
                    None,
                    LucideIcon::Search,
                ));
            } else if summary.deferred > 0 {
                content = content.child(discover_empty_state(
                    "search.not_checked",
                    "Results not checked yet",
                    format!(
                        "{} result(s) for “{query}” have not been checked yet. Show more results to check the next page.",
                        summary.deferred
                    ),
                    None,
                    None,
                    LucideIcon::Search,
                ));
            } else {
                let body = if search.results_len > 0 {
                    format!(
                        "Checked {} result(s) for “{query}”: no torrent with a supported video file was found. Widen the search, another category, or another source.",
                        search.results_len
                    )
                } else {
                    format!(
                        "Nothing matched “{query}” in this category. Try a different spelling, a broader category, or another source."
                    )
                };
                let title = if search.results_len > 0 {
                    "No supported video found"
                } else {
                    "No results"
                };
                content = content.child(discover_empty_state(
                    "search.no_results",
                    title,
                    body,
                    None,
                    None,
                    LucideIcon::Search,
                ));
            }
        } else if search.last_query.is_none() {
            content = content.child(discover_empty_state(
                "search.empty_initial",
                "Find something worth watching",
                "Search for a movie, show, anime or torrent above, or pick a category. Results are checked for playable video before they appear here.",
                None,
                None,
                LucideIcon::Search,
            ));
        }

        if let Some(pane) = results_pane {
            let results = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .when(compact, |el| {
                    el.px(px(layout::CONTENT_PADDING_COMPACT))
                        .pb(px(layout::CONTENT_PADDING_COMPACT))
                })
                .when(!compact, |el| {
                    el.px(px(layout::CONTENT_PADDING_X))
                        .pb(px(layout::CONTENT_PADDING_Y))
                })
                .child(pane);
            let page = div()
                .flex()
                .flex_col()
                .size_full()
                .w_full()
                .child(content)
                .child(results);
            return with_search_dialog(search_page(page), filters_dialog);
        }
        with_search_dialog(
            search_scroll(content, &scroll_handle, on_wheel),
            filters_dialog,
        )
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

/// Open a local directory in the user's default file manager.
///
/// The path must already be an existing directory; no shell is involved.
pub fn open_in_file_manager(path: &std::path::Path) -> Result<(), String> {
    if !path.is_dir() {
        return Err(format!("plugin folder not found: {}", path.display()));
    }
    #[cfg(target_os = "linux")]
    let opener = "xdg-open";
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(target_os = "windows")]
    let opener = "explorer";
    std::process::Command::new(opener)
        .arg(path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot open the plugin folder: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_labels_cover_every_nova_category() {
        for category in crate::search::CATEGORIES {
            assert!(!category_label(category).is_empty());
        }
        assert_eq!(category_label("movies"), "Movies");
        assert_eq!(category_label("tv"), "TV Shows");
        assert_eq!(category_label("pictures"), "Pictures");
    }

    #[test]
    fn discover_navigation_uses_video_categories_only() {
        let labels: Vec<&str> = crate::search::DISCOVER_CATEGORIES
            .iter()
            .map(|option| option.label)
            .collect();
        assert_eq!(labels, vec!["All", "Anime", "Movies", "TV Shows", "Music"]);
        for option in crate::search::DISCOVER_CATEGORIES {
            assert!(crate::search::is_known_category(option.id));
            assert!(crate::search::is_discover_category(option.id));
            assert_eq!(category_label(option.id), option.label);
        }
        for hidden in ["books", "games", "pictures", "software"] {
            assert!(!crate::search::is_discover_category(hidden));
        }
    }

    #[test]
    fn source_search_matches_names_and_engines_for_large_plugin_lists() {
        let plugin = |engine: &str, name: &str| InstalledPlugin {
            engine: engine.to_string(),
            name: name.to_string(),
            site_url: String::new(),
            categories: Vec::new(),
            version: None,
            author: None,
            source_url: None,
            enabled: true,
            installed_at: 0,
            updated_at: 0,
            last_error: None,
        };
        let french = plugin("cpasbien", "Cpasbien (french)");
        let rarbg = plugin("rarbg", "The RarBG AP");
        assert!(source_matches(&french, ""));
        assert!(source_matches(&french, "french"));
        assert!(source_matches(&french, "CPASBIEN"));
        assert!(source_matches(&rarbg, "rarbg ap"));
        assert!(!source_matches(&french, "rarbg"));
        assert!(!source_matches(&rarbg, "french"));
        assert!(source_matches(&rarbg, "the ap"));
        // 90+ plugins remain a bounded, searchable list, never a flat wall.
        assert_eq!(SOURCE_SEARCH_THRESHOLD, 8);
    }

    #[test]
    fn active_filter_count_tracks_advanced_filters() {
        let mut state = crate::core::state::SearchState::default();
        assert_eq!(active_filter_count(&state.chrome()), 0);
        state.engine = Some("minimal".to_string());
        state.content_category = "movie".to_string();
        state.min_seeders = 0;
        state.size_filter = DiscoverSizeFilter::From500MbTo2Gb;
        state.sort = SearchSort::Size;
        state.show_all = true;
        assert_eq!(active_filter_count(&state.chrome()), 6);
        assert_eq!(
            crate::core::state::SearchState::default().min_seeders,
            DEFAULT_MIN_SEEDERS
        );
        assert_eq!(DEFAULT_MIN_SEEDERS, 10);
        assert_eq!(format_thousands(3807), "3,807");
    }

    #[test]
    fn source_count_copy_is_plain_and_never_static_when_disabled() {
        assert_eq!(source_count_label(1, 1), "1 source enabled");
        assert_eq!(source_count_label(3, 3), "3 sources enabled");
        assert_eq!(source_count_label(1, 2), "1 of 2 sources enabled");
        assert_eq!(source_count_label(0, 3), "0 of 3 sources enabled");
    }

    #[test]
    fn summary_line_is_plain_and_omits_sources_and_timing() {
        let mut state = crate::core::state::SearchState {
            elapsed_ms: 1234,
            inspect_done: 2,
            inspect_total: 5,
            ..Default::default()
        };
        let mut summary = DiscoverSummary {
            confirmed: 2,
            checking: 3,
            no_video: 1,
            unavailable: 2,
            hidden_adult: 4,
            deferred: 6,
            ..Default::default()
        };
        let line = discover_summary_line(&state.chrome(), &summary);
        assert_eq!(
            line,
            "2 video torrents found · checking 2/5 · 1 without video · 2 unavailable · 4 adult hidden · 6 not checked"
        );
        assert!(!line.contains("source"));
        assert!(!line.contains(" ms"));
        assert!(!line.contains("confirmed video"));
        assert_eq!(
            discover_summary_line(&state.chrome(), &DiscoverSummary::default()),
            "No video torrents found"
        );
        summary.confirmed = 0;
        assert!(
            discover_summary_line(&state.chrome(), &summary).starts_with("No video torrents yet")
        );
        let deferred_only = DiscoverSummary {
            deferred: 4,
            ..Default::default()
        };
        assert_eq!(
            discover_summary_line(&state.chrome(), &deferred_only),
            "No video torrents yet · 4 not checked"
        );
        state.cancelled = true;
        summary.confirmed = 1;
        assert!(
            discover_summary_line(&state.chrome(), &summary)
                .starts_with("Search cancelled · 1 video torrent found")
        );
    }

    #[test]
    fn file_manager_opener_rejects_missing_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = tmp.path().join("missing-folder");
        let error = open_in_file_manager(&missing).unwrap_err();
        assert!(error.contains("plugin folder not found"), "{error}");
    }

    #[test]
    fn browser_opener_rejects_non_http_urls() {
        assert!(open_in_browser("javascript:alert(1)").is_err());
        assert!(open_in_browser("file:///etc/passwd").is_err());
        assert!(open_in_browser("not a url").is_err());
    }
}
