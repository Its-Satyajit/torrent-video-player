/// One lazily rendered row of the library page.
#[derive(Clone)]
pub(crate) enum LibraryRow {
    /// A section or group heading ("Movies", "Torrent library", ...).
    Heading {
        id: &'static str,
        title: &'static str,
        subtitle: Option<String>,
    },
    /// Invisible landmark that keeps the media section id present while the
    /// cards themselves live in lazily rendered rows.
    Marker { id: &'static str, label: &'static str },
    /// A slice of cards from one of the library lists.
    Cards {
        kind: LibraryCardKind,
        start: usize,
        count: usize,
        first: bool,
        last: bool,
    },
    /// The "no media yet" panel with its add/browse actions.
    MediaEmpty { query_empty: bool },
    /// The short "nothing here" panel for an empty section.
    SectionEmpty {
        id: &'static str,
        title: &'static str,
        body: &'static str,
        query_empty: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LibraryCardKind {
    Movies,
    Series,
    Other,
    Torrents,
    Local,
}

/// The data every row renderer reads, held in shared handles so the lazy list
/// closure can build a row without borrowing the view.
pub(crate) struct LibraryRowData {
    movies: Rc<Vec<MediaItem>>,
    series: Rc<Vec<SeriesGroup>>,
    other: Rc<Vec<MediaItem>>,
    torrents: Rc<Vec<LibraryEntry>>,
    local: Rc<Vec<LibraryEntry>>,
    view_mode: LibraryView,
    card_width: f32,
    poster_height: f32,
    compact: bool,
    columns: usize,
}

impl LibraryRowData {
    fn len_of(&self, kind: LibraryCardKind) -> usize {
        match kind {
            LibraryCardKind::Movies => self.movies.len(),
            LibraryCardKind::Series => self.series.len(),
            LibraryCardKind::Other => self.other.len(),
            LibraryCardKind::Torrents => self.torrents.len(),
            LibraryCardKind::Local => self.local.len(),
        }
    }

    fn render_row(
        &self,
        view: &mut AppView,
        row: &LibraryRow,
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
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::TEXT))
                        .child(*title),
                );
                let heading = match subtitle {
                    Some(subtitle) => heading.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_MUTED))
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
            LibraryRow::MediaEmpty { query_empty } => view.render_media_empty_panel(*query_empty, cx),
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
                    if *query_empty { *title } else { "No matching items" },
                    if *query_empty {
                        *body
                    } else {
                        "Try a different search or clear the search field."
                    },
                ))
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
                    &self.movies[index],
                    self.view_mode,
                    self.card_width,
                    self.poster_height,
                    self.compact,
                    cx,
                ),
                LibraryCardKind::Series => view.render_series_card(
                    index,
                    &self.series[index],
                    self.view_mode,
                    self.card_width,
                    self.poster_height,
                    self.compact,
                    cx,
                ),
                LibraryCardKind::Other => view.render_media_card(
                    &self.other[index],
                    self.view_mode,
                    self.card_width,
                    self.poster_height,
                    self.compact,
                    cx,
                ),
                LibraryCardKind::Torrents => view.render_torrent_card(
                    &self.torrents[index],
                    self.view_mode,
                    self.card_width,
                    self.poster_height,
                    cx,
                ),
                LibraryCardKind::Local => view.render_local_card(
                    &self.local[index],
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
                .bg(rgb(theme::SURFACE))
                .border_l_1()
                .border_r_1()
                .border_color(rgba(theme::SUBTLE_BORDER))
                .when(!first, |el| {
                    el.border_t_1().border_color(rgba(theme::SUBTLE_BORDER))
                })
                .when(first, |el| el.rounded_t(px(theme::RADIUS_LG)))
                .when(last, |el| el.rounded_b(px(theme::RADIUS_LG)))
                .overflow_hidden()
                .children(cells);
            if last {
                cell = cell.border_b_1().border_color(rgba(theme::SUBTLE_BORDER));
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

/// Builds the visible row model for the current filter, sort and search.
pub(crate) fn library_rows(
    media: &MediaLibraryView,
    torrents: &[LibraryEntry],
    local: &[LibraryEntry],
    filter: LibraryFilter,
    view_mode: LibraryView,
    columns: usize,
    query_empty: bool,
) -> Vec<LibraryRow> {
    let columns = columns.max(1);
    let mut rows: Vec<LibraryRow> = Vec::new();
    let mut push_group = |rows: &mut Vec<LibraryRow>, kind: LibraryCardKind, total: usize| {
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

    if filter.shows_media() {
        if media.movies.is_empty() && media.series.is_empty() && media.other.is_empty() {
            rows.push(LibraryRow::Heading {
                id: "library.section.media",
                title: "Media",
                subtitle: None,
            });
            rows.push(LibraryRow::MediaEmpty { query_empty });
        } else {
            rows.push(LibraryRow::Marker {
                id: "library.section.media",
                label: "Media library",
            });
            if !media.movies.is_empty() {
                rows.push(LibraryRow::Heading {
                    id: "library.section.movies",
                    title: "Movies",
                    subtitle: None,
                });
                push_group(&mut rows, LibraryCardKind::Movies, media.movies.len());
            }
            if !media.series.is_empty() {
                rows.push(LibraryRow::Heading {
                    id: "library.section.series",
                    title: "TV Shows & Anime",
                    subtitle: None,
                });
                push_group(&mut rows, LibraryCardKind::Series, media.series.len());
            }
            if !media.other.is_empty() {
                rows.push(LibraryRow::Heading {
                    id: "library.section.other",
                    title: "Other videos",
                    subtitle: None,
                });
                push_group(&mut rows, LibraryCardKind::Other, media.other.len());
            }
        }
    }

    if filter.shows_torrents() {
        rows.push(LibraryRow::Heading {
            id: "library.section.torrents",
            title: "Torrent library",
            subtitle: Some(if query_empty {
                format!(
                    "{} torrent{}",
                    torrents.len(),
                    if torrents.len() == 1 { "" } else { "s" }
                )
            } else {
                "Filtered by search".to_string()
            }),
        });
        if torrents.is_empty() {
            rows.push(LibraryRow::SectionEmpty {
                id: "library.section.torrents.empty",
                title: "No torrents in the library.",
                body: "Add a magnet link or .torrent from Home to see it here.",
                query_empty,
            });
        } else {
            push_group(&mut rows, LibraryCardKind::Torrents, torrents.len());
        }
    }

    if filter.shows_local() {
        rows.push(LibraryRow::Heading {
            id: "library.section.local",
            title: "Local files",
            subtitle: Some(if query_empty {
                format!(
                    "{} local file{}",
                    local.len(),
                    if local.len() == 1 { "" } else { "s" }
                )
            } else {
                "Filtered by search".to_string()
            }),
        });
        if local.is_empty() {
            rows.push(LibraryRow::SectionEmpty {
                id: "library.section.local.empty",
                title: "No local files opened yet.",
                body: "Open a local video from Home to build your library.",
                query_empty,
            });
        } else {
            push_group(&mut rows, LibraryCardKind::Local, local.len());
        }
    }

    rows
}
