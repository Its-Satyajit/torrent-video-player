use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{TorrentStatus, format_bytes};
use crate::library::models::LibraryEntry;
use crate::media::classify::VideoCategory;
use crate::media::model::{MediaItem, MediaLibraryView, SeriesGroup};
use crate::ui::components;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{button, icon, primary_button, progress_bar};
use gpui::{
    AnyElement, Context, FontWeight, ObjectFit, Window, div, img, prelude::*, px, rgb, rgba,
};
use gpui_icons::LucideIcon;

/// Which Library sections to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LibraryFilter {
    #[default]
    All,
    Movies,
    TvShows,
    Anime,
    Other,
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
    pub fn shows_torrents(self) -> bool {
        matches!(self, Self::All | Self::Torrents)
    }

    pub fn shows_local(self) -> bool {
        matches!(self, Self::All | Self::Local)
    }

    pub fn shows_media(self) -> bool {
        matches!(
            self,
            Self::All | Self::Movies | Self::TvShows | Self::Anime | Self::Other
        )
    }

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
            Self::Torrents | Self::Local => false,
        }
    }

    pub fn tabs() -> &'static [(Self, &'static str, &'static str)] {
        &[
            (Self::All, "library.filter.all", "All"),
            (Self::Movies, "library.filter.movies", "Movies"),
            (Self::TvShows, "library.filter.tvshows", "TV Shows"),
            (Self::Anime, "library.filter.anime", "Anime"),
            (Self::Other, "library.filter.other", "Other"),
            (Self::Torrents, "library.filter.torrents", "Torrents"),
            (Self::Local, "library.filter.local", "Local"),
        ]
    }
}

/// Filter and sort library entries. Filtering decides section visibility via
/// [`LibraryFilter`]; sorting orders entries within a section (recent first,
/// name A-Z, or largest first) with name as the deterministic tie-break.
pub fn filter_and_sort(
    mut entries: Vec<LibraryEntry>,
    filter: LibraryFilter,
    sort: LibrarySort,
) -> Vec<LibraryEntry> {
    entries.retain(|e| match filter {
        LibraryFilter::All
        | LibraryFilter::Movies
        | LibraryFilter::TvShows
        | LibraryFilter::Anime
        | LibraryFilter::Other => true,
        LibraryFilter::Torrents => !e.is_local,
        LibraryFilter::Local => e.is_local,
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
    if !filter.shows_media() {
        return MediaLibraryView::default();
    }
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
        let sort = self.library_sort;
        let view_mode = self.library_view;
        let query = self
            .library_search_input
            .read(cx)
            .text()
            .trim()
            .to_lowercase();

        let mut entries = filter_and_sort(self.coordinator.library_entries(), filter, sort);
        entries.retain(|entry| entry_matches(entry, &query));
        let mut local_entries = filter_and_sort(self.coordinator.local_entries(), filter, sort);
        local_entries.retain(|entry| entry_matches(entry, &query));
        let media_view = {
            let grouped = self.media_library_cached();
            filtered_media_view(&grouped, filter, &query)
        };

        let content_width = viewport_width.min(layout::MAX_CONTENT_WIDTH);
        let horizontal_padding = if compact { 32.0 } else { 72.0 };
        let available = (content_width - horizontal_padding).max(180.0);
        let grid_gap = 16.0;
        let grid_cols = layout::responsive_columns(viewport_width, 180.0, grid_gap, 8);
        let grid_cols = if filter.shows_torrents() || filter.shows_local() {
            grid_cols.max(1)
        } else {
            grid_cols
        };
        let card_width = ((available - grid_gap * (grid_cols.saturating_sub(1) as f32))
            / grid_cols as f32)
            .clamp(148.0, 230.0);
        let poster_height = (card_width * 1.36).clamp(200.0, 310.0);

        let header_action = div()
            .flex()
            .items_center()
            .gap_2()
            .when(!compact, |el| {
                el.child(div().w(px(250.0)).child(self.library_search_input.clone()))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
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
                    ),
            )
            .into_any_element();

        let mut content = div()
            .when(compact, |el| el.p_4().gap_5())
            .when(!compact, |el| el.px(px(36.0)).py(px(30.0)).gap(px(24.0)))
            .flex()
            .flex_col()
            .w_full()
            .flex_shrink_0()
            .child(components::page_header(
                "library.heading",
                "Your Library",
                "Your media collection, all in one place.",
                Some(header_action),
            ));

        if compact {
            content = content.child(div().w_full().child(self.library_search_input.clone()));
        }

        // Category tabs and sorting controls
        content = content.child(
            div()
                .flex()
                .when(compact, |el| el.flex_col().items_start().gap_3())
                .when(!compact, |el| el.items_center().justify_between())
                .gap_4()
                .w_full()
                .child(div().flex().flex_wrap().items_center().gap_3().children(
                    LibraryFilter::tabs().iter().map(|(option, id, label)| {
                        components::underline_tab(*id, *label, filter == *option, None).on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.library_filter = *option;
                                cx.notify();
                            }),
                        )
                    }),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child("Sort"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .p(px(2.0))
                                .rounded(px(theme::RADIUS_MD))
                                .bg(rgb(theme::SURFACE))
                                .border_1()
                                .border_color(rgba(theme::SUBTLE_BORDER))
                                .child(
                                    components::segmented_option(
                                        "library.sort.recent",
                                        "Recent",
                                        sort == LibrarySort::Recent,
                                    )
                                    .on_click(cx.listener(
                                        |view, _, _, cx| {
                                            view.library_sort = LibrarySort::Recent;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    components::segmented_option(
                                        "library.sort.name",
                                        "Name",
                                        sort == LibrarySort::Name,
                                    )
                                    .on_click(cx.listener(
                                        |view, _, _, cx| {
                                            view.library_sort = LibrarySort::Name;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    components::segmented_option(
                                        "library.sort.size",
                                        "Size",
                                        sort == LibrarySort::Size,
                                    )
                                    .on_click(cx.listener(
                                        |view, _, _, cx| {
                                            view.library_sort = LibrarySort::Size;
                                            cx.notify();
                                        },
                                    )),
                                ),
                        ),
                ),
        );

        if filter.shows_media() {
            content = content.child(self.render_media_library(
                &media_view,
                view_mode,
                card_width,
                poster_height,
                grid_cols,
                compact,
                &query,
                cx,
            ));
        }

        if filter.shows_torrents() {
            let cards: Vec<AnyElement> = entries
                .iter()
                .map(|entry| {
                    self.render_torrent_card(entry, view_mode, card_width, poster_height, cx)
                })
                .collect();
            content = content.child(self.render_entry_section(
                "library.section.torrents",
                "Torrent library",
                if query.is_empty() {
                    format!(
                        "{} torrent{}",
                        entries.len(),
                        if entries.len() == 1 { "" } else { "s" }
                    )
                } else {
                    "Filtered by search".to_string()
                },
                "No torrents in the library.",
                "Add a magnet link or .torrent from Home to see it here.",
                cards,
                view_mode,
                grid_cols,
                compact,
                &query,
            ));
        }

        if filter.shows_local() {
            let cards: Vec<AnyElement> = local_entries
                .iter()
                .map(|entry| {
                    self.render_local_card(entry, view_mode, card_width, poster_height, cx)
                })
                .collect();
            content = content.child(self.render_entry_section(
                "library.section.local",
                "Local files",
                if query.is_empty() {
                    format!(
                        "{} local file{}",
                        local_entries.len(),
                        if local_entries.len() == 1 { "" } else { "s" }
                    )
                } else {
                    "Filtered by search".to_string()
                },
                "No local files opened yet.",
                "Open a local video from Home to build your library.",
                cards,
                view_mode,
                grid_cols,
                compact,
                &query,
            ));
        }

        library_scroll(content)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_entry_section(
        &self,
        id: &'static str,
        title: &'static str,
        subtitle: String,
        empty_title: &'static str,
        empty_body: &'static str,
        cards: Vec<AnyElement>,
        view_mode: LibraryView,
        grid_cols: u16,
        compact: bool,
        query: &str,
    ) -> AnyElement {
        let heading = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT))
                    .child(title),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(subtitle),
            );
        let body = if cards.is_empty() {
            compact_empty_panel(
                if query.is_empty() {
                    empty_title
                } else {
                    "No matching items"
                },
                if query.is_empty() {
                    empty_body
                } else {
                    "Try a different search or clear the search field."
                },
            )
        } else if view_mode == LibraryView::List {
            div()
                .flex()
                .flex_col()
                .rounded(px(theme::RADIUS_LG))
                .bg(rgb(theme::SURFACE))
                .border_1()
                .border_color(rgba(theme::SUBTLE_BORDER))
                .overflow_hidden()
                .children(cards.into_iter().enumerate().map(|(index, card)| {
                    div()
                        .when(index > 0, |el| {
                            el.border_t_1().border_color(rgba(theme::SUBTLE_BORDER))
                        })
                        .child(card)
                }))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_4()
                .w_full()
                .children(cards)
                .into_any_element()
        };
        let _ = (grid_cols, compact);
        div()
            .id(id)
            .role(gpui::Role::Group)
            .aria_label(title)
            .accessibility_id(id)
            .debug_selector(move || id.to_string())
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .flex_shrink_0()
            .child(heading)
            .child(body)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_media_library(
        &self,
        view: &MediaLibraryView,
        view_mode: LibraryView,
        card_width: f32,
        poster_height: f32,
        grid_cols: u16,
        compact: bool,
        query: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let empty = view.movies.is_empty() && view.series.is_empty() && view.other.is_empty();
        if empty {
            let body = if query.is_empty() {
                let actions = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        primary_button("library.empty_add_video", "Add Video").on_click(
                            cx.listener(|view, _, window, cx| view.open_add_video(window, cx)),
                        ),
                    )
                    .child(
                        button("library.empty_discover", "Browse Discover").on_click(cx.listener(
                            |view, _, _, cx| {
                                view.coordinator
                                    .navigate(crate::core::state::Screen::Search);
                                cx.notify();
                            },
                        )),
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
                    .bg(rgb(theme::SURFACE))
                    .border_1()
                    .border_color(rgba(theme::SUBTLE_BORDER))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(44.0))
                            .rounded_full()
                            .bg(rgba(0x8B5CF626))
                            .child(
                                icon(LucideIcon::Library)
                                    .size(px(20.0))
                                    .text_color(rgb(theme::ACCENT_SOFT)),
                            ),
                    )
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT))
                            .child("No media in your library yet"),
                    )
                    .child(
                        div()
                            .max_w(px(460.0))
                            .text_center()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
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
            return div()
                .id("library.section.media")
                .role(gpui::Role::Group)
                .aria_label("Media library")
                .accessibility_id("library.section.media")
                .debug_selector(|| "library.section.media".to_string())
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
                            .text_color(rgb(theme::TEXT))
                            .child("Media"),
                    ),
                )
                .child(body)
                .into_any_element();
        }

        let mut section = div()
            .id("library.section.media")
            .role(gpui::Role::Group)
            .aria_label("Media library")
            .accessibility_id("library.section.media")
            .debug_selector(|| "library.section.media".to_string())
            .flex()
            .flex_col()
            .gap_5()
            .w_full()
            .flex_shrink_0();

        if !view.movies.is_empty() {
            let cards: Vec<AnyElement> = view
                .movies
                .iter()
                .map(|item| {
                    self.render_media_card(item, view_mode, card_width, poster_height, compact, cx)
                })
                .collect();
            section = section.child(self.render_media_group(
                "library.section.movies",
                "Movies",
                cards,
                view_mode,
                grid_cols,
            ));
        }
        if !view.series.is_empty() {
            let cards: Vec<AnyElement> = view
                .series
                .iter()
                .enumerate()
                .map(|(index, series)| {
                    self.render_series_card(
                        index,
                        series,
                        view_mode,
                        card_width,
                        poster_height,
                        compact,
                        cx,
                    )
                })
                .collect();
            section = section.child(self.render_media_group(
                "library.section.series",
                "TV Shows & Anime",
                cards,
                view_mode,
                grid_cols,
            ));
        }
        if !view.other.is_empty() {
            let cards: Vec<AnyElement> = view
                .other
                .iter()
                .map(|item| {
                    self.render_media_card(item, view_mode, card_width, poster_height, compact, cx)
                })
                .collect();
            section = section.child(self.render_media_group(
                "library.section.other",
                "Other videos",
                cards,
                view_mode,
                grid_cols,
            ));
        }
        section.into_any_element()
    }

    fn render_media_group(
        &self,
        id: &'static str,
        title: &'static str,
        cards: Vec<AnyElement>,
        view_mode: LibraryView,
        grid_cols: u16,
    ) -> AnyElement {
        let body = if view_mode == LibraryView::List {
            div()
                .flex()
                .flex_col()
                .rounded(px(theme::RADIUS_LG))
                .bg(rgb(theme::SURFACE))
                .border_1()
                .border_color(rgba(theme::SUBTLE_BORDER))
                .overflow_hidden()
                .children(cards.into_iter().enumerate().map(|(index, card)| {
                    div()
                        .when(index > 0, |el| {
                            el.border_t_1().border_color(rgba(theme::SUBTLE_BORDER))
                        })
                        .child(card)
                }))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap_4()
                .w_full()
                .children(cards)
                .into_any_element()
        };
        let _ = grid_cols;
        div()
            .id(id)
            .role(gpui::Role::Group)
            .aria_label(title)
            .accessibility_id(id)
            .debug_selector(move || id.to_string())
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .flex_shrink_0()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT))
                    .child(title),
            )
            .child(body)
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

    fn render_media_card(
        &self,
        item: &MediaItem,
        view_mode: LibraryView,
        card_width: f32,
        poster_height: f32,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let index = self.media_item_index(&item.id);
        let id_details = item.id.clone();
        let torrent_id = item.torrent_id.clone();
        let file_index = item.video.torrent_file_index;
        let playable = self.media_item_playable(item);
        let mut subtitle_parts: Vec<String> = vec![item.category.label().to_string()];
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
        let actions = div()
            .flex()
            .items_center()
            .gap_2()
            .when(playable, |el| {
                el.child(
                    primary_button(format!("library.item.{index}.play"), "Play").on_click(
                        cx.listener(move |view, _, _, cx| {
                            view.handle_command(
                                Command::PlayTorrent {
                                    torrent_id: torrent_id.clone(),
                                    file_index,
                                },
                                cx,
                            );
                        }),
                    ),
                )
            })
            .child(
                button(format!("library.item.{index}.details"), "Details").on_click(cx.listener(
                    move |view, _, _, cx| {
                        view.coordinator.state_mut().search.details_item = Some(id_details.clone());
                        cx.notify();
                    },
                )),
            )
            .into_any_element();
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
            );
        }
        components::media_poster_card(
            format!("library.item.{index}.card"),
            item.title.clone(),
            subtitle,
            item.category.label(),
            poster,
            card_width,
            poster_height,
            progress,
            actions,
        )
        .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_series_card(
        &self,
        index: usize,
        series: &SeriesGroup,
        view_mode: LibraryView,
        card_width: f32,
        poster_height: f32,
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
        let actions = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                button(format!("library.series.{index}.details"), "Episodes").on_click(
                    cx.listener(move |view, _, _, cx| {
                        view.coordinator.state_mut().search.details_series_key = Some(key.clone());
                        cx.notify();
                    }),
                ),
            )
            .into_any_element();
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
            );
        }
        components::media_poster_card(
            format!("library.series.{index}.card"),
            series.title.clone(),
            subtitle,
            series.category.label(),
            poster,
            card_width,
            poster_height,
            None,
            actions,
        )
        .into_any_element()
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
        let thumbnail = entry
            .file_index
            .and_then(|fi| self.coordinator.thumbnail_for_torrent(&entry.id, fi));
        let subtitle = if entry.selected_count > 1 {
            format!(
                "{} files selected · {}",
                entry.selected_count,
                format_bytes(entry.total_bytes)
            )
        } else {
            format!(
                "{} · {}",
                entry
                    .selected_filename
                    .clone()
                    .unwrap_or_else(|| "No file selected".to_string()),
                format_bytes(entry.total_bytes)
            )
        };
        let actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .when(playable, |el| {
                el.child(
                    primary_button(format!("library.torrent.{}.play", entry.id), "Play").on_click(
                        cx.listener(move |view, _, _, cx| {
                            if let Some(fi) = file_index {
                                view.handle_command(
                                    Command::PlayTorrent {
                                        torrent_id: id_play.clone(),
                                        file_index: fi,
                                    },
                                    cx,
                                );
                            }
                        }),
                    ),
                )
            })
            .when(can_pause, |el| {
                el.child(
                    button(format!("library.torrent.{}.pause", entry.id), "Pause").on_click(
                        cx.listener(move |view, _, _, cx| {
                            view.handle_command(
                                Command::PauseDownload {
                                    torrent_id: id_pause.clone(),
                                },
                                cx,
                            );
                        }),
                    ),
                )
            })
            .when(can_resume, |el| {
                el.child(
                    button(format!("library.torrent.{}.resume", entry.id), "Resume").on_click(
                        cx.listener(move |view, _, _, cx| {
                            view.handle_command(
                                Command::ResumeDownload {
                                    torrent_id: id_resume.clone(),
                                },
                                cx,
                            );
                        }),
                    ),
                )
            })
            .child(
                button(format!("library.torrent.{}.details", entry.id), "Details").on_click(
                    cx.listener(move |view, _, _, cx| {
                        view.coordinator.select_torrent(id_details.clone());
                        cx.notify();
                    }),
                ),
            )
            .child(
                button(format!("library.torrent.{}.remove", entry.id), "Remove").on_click(
                    cx.listener(move |view, _, _, cx| {
                        view.handle_command(
                            Command::RemoveTorrent {
                                torrent_id: id_remove.clone(),
                                delete_files: false,
                            },
                            cx,
                        );
                    }),
                ),
            )
            .into_any_element();
        if view_mode == LibraryView::List {
            return render_library_row(
                format!("library.torrent.{}.row", entry.id),
                entry.name.clone(),
                subtitle,
                entry.status.label(),
                thumbnail,
                Some(entry.progress_fraction),
                actions,
                false,
                "library.torrent",
            );
        }
        components::media_poster_card(
            format!("library.torrent.{}.card", entry.id),
            entry.name.clone(),
            subtitle,
            entry.status.label(),
            thumbnail,
            card_width,
            poster_height,
            Some(entry.progress_fraction),
            actions,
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
        let thumbnail = entry
            .local_path
            .as_ref()
            .and_then(|p| self.coordinator.thumbnail_for_local(p));
        let subtitle = entry
            .local_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| entry.name.clone());
        let actions = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                primary_button(format!("library.local.{}.play", entry.id), "Play").on_click(
                    cx.listener(move |view, _, _, cx| {
                        if let Some(path) = path.clone() {
                            view.handle_command(Command::OpenLocalFile { path }, cx);
                        }
                    }),
                ),
            )
            .into_any_element();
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
            );
        }
        components::media_poster_card(
            format!("library.local.{}.card", entry.id),
            entry.name.clone(),
            subtitle,
            "Local",
            thumbnail,
            card_width,
            poster_height,
            None,
            actions,
        )
        .into_any_element()
    }
}

fn library_scroll(content: impl IntoElement) -> AnyElement {
    div()
        .id("library.screen")
        .role(gpui::Role::Group)
        .aria_label("Library")
        .accessibility_id("library.screen")
        .debug_selector(|| "library.screen".to_string())
        .size_full()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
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
        .bg(rgb(theme::SURFACE))
        .border_1()
        .border_color(rgba(theme::SUBTLE_BORDER))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::TEXT))
                .child(title.to_string()),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_MUTED))
                .child(body.to_string()),
        )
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
) -> AnyElement {
    let id = id.into();
    let id_string = id.to_string();
    let debug_id = id_string.clone();
    let preview: AnyElement = match thumbnail {
        Some(path) => img(path)
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        None => components::poster_placeholder(&title, LucideIcon::Film, false),
    };
    div()
        .id(id)
        .role(gpui::Role::Group)
        .aria_label(title.clone())
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .when(compact, |el| el.flex_col().items_start().gap_3())
        .when(!compact, |el| el.items_center().gap_4())
        .w_full()
        .p_3()
        .hover(|style| style.bg(rgb(theme::SURFACE_ELEVATED)))
        .child(
            div()
                .relative()
                .flex_shrink_0()
                .w(px(if compact { 100.0 } else { 84.0 }))
                .h(px(if compact { 56.0 } else { 112.0 }))
                .rounded(px(theme::RADIUS_MD))
                .overflow_hidden()
                .bg(rgb(theme::ELEVATED))
                .child(preview),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::TEXT))
                                .truncate()
                                .child(title),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .px_2()
                                .py_0p5()
                                .rounded(px(theme::RADIUS_SM))
                                .bg(rgb(theme::ELEVATED))
                                .text_xs()
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(badge),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .truncate()
                        .child(subtitle),
                )
                .when_some(progress, |el, fraction| {
                    el.child(div().max_w(px(280.0)).child(progress_bar(fraction)))
                }),
        )
        .child(div().flex().flex_wrap().gap_2().child(actions))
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
                LibraryFilter::All,
                LibrarySort::Recent
            )),
            vec!["l1", "t1"]
        );
        assert_eq!(
            ids(&filter_and_sort(
                entries.clone(),
                LibraryFilter::Torrents,
                LibrarySort::Recent
            )),
            vec!["t1"]
        );
        assert_eq!(
            ids(&filter_and_sort(
                entries,
                LibraryFilter::Local,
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
                LibraryFilter::All,
                LibrarySort::Name
            )),
            vec!["a", "b", "c"]
        );
        assert_eq!(
            ids(&filter_and_sort(
                entries,
                LibraryFilter::All,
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
                LibraryFilter::All,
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
