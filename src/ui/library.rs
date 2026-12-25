use crate::app::{AppView, DestructiveAction};
use crate::core::commands::Command;
use crate::core::state::{TorrentStatus, format_bytes};
use crate::library::models::LibraryEntry;
use crate::media::classify::VideoCategory;
use crate::media::model::{MediaItem, MediaLibraryView, SeriesGroup};
use crate::ui::components;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{
    button_with_icon, icon, primary_button_with_icon, progress_bar, source_unavailable_label,
    tooltip_text,
};
use gpui::{
    AnyElement, Context, FontWeight, ObjectFit, Window, div, img, list, prelude::*, px, rgb, rgba,
};
use gpui_icons::LucideIcon;
use std::rc::Rc;

/// Which media categories the Library shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LibraryFilter {
    #[default]
    All,
    Movies,
    TvShows,
    Anime,
    Other,
}

/// Which library sources are shown, independent of the media category.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LibrarySource {
    #[default]
    All,
    Torrents,
    Local,
}

/// Library presentation mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LibraryView {
    #[default]
    Grid,
    List,
}

/// Ordering of Library cards within each section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibrarySort {
    Recent,
    Name,
    Size,
}

impl LibraryFilter {
    pub fn matches_category(self, category: VideoCategory) -> bool {
        match self {
            Self::All => true,
            Self::Movies => category == VideoCategory::Movie,
            Self::TvShows => category == VideoCategory::TvShow,
            Self::Anime => category == VideoCategory::Anime,
            Self::Other => !matches!(
                category,
                VideoCategory::Movie | VideoCategory::TvShow | VideoCategory::Anime
            ),
        }
    }

    pub fn tabs() -> &'static [(Self, &'static str, &'static str)] {
        &[
            (Self::All, "library.filter.all", "All"),
            (Self::Movies, "library.filter.movies", "Movies"),
            (Self::TvShows, "library.filter.tvshows", "TV Shows"),
            (Self::Anime, "library.filter.anime", "Anime"),
            (Self::Other, "library.filter.other", "Other"),
        ]
    }
}

impl LibrarySource {
    pub fn shows_media(self) -> bool {
        matches!(self, Self::All | Self::Torrents)
    }

    pub fn shows_torrents(self) -> bool {
        matches!(self, Self::All | Self::Torrents)
    }

    pub fn shows_local(self) -> bool {
        matches!(self, Self::All | Self::Local)
    }

    pub fn options() -> &'static [(Self, &'static str, &'static str)] {
        &[
            (Self::All, "library.source.all", "All sources"),
            (Self::Torrents, "library.source.torrents", "Torrents"),
            (Self::Local, "library.source.local", "Local files"),
        ]
    }
}

/// Filter and sort library entries by source. Filtering decides section
/// visibility via [`LibrarySource`]; sorting orders entries within a section
/// (recent first, name A-Z, or largest first) with name as the deterministic
/// tie-break.
pub fn filter_and_sort(
    mut entries: Vec<LibraryEntry>,
    source: LibrarySource,
    sort: LibrarySort,
) -> Vec<LibraryEntry> {
    entries.retain(|e| match source {
        LibrarySource::All => true,
        LibrarySource::Torrents => !e.is_local,
        LibrarySource::Local => e.is_local,
    });
    // Build each comparison key once instead of lowercasing both names on
    // every comparison: the library is re-sorted on every frame it is shown.
    match sort {
        // Recent almost always settles on `added_at` alone, so caching a
        // lowercased name for every entry would cost more than it saves.
        LibrarySort::Recent => entries.sort_by(|a, b| {
            b.added_at
                .cmp(&a.added_at)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.id.cmp(&b.id))
        }),
        LibrarySort::Name => {
            entries.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.id.clone()))
        }
        LibrarySort::Size => entries.sort_by_cached_key(|entry| {
            (
                std::cmp::Reverse(entry.total_bytes),
                entry.name.to_lowercase(),
                entry.id.clone(),
            )
        }),
    }
    entries
}

fn query_matches(query: &str, values: &[&str]) -> bool {
    if query.is_empty() {
        return true;
    }
    values
        .iter()
        .any(|value| value.to_lowercase().contains(query))
}

fn entry_matches(entry: &LibraryEntry, query: &str) -> bool {
    let mut values = vec![entry.name.as_str()];
    if let Some(name) = &entry.selected_filename {
        values.push(name.as_str());
    }
    if let Some(path) = &entry.local_path
        && let Some(text) = path.to_str()
    {
        values.push(text);
    }
    query_matches(query, &values)
}

fn item_matches(item: &MediaItem, query: &str) -> bool {
    let mut values = vec![item.title.as_str(), item.torrent_name.as_str()];
    if let Some(series) = &item.series_title {
        values.push(series.as_str());
    }
    query_matches(query, &values)
}

fn series_matches(series: &SeriesGroup, query: &str) -> bool {
    if query_matches(query, &[series.title.as_str()]) {
        return true;
    }
    if let Some(overview) = &series.overview
        && query_matches(query, &[overview.as_str()])
    {
        return true;
    }
    series
        .seasons
        .iter()
        .flat_map(|season| season.episodes.iter())
        .any(|episode| item_matches(episode, query))
}

fn filtered_media_view(
    view: &MediaLibraryView,
    filter: LibraryFilter,
    query: &str,
) -> MediaLibraryView {
    let keep =
        |item: &MediaItem| filter.matches_category(item.category) && item_matches(item, query);
    let movies = view
        .movies
        .iter()
        .filter(|item| keep(item))
        .cloned()
        .collect();
    let other = view
        .other
        .iter()
        .filter(|item| keep(item))
        .cloned()
        .collect();
    let series = view
        .series
        .iter()
        .filter(|group| {
            filter.matches_category(group.category)
                && if query.is_empty() {
                    true
                } else {
                    series_matches(group, query)
                }
        })
        .cloned()
        .map(|mut group| {
            if !query.is_empty() && !query_matches(query, &[group.title.as_str()]) {
                // Keep matching episodes only when the series title itself
                // does not match the search.
                for season in &mut group.seasons {
                    season.episodes.retain(|ep| item_matches(ep, query));
                }
                group.seasons.retain(|season| !season.episodes.is_empty());
            }
            group
        })
        .collect();
    MediaLibraryView {
        movies,
        series,
        other,
    }
}

impl AppView {
    pub(crate) fn render_library(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let viewport_width = window.viewport_size().width.as_f32();
        let compact = viewport_width < 720.0;
        let filter = self.library_filter;
        let source = self.library_source;
        let raw_open = self.library_raw_torrents_open;
        let sort = self.library_sort;
        let view_mode = self.library_view;
        let query = self
            .library_search_input
            .read(cx)
            .text()
            .trim()
            .to_lowercase();

        let data = self.library_data_cached(filter, source, sort, &query);

        // The grid is measured against the workspace, not the whole window:
        // the navigation rail (232 px, or 64 px when collapsed) is not
        // available to the poster grid.
        let rail_width = crate::ui::shell::visible_sidebar_width(window, self.sidebar_collapsed);
        let workspace_width = (viewport_width - rail_width).max(320.0);
        let horizontal_padding = if compact {
            layout::CONTENT_PADDING_COMPACT * 2.0
        } else {
            layout::CONTENT_PADDING_X * 2.0
        };
        let available = (workspace_width - horizontal_padding).max(180.0);
        let grid_gap = layout::CARD_GAP;
        const MIN_POSTER_WIDTH: f32 = 168.0;
        let grid_cols =
            (((available + grid_gap) / (MIN_POSTER_WIDTH + grid_gap)).floor() as usize).clamp(1, 8);
        let card_width = ((available - grid_gap * (grid_cols.saturating_sub(1) as f32))
            / grid_cols as f32)
            .clamp(148.0, 220.0);
        // Every poster tile keeps the 2:3 artwork ratio.
        let poster_height = layout::poster_height(card_width);

        let view_toggle = div()
            .flex()
            .items_center()
            .gap_1()
            .p(px(2.0))
            .rounded(px(theme::RADIUS_MD))
            .bg(rgba(theme::control_glass()))
            .backdrop_blur(px(12.0))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .child(
                components::segmented_option(
                    "library.view.grid",
                    "Grid",
                    view_mode == LibraryView::Grid,
                )
                .aria_label("Grid view")
                .on_click(cx.listener(|view, _, _, cx| {
                    view.library_view = LibraryView::Grid;
                    cx.notify();
                })),
            )
            .child(
                components::segmented_option(
                    "library.view.list",
                    "List",
                    view_mode == LibraryView::List,
                )
                .aria_label("List view")
                .on_click(cx.listener(|view, _, _, cx| {
                    view.library_view = LibraryView::List;
                    cx.notify();
                })),
            );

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
                "library.heading",
                "Library",
                "Your media collection, all in one place.",
                None,
            ));

        if compact {
            content = content.child(div().w_full().child(self.library_search_input.clone()));
        }

        // Toolbar row 1: category tabs on the left, library search and the
        // grid/list switch on the right.
        let mut category_row = div()
            .flex()
            .items_center()
            .gap_4()
            .w_full()
            .min_w_0()
            // Tabs stay on the left; search and the view switch sit at the
            // trailing edge of the same toolbar row.
            .when(!compact, |el| el.justify_between());
        if source.shows_media() {
            category_row =
                category_row.child(div().flex().flex_wrap().items_center().gap_3().children(
                    LibraryFilter::tabs().iter().map(|(option, id, label)| {
                        components::underline_tab(*id, *label, filter == *option, None).on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.library_filter = *option;
                                cx.notify();
                            }),
                        )
                    }),
                ));
        }
        if !compact {
            category_row = category_row.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(div().w(px(240.0)).child(self.library_search_input.clone()))
                    .child(view_toggle),
            );
        } else {
            category_row = category_row.child(div().w_full().child(view_toggle));
        }
        content = content.child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .w_full()
                .min_w_0()
                .when(compact, |el| el.flex_wrap())
                .child(category_row),
        );

        let sort_control = div()
            .flex()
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
                    .items_center()
                    .gap_1()
                    .p(px(2.0))
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::surface()))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .child(
                        components::segmented_option(
                            "library.sort.recent",
                            "Recent",
                            sort == LibrarySort::Recent,
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.library_sort = LibrarySort::Recent;
                            cx.notify();
                        })),
                    )
                    .child(
                        components::segmented_option(
                            "library.sort.name",
                            "Name",
                            sort == LibrarySort::Name,
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.library_sort = LibrarySort::Name;
                            cx.notify();
                        })),
                    )
                    .child(
                        components::segmented_option(
                            "library.sort.size",
                            "Size",
                            sort == LibrarySort::Size,
                        )
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.library_sort = LibrarySort::Size;
                            cx.notify();
                        })),
                    ),
            );
        let source_control = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("Source"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .p(px(2.0))
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::surface()))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .children(LibrarySource::options().iter().map(|(option, id, label)| {
                        components::segmented_option(*id, *label, source == *option).on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.library_source = *option;
                                cx.notify();
                            }),
                        )
                    })),
            );
        // Toolbar row 2: independent source filter, sort order (with the
        // summary beside it). They stay together instead of floating apart.
        content = content.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .w_full()
                .gap_4()
                .when(compact, |el| el.items_start().gap_3())
                .when(!compact, |el| el.justify_between())
                .child(source_control)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_4()
                        .child({
                            let shown = data.media.movies.len()
                                + data.media.series.len()
                                + data.media.other.len()
                                + data.torrents.len()
                                + if raw_open { data.raw_torrents.len() } else { 0 }
                                + data.local.len();
                            div()
                                .id("library.count")
                                .role(gpui::Role::Status)
                                .aria_label(format!("{shown} items"))
                                .accessibility_id("library.count")
                                .debug_selector(|| "library.count".to_string())
                                .flex_shrink_0()
                                .text_size(px(theme::TYPE_LABEL))
                                .font_features(theme::tabular_numbers())
                                .text_color(rgb(theme::text_muted()))
                                .child(format!("{shown} item{}", if shown == 1 { "" } else { "s" }))
                        })
                        .child(sort_control),
                ),
        );

        let counts = (
            data.media.movies.len(),
            data.media.series.len(),
            data.media.other.len(),
            data.torrents.len(),
            data.raw_torrents.len(),
            data.local.len(),
            data.has_media,
            data.has_torrents,
            data.has_local,
        );
        let data = LibraryRowData {
            data: data.clone(),
            view_mode,
            card_width,
            poster_height,
            compact,
            columns: if view_mode == LibraryView::List {
                1
            } else {
                grid_cols
            },
        };
        let rows = Rc::new(library_rows(
            counts.0,
            counts.1,
            counts.2,
            &data.data.torrents,
            &data.data.raw_torrents,
            &data.data.local,
            filter,
            source,
            view_mode,
            data.columns,
            query.is_empty(),
            raw_open,
            counts.6,
            counts.7,
            counts.8,
        ));
        // Resetting the list every frame throws away its scroll position, so
        // only reset when the rows themselves change and remeasure in place
        // when the same rows are laid out differently (view mode, filter).
        let shape = (
            filter,
            source,
            sort,
            view_mode,
            query.clone(),
            rows.len(),
            counts.3,
            counts.4,
            counts.5,
            raw_open,
        );
        if shape != self.library_rows_shape {
            if self.library_list_state.item_count() != rows.len() {
                self.library_list_state.reset(rows.len());
            } else if !rows.is_empty() {
                self.library_list_state.remeasure_items(0..rows.len());
            }
            self.library_rows_shape = shape;
        }
        let data = Rc::new(data);
        let row_data = data.clone();
        let row_rows = rows.clone();
        let view_handle = cx.entity().downgrade();
        let list = list(
            self.library_list_state.clone(),
            move |index, _window, cx| {
                row_rows
                    .get(index)
                    .map(|row| {
                        view_handle
                            .update(cx, |view, cx| {
                                row_data.render_row(view, row, index == 0, cx)
                            })
                            .unwrap_or_else(|_| div().into_any_element())
                    })
                    .unwrap_or_else(|| div().into_any_element())
            },
        )
        .flex_1()
        .min_h_0()
        .w_full();

        let page = div()
            .flex()
            .flex_col()
            .size_full()
            .w_full()
            .child(content)
            .child(
                div()
                    .id("library.rows")
                    .role(gpui::Role::Group)
                    .aria_label("Library sections")
                    .accessibility_id("library.rows")
                    .debug_selector(|| "library.rows".to_string())
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when(compact, |el| el.px(px(16.0)))
                    .when(!compact, |el| el.px(px(layout::CONTENT_PADDING_X)))
                    .child(list),
            );
        library_page(page)
    }

    /// The first-run library panel with its call to action, or the compact
    /// "no matching media" panel when a category/search filters everything out.
    fn render_media_empty_panel(&mut self, first_run: bool, cx: &mut Context<Self>) -> AnyElement {
        let body = if first_run {
            let actions = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    primary_button_with_icon(
                        "library.empty_add_video",
                        "Add Video",
                        LucideIcon::Plus,
                    )
                    .on_click(cx.listener(|view, _, window, cx| view.open_add_video(window, cx))),
                )
                .child(
                    button_with_icon(
                        "library.empty_discover",
                        "Browse Discover",
                        LucideIcon::Compass,
                    )
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.navigate(crate::core::state::Screen::Search, cx);
                    })),
                )
                .into_any_element();
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .py(px(34.0))
                .px_4()
                .rounded(px(theme::RADIUS_LG))
                .bg(rgb(theme::surface()))
                .border_1()
                .border_color(rgba(theme::subtle_border()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(44.0))
                        .rounded_full()
                        .bg(rgba(theme::accent_alpha(0x26)))
                        .child(
                            icon(LucideIcon::Library)
                                .size(px(20.0))
                                .text_color(rgb(theme::accent_soft())),
                        ),
                )
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child("No media in your library yet"),
                )
                .child(
                    div()
                        .max_w(px(460.0))
                        .text_center()
                        .text_sm()
                        .text_color(rgb(theme::text_muted()))
                        .child("Play or add a video torrent from Discover and it is organized here as a movie or TV series, with its poster and subtitles."),
                )
                .child(actions)
                .into_any_element()
        } else {
            compact_empty_panel(
                "No matching media",
                "Try a different search or filter to find something in your library.",
            )
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .flex_shrink_0()
            .child(
                div().flex().items_center().justify_between().child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child("Media"),
                ),
            )
            .child(body)
            .into_any_element()
    }

    fn render_raw_torrents_toggle(
        &self,
        count: usize,
        open: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = format!("Raw torrents ({count})");
        let aria = format!("{label}, {}", if open { "expanded" } else { "collapsed" });
        components::focusable(
            div()
                .id("library.raw_torrents.toggle")
                .role(gpui::Role::Button)
                .aria_label(aria)
                .aria_expanded(open)
                .accessibility_id("library.raw_torrents.toggle")
                .debug_selector(|| "library.raw_torrents.toggle".to_string())
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .w_full()
                .p_3()
                .rounded(px(theme::RADIUS_MD))
                .bg(rgb(theme::surface()))
                .border_1()
                .border_color(rgba(theme::subtle_border()))
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::surface_elevated())))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(
                            icon(if open {
                                LucideIcon::ChevronDown
                            } else {
                                LucideIcon::ChevronRight
                            })
                            .size(px(16.0))
                            .text_color(rgb(theme::text_muted())),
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
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(theme::text()))
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme::text_muted()))
                                        .child("Manage torrents already shown as media cards."),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .child(if open { "Hide" } else { "Show" }),
                ),
        )
        .on_click(cx.listener(|view, _, _, cx| {
            view.library_raw_torrents_open = !view.library_raw_torrents_open;
            cx.notify();
        }))
        .into_any_element()
    }

    fn media_item_index(&self, item_id: &str) -> usize {
        self.coordinator
            .media_items()
            .iter()
            .position(|item| item.id == item_id)
            .unwrap_or(0)
    }

    pub(crate) fn media_item_playable(&self, item: &MediaItem) -> bool {
        self.coordinator
            .state()
            .torrents
            .iter()
            .any(|torrent| torrent.info_hash == item.info_hash && !torrent.files.is_empty())
    }

    /// True when this item's managed files were cleaned and playing it will
    /// re-download from its saved source.
    pub(crate) fn media_item_cleaned(&self, item: &MediaItem) -> bool {
        self.coordinator
            .state()
            .cleaned_torrents
            .contains(&item.info_hash)
    }

    /// What a library item can do right now. Every surface reads this one
    /// answer so a card never renders without a working action.
    pub(crate) fn media_item_action(&self, item: &MediaItem) -> components::MediaItemAction {
        if self.media_item_playable(item) {
            components::MediaItemAction::Playable
        } else if item.origin_reference().is_some() {
            components::MediaItemAction::Restorable
        } else {
            components::MediaItemAction::Unavailable
        }
    }

    fn render_media_card(
        &self,
        item: &MediaItem,
        view_mode: LibraryView,
        card_width: f32,
        _poster_height: f32,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let index = self.media_item_index(&item.id);
        let id_details = item.id.clone();
        let torrent_id = item.torrent_id.clone();
        let file_index = item.video.torrent_file_index;
        let action = self.media_item_action(item);
        let status_badge: Option<gpui::SharedString> = self
            .media_item_cleaned(item)
            .then(|| "Cleaned · re-download".into());
        // The category is already the poster badge, so the secondary line
        // carries the remaining facts only.
        let mut subtitle_parts: Vec<String> = Vec::new();
        if item.is_uncertain() {
            subtitle_parts.push("uncertain".to_string());
        }
        if let Some(year) = item.year {
            subtitle_parts.push(year.to_string());
        }
        if let Some(resolution) = &item.resolution {
            subtitle_parts.push(resolution.clone());
        }
        if let Some(label) = item.episode_label() {
            subtitle_parts.push(label);
        }
        let subtitle = subtitle_parts.join(" · ");
        let progress = self
            .coordinator
            .library()
            .history_for(&item.torrent_id, item.video.torrent_file_index)
            .filter(|history| history.duration > 0.0)
            .map(|history| (history.position / history.duration).clamp(0.0, 1.0) as f32);
        let restore_id = item.id.clone();
        let primary = if action == components::MediaItemAction::Playable {
            Some(
                components::card_primary_action(
                    format!("library.item.{index}.play"),
                    "Play",
                    LucideIcon::Play,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.handle_command(
                        Command::PlayTorrent {
                            torrent_id: torrent_id.clone(),
                            file_index,
                        },
                        cx,
                    );
                }))
                .into_any_element(),
            )
        } else if action == components::MediaItemAction::Restorable {
            Some(
                components::card_primary_action(
                    format!("library.item.{index}.restore"),
                    "Re-download",
                    LucideIcon::Download,
                )
                .tooltip(tooltip_text(
                    "Re-download: adds the saved magnet or torrent link again and downloads only this item",
                ))
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.handle_command(
                        Command::RestoreMediaSource {
                            item_id: restore_id.clone(),
                        },
                        cx,
                    );
                }))
                .into_any_element(),
            )
        } else {
            Some(
                source_unavailable_label(format!("library.item.{index}.source_unavailable"))
                    .into_any_element(),
            )
        };
        let details = components::card_icon_action(
            format!("library.item.{index}.details"),
            "Details",
            LucideIcon::Info,
            false,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            view.coordinator.open_media_details(&id_details);
            cx.notify();
        }))
        .into_any_element();
        let actions = components::card_action_row(primary, vec![details]);
        let poster = item.poster().map(std::path::PathBuf::from);
        if view_mode == LibraryView::List {
            return render_library_row(
                format!("library.item.{index}.row"),
                item.title.clone(),
                subtitle,
                item.category.label(),
                poster,
                progress,
                actions,
                compact,
                "library.item",
                status_badge,
            );
        }
        // An item whose torrent and saved source are both gone takes a warning
        // boundary on its poster, so it never reads as a playable title at a
        // glance (spec §8.4). The tile sits on a subtle panel so the title and
        // the action row belong to the artwork instead of floating under it.
        let inner_width = (card_width - CARD_PANEL_PADDING * 2.0).max(120.0);
        let inner_height = layout::poster_height(inner_width);
        card_panel(
            components::media_poster_card(
                format!("library.item.{index}.card"),
                item.title.clone(),
                subtitle,
                item.category.label(),
                components::artwork_from_path(poster),
                inner_width,
                inner_height,
                progress,
                actions,
                action == components::MediaItemAction::Unavailable,
                status_badge,
            )
            .into_any_element(),
            card_width,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn render_series_card(
        &self,
        index: usize,
        series: &SeriesGroup,
        view_mode: LibraryView,
        card_width: f32,
        _poster_height: f32,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = series.key.clone();
        let subtitle = format!(
            "{} · {} season{} · {} episode{}",
            series.category.label(),
            series.seasons.len(),
            if series.seasons.len() == 1 { "" } else { "s" },
            series.episode_count,
            if series.episode_count == 1 { "" } else { "s" }
        );
        let episodes = button_with_icon(
            format!("library.series.{index}.details"),
            "Episodes",
            LucideIcon::ListVideo,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            view.coordinator.state_mut().search.details_series_key = Some(key.clone());
            cx.notify();
        }))
        .into_any_element();
        let actions = components::card_action_row(Some(episodes), Vec::new());
        let poster = series.poster_path.clone().map(std::path::PathBuf::from);
        if view_mode == LibraryView::List {
            return render_library_row(
                format!("library.series.{index}.row"),
                series.title.clone(),
                subtitle,
                series.category.label(),
                poster,
                None,
                actions,
                compact,
                "library.series",
                None,
            );
        }
        let inner_width = (card_width - CARD_PANEL_PADDING * 2.0).max(120.0);
        let inner_height = layout::poster_height(inner_width);
        card_panel(
            components::media_poster_card(
                format!("library.series.{index}.card"),
                series.title.clone(),
                subtitle,
                series.category.label(),
                components::artwork_from_path(poster),
                inner_width,
                inner_height,
                None,
                actions,
                false,
                None,
            )
            .into_any_element(),
            card_width,
        )
    }

    fn render_torrent_card(
        &self,
        entry: &LibraryEntry,
        view_mode: LibraryView,
        card_width: f32,
        poster_height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id_details = entry.id.clone();
        let id_play = entry.id.clone();
        let id_pause = entry.id.clone();
        let id_resume = entry.id.clone();
        let id_remove = entry.id.clone();
        let name_remove = entry.name.clone();
        let dir_remove = entry.download_dir.clone();
        let file_index = entry.file_index;
        let playable = entry.can_play && file_index.is_some();
        let can_pause = matches!(
            entry.status,
            TorrentStatus::Downloading | TorrentStatus::Queued
        );
        let can_resume = matches!(
            entry.status,
            TorrentStatus::Paused | TorrentStatus::Failed | TorrentStatus::AwaitingSelection
        ) && file_index.is_some();
        // Torrent artwork: a cached poster wins, otherwise the generated
        // thumbnail's real lifecycle state (pending vs unavailable).
        let thumbnail_state = match self.coordinator.poster_for_torrent(&entry.id) {
            Some(path) => crate::core::state::ArtworkState::Ready(path),
            None => match entry.file_index {
                Some(fi) => self.coordinator.artwork_state_for_torrent(&entry.id, fi),
                None => crate::core::state::ArtworkState::Unavailable,
            },
        };
        let thumbnail = match &thumbnail_state {
            crate::core::state::ArtworkState::Ready(path) => Some(path.clone()),
            _ => None,
        };
        // The title already names the file when a single file is selected, so
        // the secondary line carries the size only in that case.
        let subtitle = if entry.selected_count > 1 {
            format!(
                "{} files selected · {}",
                entry.selected_count,
                format_bytes(entry.total_bytes)
            )
        } else {
            match entry.selected_filename.clone() {
                Some(file) if file != entry.name => {
                    format!("{file} · {}", format_bytes(entry.total_bytes))
                }
                _ => format_bytes(entry.total_bytes),
            }
        };
        let cleaned = self
            .coordinator
            .state()
            .cleaned_torrents
            .contains(&entry.id);
        let status_label = if cleaned {
            "Cleaned · re-download"
        } else {
            entry.status.label()
        };
        let primary = playable.then(|| {
            components::card_primary_action(
                format!("library.torrent.{}.play", entry.id),
                "Play",
                LucideIcon::Play,
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                if let Some(fi) = file_index {
                    view.handle_command(
                        Command::PlayTorrent {
                            torrent_id: id_play.clone(),
                            file_index: fi,
                        },
                        cx,
                    );
                }
            }))
            .into_any_element()
        });
        let mut secondary: Vec<AnyElement> = Vec::new();
        if can_pause {
            secondary.push(
                components::card_icon_action(
                    format!("library.torrent.{}.pause", entry.id),
                    "Pause",
                    LucideIcon::Pause,
                    false,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.handle_command(
                        Command::PauseDownload {
                            torrent_id: id_pause.clone(),
                        },
                        cx,
                    );
                }))
                .into_any_element(),
            );
        }
        if can_resume {
            secondary.push(
                components::card_icon_action(
                    format!("library.torrent.{}.resume", entry.id),
                    "Resume",
                    LucideIcon::Play,
                    false,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.handle_command(
                        Command::ResumeDownload {
                            torrent_id: id_resume.clone(),
                        },
                        cx,
                    );
                }))
                .into_any_element(),
            );
        }
        secondary.push(
            components::card_icon_action(
                format!("library.torrent.{}.details", entry.id),
                "Details",
                LucideIcon::Info,
                false,
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                view.coordinator.select_torrent(id_details.clone());
                cx.notify();
            }))
            .into_any_element(),
        );
        secondary.push(
            components::card_icon_action(
                format!("library.torrent.{}.remove", entry.id),
                "Remove",
                LucideIcon::Trash,
                true,
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                view.request_confirmation(
                    DestructiveAction::RemoveTorrent {
                        torrent_id: id_remove.clone(),
                        name: name_remove.clone(),
                        download_dir: dir_remove.clone(),
                        delete_files: false,
                    },
                    cx,
                );
            }))
            .into_any_element(),
        );
        let actions = components::card_action_row(primary, secondary);
        if view_mode == LibraryView::List {
            return render_library_row(
                format!("library.torrent.{}.row", entry.id),
                entry.name.clone(),
                subtitle,
                status_label,
                thumbnail,
                Some(entry.progress_fraction),
                actions,
                false,
                "library.torrent",
                None,
            );
        }
        components::media_poster_card(
            format!("library.torrent.{}.card", entry.id),
            entry.name.clone(),
            subtitle,
            status_label,
            thumbnail_state.clone(),
            card_width,
            poster_height,
            Some(entry.progress_fraction),
            actions,
            false,
            None,
        )
        .into_any_element()
    }

    fn render_local_card(
        &self,
        entry: &LibraryEntry,
        view_mode: LibraryView,
        card_width: f32,
        poster_height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = entry.local_path.clone();
        let thumbnail_state = match entry.local_path.as_ref() {
            Some(path) => self.coordinator.artwork_state_for_local(path),
            None => crate::core::state::ArtworkState::Unavailable,
        };
        let thumbnail = match &thumbnail_state {
            crate::core::state::ArtworkState::Ready(path) => Some(path.clone()),
            _ => None,
        };
        // The title is the file name itself, so the path is not repeated:
        // the secondary line shows where the file lives.
        let subtitle = entry
            .local_path
            .as_ref()
            .and_then(|p| p.parent().map(|dir| dir.display().to_string()))
            .unwrap_or_else(|| entry.name.clone());
        let play = components::card_primary_action(
            format!("library.local.{}.play", entry.id),
            "Play",
            LucideIcon::Play,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            if let Some(path) = path.clone() {
                view.handle_command(Command::OpenLocalFile { path }, cx);
            }
        }))
        .into_any_element();
        let actions = components::card_action_row(Some(play), Vec::new());
        if view_mode == LibraryView::List {
            return render_library_row(
                format!("library.local.{}.row", entry.id),
                entry.name.clone(),
                subtitle,
                "Local",
                thumbnail,
                None,
                actions,
                false,
                "library.local",
                None,
            );
        }
        components::media_poster_card(
            format!("library.local.{}.card", entry.id),
            entry.name.clone(),
            subtitle,
            "Local",
            thumbnail_state.clone(),
            card_width,
            poster_height,
            None,
            actions,
            false,
            None,
        )
        .into_any_element()
    }
}

/// Library page shell: the header block stays put and the row list under it
/// owns the scroll, so only the rows in view are built.
impl AppView {
    /// Filter, sort and search the library once per change instead of once per
    /// frame: the rows hold this `Rc` and only rebuild when the data, the filter
    /// or the search text changes.
    pub(crate) fn library_data_cached(
        &mut self,
        filter: LibraryFilter,
        source: LibrarySource,
        sort: LibrarySort,
        query: &str,
    ) -> Rc<LibraryData> {
        let fingerprint = self.coordinator.library_view_fingerprint();
        if let Some((
            cached_fingerprint,
            cached_filter,
            cached_source,
            cached_sort,
            cached_query,
            data,
        )) = &self.library_view_cache
            && *cached_fingerprint == fingerprint
            && *cached_filter == filter
            && *cached_source == source
            && *cached_sort == sort
            && cached_query == query
        {
            return data.clone();
        }
        let grouped = self.media_library_cached();
        let has_media =
            !(grouped.movies.is_empty() && grouped.series.is_empty() && grouped.other.is_empty());
        let torrent_entries = self.coordinator.library_entries();
        let local_entries = self.coordinator.local_entries();
        let has_torrents = !torrent_entries.is_empty();
        let has_local = !local_entries.is_empty();

        let mut torrents = filter_and_sort(torrent_entries, source, sort);
        torrents.retain(|entry| entry_matches(entry, query));
        let mut local = filter_and_sort(local_entries, source, sort);
        local.retain(|entry| entry_matches(entry, query));
        let media = if source.shows_media() {
            filtered_media_view(&grouped, filter, query)
        } else {
            MediaLibraryView::default()
        };
        // Torrents already represented by a Media card stay out of the main
        // torrent section; their raw rows live behind the disclosure so each
        // item appears once in the default view.
        let represented: std::collections::HashSet<String> = self
            .coordinator
            .media_items()
            .iter()
            .flat_map(|item| [item.torrent_id.clone(), item.info_hash.clone()])
            .collect();
        let (raw_torrents, torrents): (Vec<LibraryEntry>, Vec<LibraryEntry>) = torrents
            .into_iter()
            .partition(|entry| represented.contains(&entry.id));
        let data = Rc::new(LibraryData {
            media,
            torrents,
            raw_torrents,
            local,
            has_media,
            has_torrents,
            has_local,
        });
        self.library_view_cache = Some((
            fingerprint,
            filter,
            source,
            sort,
            query.to_string(),
            data.clone(),
        ));
        data
    }
}

fn library_page(content: impl IntoElement) -> AnyElement {
    div()
        .id("library.screen")
        .role(gpui::Role::Group)
        .aria_label("Library")
        .accessibility_id("library.screen")
        .debug_selector(|| "library.screen".to_string())
        .size_full()
        .overflow_hidden()
        .child(content)
        .into_any_element()
}

fn compact_empty_panel(title: &str, body: &str) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .py(px(28.0))
        .px_4()
        .rounded(px(theme::RADIUS_LG))
        .bg(rgb(theme::surface()))
        .border_1()
        .border_color(rgba(theme::subtle_border()))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::text()))
                .child(title.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::text_muted()))
                .child(body.to_string()),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
/// Padding inside a Library media card panel.
const CARD_PANEL_PADDING: f32 = 8.0;

/// Wraps a poster tile in the subtle glass panel that groups its artwork,
/// title, metadata and actions as one item.
fn card_panel(tile: AnyElement, width: f32) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .w(px(width))
        .p(px(CARD_PANEL_PADDING))
        .rounded(px(theme::RADIUS_XL))
        .bg(rgba(theme::control_glass()))
        .backdrop_blur(px(12.0))
        .border_1()
        .border_color(rgba(theme::subtle_border()))
        .hover(|style| style.border_color(rgba(theme::accent_alpha(0x66))))
        .child(tile)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_library_row(
    id: impl Into<gpui::ElementId>,
    title: String,
    subtitle: String,
    badge: &'static str,
    thumbnail: Option<std::path::PathBuf>,
    progress: Option<f32>,
    actions: AnyElement,
    compact: bool,
    _registry_prefix: &'static str,
    status_badge: Option<gpui::SharedString>,
) -> AnyElement {
    let id = id.into();
    let id_string = id.to_string();
    let debug_id = id_string.clone();
    let status_debug_id = format!("{id_string}.status-badge");
    let preview: AnyElement = match thumbnail {
        Some(path) => img(path)
            .size_full()
            .rounded(px(theme::RADIUS_MD))
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => components::poster_placeholder(&title, LucideIcon::Film, false),
    };
    let percent = progress.map(|f| format!("{:.0}%", f.clamp(0.0, 1.0) * 100.0));
    div()
        .id(id)
        .role(gpui::Role::Group)
        .aria_label(title.clone())
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .when(compact, |el| el.flex_col().items_start().gap_3().p_3())
        .when(!compact, |el| {
            el.items_center().gap_4().px(px(12.0)).py(px(10.0))
        })
        .w_full()
        .hover(|style| style.bg(rgb(theme::surface_elevated())))
        .child(
            div()
                .relative()
                .flex_shrink_0()
                // List view uses a 2:3 poster so the artwork reads as a media
                // tile rather than a wide banner.
                .w(px(if compact { 72.0 } else { 56.0 }))
                .h(px(if compact { 108.0 } else { 84.0 }))
                .rounded(px(theme::RADIUS_MD))
                .overflow_hidden()
                .bg(rgb(theme::elevated()))
                .border_1()
                .border_color(rgba(theme::subtle_border()))
                .child(preview),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .flex_1()
                .min_w_0()
                .w_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(theme::TYPE_CARD_TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::text()))
                                .truncate()
                                .child(title),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(7.0))
                                .py(px(2.0))
                                .rounded(px(theme::RADIUS_SM))
                                .bg(rgb(theme::elevated()))
                                .text_size(px(theme::TYPE_CAPTION))
                                .text_color(rgb(theme::text_muted()))
                                .child(badge),
                        )
                        .when_some(status_badge, |el, status| {
                            let status_label = status.to_string();
                            let debug_status = status_debug_id.clone();
                            el.child(
                                div()
                                    .id(status_debug_id.clone())
                                    .role(gpui::Role::Status)
                                    .aria_label(status_label)
                                    .accessibility_id(status_debug_id.clone())
                                    .debug_selector(move || debug_status.clone())
                                    .flex_shrink_0()
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(theme::RADIUS_SM))
                                    .bg(rgb(theme::accent_soft()))
                                    .text_size(px(theme::TYPE_CAPTION))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme::accent()))
                                    .child(status),
                            )
                        }),
                )
                .child(
                    div()
                        .text_size(px(theme::TYPE_LABEL))
                        .text_color(rgb(theme::text_muted()))
                        .truncate()
                        .child(subtitle),
                )
                .when_some(progress, |el, fraction| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .w_full()
                            .pt(px(2.0))
                            .child(div().flex_1().min_w_0().child(progress_bar(fraction)))
                            .when_some(percent, |row, percent| {
                                row.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(theme::TYPE_CAPTION))
                                        .font_family(theme::FONT_MONO)
                                        .font_features(theme::tabular_numbers())
                                        .text_color(rgb(theme::text_muted()))
                                        .child(percent),
                                )
                            }),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .flex_shrink_0()
                .child(actions),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::state::TorrentStatus;
    use std::path::PathBuf;

    fn entry(
        id: &str,
        name: &str,
        added_at: i64,
        total_bytes: u64,
        is_local: bool,
    ) -> LibraryEntry {
        LibraryEntry {
            id: id.to_string(),
            name: name.to_string(),
            selected_filename: None,
            selected_count: 0,
            status: TorrentStatus::Completed,
            progress_fraction: 0.0,
            progress_bytes: 0,
            total_bytes,
            download_bps: 0,
            upload_bps: 0,
            download_dir: PathBuf::from("/tmp"),
            file_index: None,
            local_path: if is_local {
                Some(PathBuf::from("/tmp/local.mp4"))
            } else {
                None
            },
            is_local,
            can_play: true,
            added_at,
        }
    }

    fn ids(entries: &[LibraryEntry]) -> Vec<&str> {
        entries.iter().map(|e| e.id.as_str()).collect()
    }

    #[test]
    fn filters_keep_only_matching_entries() {
        let entries = vec![
            entry("t1", "Torrent One", 10, 100, false),
            entry("l1", "Local One", 20, 200, true),
        ];
        assert_eq!(
            ids(&filter_and_sort(
                entries.clone(),
                LibrarySource::All,
                LibrarySort::Recent
            )),
            vec!["l1", "t1"]
        );
        assert_eq!(
            ids(&filter_and_sort(
                entries.clone(),
                LibrarySource::Torrents,
                LibrarySort::Recent
            )),
            vec!["t1"]
        );
        assert_eq!(
            ids(&filter_and_sort(
                entries,
                LibrarySource::Local,
                LibrarySort::Recent
            )),
            vec!["l1"]
        );
    }

    #[test]
    fn sorts_by_name_and_size_with_name_tiebreak() {
        let entries = vec![
            entry("b", "Beta", 10, 50, false),
            entry("a", "alpha", 20, 80, false),
            entry("c", "Gamma", 30, 80, false),
        ];
        assert_eq!(
            ids(&filter_and_sort(
                entries.clone(),
                LibrarySource::All,
                LibrarySort::Name
            )),
            vec!["a", "b", "c"]
        );
        assert_eq!(
            ids(&filter_and_sort(
                entries,
                LibrarySource::All,
                LibrarySort::Size
            )),
            vec!["a", "c", "b"]
        );
    }

    #[test]
    fn recent_sort_breaks_ties_by_name() {
        let entries = vec![
            entry("b", "Beta", 10, 50, false),
            entry("a", "Alpha", 10, 50, false),
            entry("c", "Charlie", 20, 50, false),
        ];
        assert_eq!(
            ids(&filter_and_sort(
                entries,
                LibrarySource::All,
                LibrarySort::Recent
            )),
            vec!["c", "a", "b"]
        );
    }

    #[test]
    fn media_category_filter_matches_supported_categories() {
        assert!(LibraryFilter::Movies.matches_category(VideoCategory::Movie));
        assert!(!LibraryFilter::Movies.matches_category(VideoCategory::TvShow));
        assert!(LibraryFilter::TvShows.matches_category(VideoCategory::TvShow));
        assert!(LibraryFilter::Anime.matches_category(VideoCategory::Anime));
        assert!(LibraryFilter::Other.matches_category(VideoCategory::Documentary));
    }
}

/// One lazily rendered row of the library page.
#[derive(Clone)]
pub(crate) enum LibraryRow {
    /// A section or group heading ("Movies", "Torrents", ...).
    Heading {
        id: &'static str,
        title: &'static str,
        subtitle: Option<String>,
    },
    /// Invisible landmark that keeps the media section id present while the
    /// cards themselves live in lazily rendered rows.
    Marker {
        id: &'static str,
        label: &'static str,
    },
    /// A slice of cards from one of the library lists.
    Cards {
        kind: LibraryCardKind,
        start: usize,
        count: usize,
        first: bool,
        last: bool,
    },
    /// The first-run panel with add/browse actions, or the compact no-match
    /// panel when a category/search filters everything out.
    MediaEmpty { first_run: bool },
    /// The short "nothing here" panel for an empty section.
    SectionEmpty {
        id: &'static str,
        title: &'static str,
        body: &'static str,
        query_empty: bool,
    },
    /// Collapsed-by-default entry point for raw torrent rows already
    /// represented by media cards.
    RawTorrentsToggle { count: usize, open: bool },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LibraryCardKind {
    Movies,
    Series,
    Other,
    Torrents,
    RawTorrents,
    Local,
}

/// Everything the library page shows, filtered and sorted once per change of
/// the underlying data, the source, the media category or the search text.
/// Kept in an `Rc` so the lazy rows share it instead of rebuilding it each
/// frame.
pub(crate) struct LibraryData {
    pub media: MediaLibraryView,
    /// Torrents without a media item, shown directly in the Torrents section.
    pub torrents: Vec<LibraryEntry>,
    /// Torrents represented by media cards, listed under the raw disclosure.
    pub raw_torrents: Vec<LibraryEntry>,
    pub local: Vec<LibraryEntry>,
    pub has_media: bool,
    pub has_torrents: bool,
    pub has_local: bool,
}

/// The data every row renderer reads, held in shared handles so the lazy list
/// closure can build a row without borrowing the view.
pub(crate) struct LibraryRowData {
    data: Rc<LibraryData>,
    view_mode: LibraryView,
    card_width: f32,
    poster_height: f32,
    compact: bool,
    columns: usize,
}

impl LibraryRowData {
    fn len_of(&self, kind: LibraryCardKind) -> usize {
        match kind {
            LibraryCardKind::Movies => self.data.media.movies.len(),
            LibraryCardKind::Series => self.data.media.series.len(),
            LibraryCardKind::Other => self.data.media.other.len(),
            LibraryCardKind::Torrents => self.data.torrents.len(),
            LibraryCardKind::RawTorrents => self.data.raw_torrents.len(),
            LibraryCardKind::Local => self.data.local.len(),
        }
    }

    fn render_row(
        &self,
        view: &mut AppView,
        row: &LibraryRow,
        first_row: bool,
        cx: &mut Context<AppView>,
    ) -> AnyElement {
        let element = self.render_row_inner(view, row, first_row, cx);
        // The list stacks rows flush, so the spacing the sections used to get
        // from their container gap is applied per row instead.
        let (top, bottom) = match row {
            LibraryRow::Heading { .. } => (if first_row { 0.0 } else { 20.0 }, 12.0),
            LibraryRow::MediaEmpty { .. } => (0.0, 16.0),
            LibraryRow::Cards { .. } => (0.0, 16.0),
            LibraryRow::SectionEmpty { .. } => (0.0, 16.0),
            LibraryRow::RawTorrentsToggle { .. } => (0.0, 16.0),
            LibraryRow::Marker { .. } => (0.0, 0.0),
        };
        div()
            .w_full()
            .pt(px(top))
            .pb(px(bottom))
            .child(element)
            .into_any_element()
    }

    // The row models hand out `&&'static str`; the elements take `&str`, so the
    // explicit deref is the value that compiles.
    #[allow(clippy::explicit_auto_deref)]
    fn render_row_inner(
        &self,
        view: &mut AppView,
        row: &LibraryRow,
        _first_row: bool,
        cx: &mut Context<AppView>,
    ) -> AnyElement {
        match row {
            LibraryRow::Heading {
                id,
                title,
                subtitle,
            } => {
                let heading = div().flex().flex_col().gap_1().child(
                    div()
                        .text_size(px(theme::TYPE_SECTION_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child(*title),
                );
                let heading = match subtitle {
                    Some(subtitle) => heading.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(subtitle.clone()),
                    ),
                    None => heading,
                };
                div()
                    .id(*id)
                    .role(gpui::Role::Group)
                    .aria_label(*title)
                    .accessibility_id(*id)
                    .debug_selector(move || id.to_string())
                    .w_full()
                    .flex_shrink_0()
                    .child(heading)
                    .into_any_element()
            }
            LibraryRow::Marker { id, label } => div()
                .id(*id)
                .role(gpui::Role::Group)
                .aria_label(*label)
                .accessibility_id(*id)
                .debug_selector(move || id.to_string())
                .w_full()
                .into_any_element(),
            LibraryRow::MediaEmpty { first_run } => div()
                .id("library.section.media")
                .role(gpui::Role::Group)
                .aria_label("Media library")
                .accessibility_id("library.section.media")
                .debug_selector(|| "library.section.media".to_string())
                .w_full()
                .flex_shrink_0()
                .child(view.render_media_empty_panel(*first_run, cx))
                .into_any_element(),
            LibraryRow::SectionEmpty {
                id,
                title,
                body,
                query_empty,
            } => div()
                .id(*id)
                .role(gpui::Role::Group)
                .aria_label(*title)
                .accessibility_id(*id)
                .debug_selector(move || id.to_string())
                .w_full()
                .flex_shrink_0()
                .child(compact_empty_panel(
                    if *query_empty {
                        *title
                    } else {
                        "No matching items"
                    },
                    if *query_empty {
                        body
                    } else {
                        "Try a different search or clear the search field."
                    },
                ))
                .into_any_element(),
            LibraryRow::RawTorrentsToggle { count, open } => div()
                .id("library.section.raw_torrents")
                .role(gpui::Role::Group)
                .aria_label("Raw torrents")
                .accessibility_id("library.section.raw_torrents")
                .debug_selector(|| "library.section.raw_torrents".to_string())
                .w_full()
                .flex_shrink_0()
                .child(view.render_raw_torrents_toggle(*count, *open, cx))
                .into_any_element(),
            LibraryRow::Cards {
                kind,
                start,
                count,
                first,
                last,
            } => self.render_card_row(view, *kind, *start, *count, *first, *last, cx),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_card_row(
        &self,
        view: &mut AppView,
        kind: LibraryCardKind,
        start: usize,
        count: usize,
        first: bool,
        last: bool,
        cx: &mut Context<AppView>,
    ) -> AnyElement {
        let end = (start + count).min(self.len_of(kind));
        let mut cells: Vec<AnyElement> = Vec::with_capacity(end.saturating_sub(start));
        for index in start..end {
            let card = match kind {
                LibraryCardKind::Movies => view.render_media_card(
                    &self.data.media.movies[index],
                    self.view_mode,
                    self.card_width,
                    self.poster_height,
                    self.compact,
                    cx,
                ),
                LibraryCardKind::Series => view.render_series_card(
                    index,
                    &self.data.media.series[index],
                    self.view_mode,
                    self.card_width,
                    self.poster_height,
                    self.compact,
                    cx,
                ),
                LibraryCardKind::Other => view.render_media_card(
                    &self.data.media.other[index],
                    self.view_mode,
                    self.card_width,
                    self.poster_height,
                    self.compact,
                    cx,
                ),
                LibraryCardKind::Torrents => view.render_torrent_card(
                    &self.data.torrents[index],
                    self.view_mode,
                    self.card_width,
                    self.poster_height,
                    cx,
                ),
                LibraryCardKind::RawTorrents => view.render_torrent_card(
                    &self.data.raw_torrents[index],
                    self.view_mode,
                    self.card_width,
                    self.poster_height,
                    cx,
                ),
                LibraryCardKind::Local => view.render_local_card(
                    &self.data.local[index],
                    self.view_mode,
                    self.card_width,
                    self.poster_height,
                    cx,
                ),
            };
            cells.push(card);
        }
        if self.view_mode == LibraryView::List {
            // One card per row, drawn as a slice of the section's card: the
            // borders line up across rows, so the group still reads as one
            // panel even though every row is built separately.
            let mut cell = div()
                .w_full()
                .bg(rgb(theme::surface()))
                .border_l_1()
                .border_r_1()
                .border_color(rgba(theme::subtle_border()))
                .when(!first, |el| {
                    el.border_t_1().border_color(rgba(theme::subtle_border()))
                })
                .when(first, |el| el.rounded_t(px(theme::RADIUS_LG)))
                .when(last, |el| el.rounded_b(px(theme::RADIUS_LG)))
                .overflow_hidden()
                .children(cells);
            if last {
                cell = cell.border_b_1().border_color(rgba(theme::subtle_border()));
            }
            return cell.into_any_element();
        }
        div()
            .flex()
            .items_start()
            .gap_4()
            .w_full()
            .flex_shrink_0()
            .children(cells)
            .into_any_element()
    }
}

/// Builds the visible row model for the current media category, source, sort
/// and search.
#[allow(clippy::too_many_arguments)]
pub(crate) fn library_rows(
    movie_count: usize,
    series_count: usize,
    other_count: usize,
    torrents: &[LibraryEntry],
    raw_torrents: &[LibraryEntry],
    local: &[LibraryEntry],
    filter: LibraryFilter,
    source: LibrarySource,
    view_mode: LibraryView,
    columns: usize,
    query_empty: bool,
    raw_open: bool,
    has_media_content: bool,
    has_torrents: bool,
    has_local: bool,
) -> Vec<LibraryRow> {
    let columns = columns.max(1);
    let mut rows: Vec<LibraryRow> = Vec::new();
    let push_group = |rows: &mut Vec<LibraryRow>, kind: LibraryCardKind, total: usize| {
        if total == 0 {
            return;
        }
        let per_row = if view_mode == LibraryView::List {
            1
        } else {
            columns
        };
        let mut start = 0;
        while start < total {
            let count = per_row.min(total - start);
            rows.push(LibraryRow::Cards {
                kind,
                start,
                count,
                first: start == 0,
                last: start + count >= total,
            });
            start += count;
        }
    };

    let has_any_content = has_media_content || has_torrents || has_local;
    if !has_any_content {
        // One empty state for a new library; source-specific empty panels only
        // when the user explicitly selects that source.
        match source {
            LibrarySource::All => {
                rows.push(LibraryRow::MediaEmpty {
                    first_run: filter == LibraryFilter::All && query_empty,
                });
            }
            LibrarySource::Torrents => {
                rows.push(LibraryRow::Heading {
                    id: "library.section.torrents",
                    title: "Torrents",
                    subtitle: Some("0 torrents".to_string()),
                });
                rows.push(LibraryRow::SectionEmpty {
                    id: "library.section.torrents.empty",
                    title: "No torrents in your library.",
                    body: "Add a magnet link or .torrent from Add Video to see it here.",
                    query_empty,
                });
            }
            LibrarySource::Local => {
                rows.push(LibraryRow::Heading {
                    id: "library.section.local",
                    title: "Local files",
                    subtitle: Some("0 local files".to_string()),
                });
                rows.push(LibraryRow::SectionEmpty {
                    id: "library.section.local.empty",
                    title: "No local files opened yet.",
                    body: "Open a local video from Home to build your library.",
                    query_empty,
                });
            }
        }
        return rows;
    }

    let media_total = movie_count + series_count + other_count;
    if source.shows_media() {
        if media_total > 0 {
            rows.push(LibraryRow::Marker {
                id: "library.section.media",
                label: "Media library",
            });
            if movie_count > 0 {
                rows.push(LibraryRow::Heading {
                    id: "library.section.movies",
                    title: "Movies",
                    subtitle: None,
                });
                push_group(&mut rows, LibraryCardKind::Movies, movie_count);
            }
            if series_count > 0 {
                rows.push(LibraryRow::Heading {
                    id: "library.section.series",
                    title: "TV Shows & Anime",
                    subtitle: None,
                });
                push_group(&mut rows, LibraryCardKind::Series, series_count);
            }
            if other_count > 0 {
                rows.push(LibraryRow::Heading {
                    id: "library.section.other",
                    title: "Other videos",
                    subtitle: None,
                });
                push_group(&mut rows, LibraryCardKind::Other, other_count);
            }
        } else if has_media_content || filter != LibraryFilter::All || !query_empty {
            rows.push(LibraryRow::MediaEmpty { first_run: false });
        }
    }

    if source.shows_torrents() {
        let has_visible_torrents = !torrents.is_empty() || !raw_torrents.is_empty();
        if has_visible_torrents || source == LibrarySource::Torrents {
            let subtitle = if !query_empty && has_visible_torrents {
                Some("Filtered by search".to_string())
            } else if has_visible_torrents {
                match (!torrents.is_empty(), !raw_torrents.is_empty()) {
                    (true, true) => {
                        Some(format!("{} without media · raw rows below", torrents.len()))
                    }
                    (true, false) => Some(format!("{} without media", torrents.len())),
                    (false, true) => Some("Shown as media cards; raw rows below".to_string()),
                    (false, false) => None,
                }
            } else if has_torrents {
                Some("Filtered by search".to_string())
            } else {
                Some("0 torrents".to_string())
            };
            rows.push(LibraryRow::Heading {
                id: "library.section.torrents",
                title: "Torrents",
                subtitle,
            });
            if has_visible_torrents {
                push_group(&mut rows, LibraryCardKind::Torrents, torrents.len());
                if !raw_torrents.is_empty() {
                    rows.push(LibraryRow::RawTorrentsToggle {
                        count: raw_torrents.len(),
                        open: raw_open,
                    });
                    if raw_open {
                        push_group(&mut rows, LibraryCardKind::RawTorrents, raw_torrents.len());
                    }
                }
            } else {
                rows.push(LibraryRow::SectionEmpty {
                    id: "library.section.torrents.empty",
                    title: "No torrents in your library.",
                    body: "Add a magnet link or .torrent from Add Video to see it here.",
                    query_empty: query_empty && !has_torrents,
                });
            }
        }
    }

    if source.shows_local() {
        let local_visible = !local.is_empty();
        if local_visible || source == LibrarySource::Local {
            let subtitle = if local_visible {
                Some(if query_empty {
                    format!(
                        "{} local file{}",
                        local.len(),
                        if local.len() == 1 { "" } else { "s" }
                    )
                } else {
                    "Filtered by search".to_string()
                })
            } else {
                Some("0 local files".to_string())
            };
            rows.push(LibraryRow::Heading {
                id: "library.section.local",
                title: "Local files",
                subtitle,
            });
            if local_visible {
                push_group(&mut rows, LibraryCardKind::Local, local.len());
            } else {
                rows.push(LibraryRow::SectionEmpty {
                    id: "library.section.local.empty",
                    title: "No local files opened yet.",
                    body: "Open a local video from Home to build your library.",
                    query_empty: query_empty && !has_local,
                });
            }
        }
    }

    if rows.is_empty() {
        rows.push(LibraryRow::MediaEmpty { first_run: false });
    }
    rows
}
