use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{TorrentStatus, format_bytes};
use crate::library::models::LibraryEntry;
use crate::media::model::{MediaItem, MediaLibraryView, SeriesGroup};
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{button, card, media_card, poster_card, primary_button};
use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, rgb};

/// Which Library sections to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryFilter {
    All,
    Torrents,
    Local,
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
        LibraryFilter::All => true,
        LibraryFilter::Torrents => !e.is_local,
        LibraryFilter::Local => e.is_local,
    });
    entries.sort_by(|a, b| match sort {
        LibrarySort::Recent => b
            .added_at
            .cmp(&a.added_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id)),
        LibrarySort::Name => a
            .name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id)),
        LibrarySort::Size => b
            .total_bytes
            .cmp(&a.total_bytes)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id)),
    });
    entries
}

impl AppView {
    pub(crate) fn render_library(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let viewport_width = window.viewport_size().width.as_f32();
        let compact = viewport_width < 720.0;
        let poster_cols = layout::responsive_columns(viewport_width, 176.0, 16.0, 8);
        let wide_cols = layout::responsive_columns(viewport_width, 236.0, 16.0, 6);
        let filter = self.library_filter;
        let sort = self.library_sort;
        let entries = filter_and_sort(self.coordinator.library_entries(), filter, sort);
        let local_entries = filter_and_sort(self.coordinator.local_entries(), filter, sort);

        let mut root = div()
            .id("library.screen")
            .role(gpui::Role::Group)
            .aria_label("Library")
            .accessibility_id("library.screen")
            .debug_selector(|| "library.screen".to_string())
            .size_full()
            .overflow_y_scroll()
            .when(compact, |el| el.p_4().gap_3())
            .when(!compact, |el| el.px_8().py_8().gap_6())
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_3xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::TEXT))
                            .child("Library"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(format!(
                                "{} torrents  •  {} local files",
                                entries.len(),
                                local_entries.len()
                            )),
                    ),
            );

        // --- Media library (movies, series grouped by season) -----------------
        let media_view = self.coordinator.media_library_view();
        root = root.child(self.render_media_library(&media_view, poster_cols, cx));

        // Filter and sort controls
        let mut controls = div()
            .flex()
            .items_center()
            .when(compact, |el| el.flex_wrap().gap_2())
            .when(!compact, |el| el.gap_4())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Show"),
                    )
                    .children(
                        [
                            (LibraryFilter::All, "library.filter.all", "All"),
                            (
                                LibraryFilter::Torrents,
                                "library.filter.torrents",
                                "Torrents",
                            ),
                            (LibraryFilter::Local, "library.filter.local", "Local"),
                        ]
                        .into_iter()
                        .map(|(option, id, label)| {
                            crate::ui::widgets::chip(id, label, filter == option).on_click(
                                cx.listener(move |view, _, _, cx| {
                                    view.library_filter = option;
                                    cx.notify();
                                }),
                            )
                        }),
                    ),
            );
        controls = controls.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child("Sort"),
                )
                .children(
                    [
                        (LibrarySort::Recent, "library.sort.recent", "Recent"),
                        (LibrarySort::Name, "library.sort.name", "Name"),
                        (LibrarySort::Size, "library.sort.size", "Size"),
                    ]
                    .into_iter()
                    .map(|(option, id, label)| {
                        crate::ui::widgets::chip(id, label, sort == option).on_click(cx.listener(
                            move |view, _, _, cx| {
                                view.library_sort = option;
                                cx.notify();
                            },
                        ))
                    }),
                ),
        );
        root = root.child(controls);

        // Torrent library
        if filter.shows_torrents() {
            let torrent_cards: Vec<AnyElement> = entries
                .iter()
                .map(|entry| self.render_torrent_card(entry, cx))
                .collect();
            let mut torrent_section = div()
                .id("library.section.torrents")
                .role(gpui::Role::Group)
                .aria_label("Torrent library")
                .accessibility_id("library.section.torrents")
                .debug_selector(|| "library.section.torrents".to_string())
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::TEXT))
                        .child("Torrent library"),
                );
            if torrent_cards.is_empty() {
                torrent_section = torrent_section.child(
                    card()
                        .child(
                            div()
                                .text_color(rgb(theme::TEXT))
                                .child("No torrents in the library."),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child("Add a magnet link or .torrent from Home to see it here."),
                        ),
                );
            } else {
                torrent_section = torrent_section.child(
                    div()
                        .grid()
                        .grid_cols(wide_cols)
                        .gap_4()
                        .children(torrent_cards),
                );
            }
            root = root.child(torrent_section);
        }

        // Local files
        if filter.shows_local() {
            let local_cards: Vec<AnyElement> = local_entries
                .iter()
                .map(|entry| self.render_local_card(entry, cx))
                .collect();
            let mut local_section = div()
                .id("library.section.local")
                .role(gpui::Role::Group)
                .aria_label("Local files")
                .accessibility_id("library.section.local")
                .debug_selector(|| "library.section.local".to_string())
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::TEXT))
                        .child("Local files"),
                );
            if local_cards.is_empty() {
                local_section = local_section.child(
                    card()
                        .child(
                            div()
                                .text_color(rgb(theme::TEXT))
                                .child("No local files opened yet."),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child("Open a local video from Home to build your library."),
                        ),
                );
            } else {
                local_section = local_section.child(
                    div()
                        .grid()
                        .grid_cols(wide_cols)
                        .gap_4()
                        .children(local_cards),
                );
            }
            root = root.child(local_section);
        }

        root.into_any_element()
    }

    fn media_item_index(&self, item_id: &str) -> usize {
        self.coordinator
            .media_items()
            .iter()
            .position(|item| item.id == item_id)
            .unwrap_or(0)
    }

    fn media_item_playable(&self, item: &MediaItem) -> bool {
        self.coordinator
            .state()
            .torrents
            .iter()
            .any(|torrent| torrent.info_hash == item.info_hash && !torrent.files.is_empty())
    }

    fn render_media_library(
        &self,
        view: &MediaLibraryView,
        poster_cols: u16,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut section = div()
            .id("library.section.media")
            .role(gpui::Role::Group)
            .aria_label("Media library")
            .accessibility_id("library.section.media")
            .debug_selector(|| "library.section.media".to_string())
            .flex()
            .flex_col()
            .gap_4();

        let empty = view.movies.is_empty() && view.series.is_empty() && view.other.is_empty();
        if empty {
            section = section.child(
                card()
                    .child(
                        div()
                            .text_color(rgb(theme::TEXT))
                            .child("No media in your library yet"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Play or add a video torrent from Discover and it is organized here as a movie or TV series, with its poster and subtitles."),
                    ),
            );
            return section.into_any_element();
        }

        // Movies
        if !view.movies.is_empty() {
            let movies = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::TEXT))
                        .child("Movies & Videos"),
                )
                .child(
                    div().grid().grid_cols(poster_cols).gap_4().children(
                        view.movies
                            .iter()
                            .map(|item| self.render_media_card(item, cx)),
                    ),
                );
            section = section.child(movies);
        }

        // TV shows & anime grouped by season
        if !view.series.is_empty() {
            section = section.child(
                div()
                    .id("library.section.series")
                    .role(gpui::Role::Group)
                    .aria_label("TV shows and anime")
                    .accessibility_id("library.section.series")
                    .debug_selector(|| "library.section.series".to_string())
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::TEXT))
                            .child("TV Shows & Anime"),
                    )
                    .child(
                        div().grid().grid_cols(poster_cols).gap_4().children(
                            view.series
                                .iter()
                                .enumerate()
                                .map(|(index, series)| self.render_series_card(index, series, cx)),
                        ),
                    ),
            );
        }

        // Other videos
        if !view.other.is_empty() {
            section = section.child(
                div()
                    .id("library.section.other")
                    .role(gpui::Role::Group)
                    .aria_label("Other videos")
                    .accessibility_id("library.section.other")
                    .debug_selector(|| "library.section.other".to_string())
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::TEXT))
                            .child("Other videos"),
                    )
                    .child(
                        div().grid().grid_cols(poster_cols).gap_4().children(
                            view.other
                                .iter()
                                .map(|item| self.render_media_card(item, cx)),
                        ),
                    ),
            );
        }
        section.into_any_element()
    }

    fn render_media_card(&self, item: &MediaItem, cx: &mut Context<Self>) -> AnyElement {
        let index = self.media_item_index(&item.id);
        let id_details = item.id.clone();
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
        let languages = item.subtitle_languages();
        let extra = if item.subtitles.is_empty() {
            None
        } else {
            let names: Vec<String> = languages
                .iter()
                .map(|code| {
                    crate::media::subtitles::language_name(code)
                        .unwrap_or(code.as_str())
                        .to_string()
                })
                .collect();
            Some(if names.is_empty() {
                format!("{} subtitle file(s)", item.subtitles.len())
            } else {
                format!("Subtitles: {}", names.join(", "))
            })
        };
        let progress = self
            .coordinator
            .library()
            .history_for(&item.torrent_id, item.video.torrent_file_index)
            .filter(|history| history.duration > 0.0)
            .map(|history| (history.position / history.duration).clamp(0.0, 1.0) as f32);
        let torrent_id = item.torrent_id.clone();
        let file_index = item.video.torrent_file_index;
        let actions = div()
            .flex()
            .flex_wrap()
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
        poster_card(
            format!("library.item.{index}.card"),
            item.title.clone(),
            subtitle,
            extra,
            item.category.label(),
            poster,
            progress,
            actions,
        )
        .into_any_element()
    }

    fn render_series_card(
        &self,
        index: usize,
        series: &SeriesGroup,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = series.key.clone();
        let season_count = series.seasons.len();
        let subtitle = format!(
            "{} season(s) · {} episode(s)",
            season_count, series.episode_count
        );
        let actions = div().flex().flex_wrap().gap_2().child(
            button(format!("library.series.{index}.details"), "Episodes").on_click(cx.listener(
                move |view, _, _, cx| {
                    view.coordinator.state_mut().search.details_series_key = Some(key.clone());
                    cx.notify();
                },
            )),
        );
        poster_card(
            format!("library.series.{index}.card"),
            series.title.clone(),
            subtitle,
            series.overview.clone(),
            series.category.label(),
            series.poster_path.clone().map(std::path::PathBuf::from),
            None,
            actions.into_any_element(),
        )
        .into_any_element()
    }

    fn render_torrent_card(&self, entry: &LibraryEntry, cx: &mut Context<Self>) -> AnyElement {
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

        let actions = div()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(
                button(format!("library.torrent.{}.details", entry.id), "Details").on_click(
                    cx.listener(move |view, _, _, cx| {
                        view.coordinator.select_torrent(id_details.clone());
                        cx.notify();
                    }),
                ),
            )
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

        media_card(
            format!("library.torrent.{}.card", entry.id),
            entry.name.clone(),
            if entry.selected_count > 1 {
                format!(
                    "{} files selected  •  {}",
                    entry.selected_count,
                    format_bytes(entry.total_bytes)
                )
            } else {
                format!(
                    "{}  •  {}",
                    entry
                        .selected_filename
                        .clone()
                        .unwrap_or_else(|| "No file selected".to_string()),
                    format_bytes(entry.total_bytes)
                )
            },
            entry.status.label(),
            thumbnail,
            Some(entry.progress_fraction),
            actions,
        )
        .into_any_element()
    }

    fn render_local_card(&self, entry: &LibraryEntry, cx: &mut Context<Self>) -> AnyElement {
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

        media_card(
            format!("library.local.{}.card", entry.id),
            entry.name.clone(),
            subtitle,
            "Local",
            thumbnail,
            None,
            actions,
        )
        .into_any_element()
    }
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
            entry("t1", "Torrent B", 10, 100, false),
            entry("l1", "local z", 20, 50, true),
            entry("t2", "Torrent a", 30, 500, false),
        ];
        assert_eq!(
            ids(&filter_and_sort(
                entries.clone(),
                LibraryFilter::All,
                LibrarySort::Recent
            )),
            vec!["t2", "l1", "t1"]
        );
        assert_eq!(
            ids(&filter_and_sort(
                entries.clone(),
                LibraryFilter::Torrents,
                LibrarySort::Recent
            )),
            vec!["t2", "t1"]
        );
        assert_eq!(
            ids(&filter_and_sort(
                entries.clone(),
                LibraryFilter::Local,
                LibrarySort::Recent
            )),
            vec!["l1"]
        );
        assert!(!LibraryFilter::Torrents.shows_local());
        assert!(LibraryFilter::All.shows_torrents());
        assert!(LibraryFilter::All.shows_local());
    }

    #[test]
    fn sorts_by_name_and_size_with_name_tiebreak() {
        let entries = vec![
            entry("t1", "beta", 10, 100, false),
            entry("t2", "Alpha", 5, 300, false),
            entry("t3", "alpha", 5, 300, false),
        ];
        assert_eq!(
            ids(&filter_and_sort(
                entries.clone(),
                LibraryFilter::All,
                LibrarySort::Name
            )),
            vec!["t2", "t3", "t1"]
        );
        assert_eq!(
            ids(&filter_and_sort(
                entries,
                LibraryFilter::All,
                LibrarySort::Size
            )),
            vec!["t2", "t3", "t1"]
        );
    }

    #[test]
    fn recent_sort_breaks_ties_by_name() {
        let entries = vec![
            entry("a", "Same time b", 7, 0, false),
            entry("b", "Same time a", 7, 0, false),
            entry("c", "newer", 9, 0, false),
        ];
        assert_eq!(
            ids(&filter_and_sort(
                entries,
                LibraryFilter::All,
                LibrarySort::Recent
            )),
            vec!["c", "b", "a"]
        );
    }
}
