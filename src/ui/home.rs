use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{
    HistoryEntry, Screen, TorrentStatus, TorrentView, format_bytes, format_human_date, format_time,
};
use crate::ui::components;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{
    button_with_icon, empty_state, ghost_button_with_icon, primary_button_with_icon,
    source_unavailable_label, tooltip_text,
};
use gpui::{
    AnyElement, Context, FontWeight, ObjectFit, Window, div, img, prelude::*, px, relative, rgb,
    rgba,
};
use gpui_icons::LucideIcon;

impl AppView {
    pub(crate) fn render_home(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let compact = window.viewport_size().width.as_f32() < 720.0;
        let media_view = self.media_library_cached();
        let state = self.coordinator.state();
        let history = state.history.clone();
        let active: Vec<TorrentView> = state
            .torrents
            .iter()
            .filter(|t| t.status != TorrentStatus::Completed)
            .cloned()
            .collect();
        let completed: Vec<TorrentView> = state
            .torrents
            .iter()
            .filter(|t| t.status == TorrentStatus::Completed)
            .cloned()
            .collect();
        let local_entries = self.coordinator.local_entries();
        let has_content = !history.is_empty()
            || !state.torrents.is_empty()
            || !local_entries.is_empty()
            || !media_view.movies.is_empty()
            || !media_view.series.is_empty()
            || !media_view.other.is_empty();

        let mut header = div()
            .flex()
            .items_start()
            .justify_between()
            .gap_4()
            .w_full()
            .flex_shrink_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .min_w_0()
                    .child(
                        div()
                            .id("home.heading")
                            .role(gpui::Role::Heading)
                            .aria_label("Home")
                            .accessibility_id("home.heading")
                            .debug_selector(|| "home.heading".to_string())
                            .text_size(px(theme::TYPE_PAGE_TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .child("Home"),
                    )
                    .child(
                        div()
                            .id("home.subtitle")
                            .role(gpui::Role::Group)
                            .aria_label("Home introduction")
                            .accessibility_id("home.subtitle")
                            .debug_selector(|| "home.subtitle".to_string())
                            .text_sm()
                            .text_color(rgb(theme::text_muted()))
                            .child(if has_content {
                                "Pick up where you left off, or find something new to watch."
                            } else {
                                "Your media, ready when you are."
                            }),
                    ),
            );
        if has_content {
            header = header.child(
                div().flex().justify_end().flex_shrink_0().child(
                    button_with_icon(
                        "home.open_video_file",
                        "Open local video...",
                        LucideIcon::FolderOpen,
                    )
                    .on_click(cx.listener(|view, _, _, cx| view.prompt_open_file(cx))),
                ),
            );
        }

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
            .child(header);

        if !has_content {
            let actions = div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_center()
                .gap_2()
                .child(
                    primary_button_with_icon("home.add_video", "Add Video", LucideIcon::Plus)
                        .on_click(
                            cx.listener(|view, _, window, cx| view.open_add_video(window, cx)),
                        ),
                )
                .child(
                    button_with_icon(
                        "home.empty_open_video",
                        "Open local video...",
                        LucideIcon::FolderOpen,
                    )
                    .on_click(cx.listener(|view, _, _, cx| view.prompt_open_file(cx))),
                )
                .child(
                    button_with_icon(
                        "home.empty_open_torrent",
                        "Open .torrent file...",
                        LucideIcon::Magnet,
                    )
                    .on_click(cx.listener(|view, _, _, cx| view.prompt_open_torrent_file(cx))),
                )
                .into_any_element();
            return home_scroll(content.child(empty_state(
                "home.empty",
                "Start watching",
                "Open a local video from your computer, or add a torrent with a magnet link or .torrent file. Torrents stream while they download, so playback can begin in seconds. You can also drag and drop a file anywhere on the window.",
                Some(actions),
            )));
        }

        // --- Continue watching hero + compact Active downloads rail ----------
        // Two columns at desktop widths: the hero takes the open column and the
        // download rail keeps a fixed 344 px measure beside it. Narrower windows
        // stack the same two regions instead of squeezing both.
        let viewport_width = window.viewport_size().width.as_f32();
        let two_columns = !compact && viewport_width >= 1240.0;
        // Give the Active downloads rail a little more width in wide/fullscreen
        // windows; the hero column shrinks to fit beside it.
        let downloads_column_width = if viewport_width >= 1600.0 {
            420.0
        } else {
            380.0
        };
        let mut hero_block: Option<AnyElement> = None;
        if let Some(entry) = history.first().cloned() {
            hero_block = Some(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .w_full()
                    .min_w_0()
                    // The block fills its stretched column so the hero card can
                    // grow to the Active downloads rail height.
                    .when(two_columns, |el| el.h_full())
                    .child(components::section_heading(
                        "home.section.continue",
                        "Continue watching",
                        None,
                        Some(
                            ghost_button_with_icon(
                                "home.history_see_all",
                                "View history",
                                LucideIcon::RotateCcwClock,
                            )
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.navigate(Screen::History, cx);
                            }))
                            .into_any_element(),
                        ),
                    ))
                    .child(self.render_continue_hero(&entry, compact, two_columns, cx))
                    .into_any_element(),
            );
        } else if let Some((title, meta, poster, action)) = self.featured_library_hero(cx) {
            hero_block =
                Some(self.render_featured_hero(title, meta, poster, action, compact, two_columns));
        }

        let downloads_block: Option<AnyElement> = if active.is_empty() {
            None
        } else {
            let shown = active.len().min(4);
            let rows: Vec<AnyElement> = active
                .iter()
                .take(shown)
                .map(|t| self.render_home_download_row(t, cx))
                .collect();
            let more = active.len().saturating_sub(shown);
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .w_full()
                    .flex_shrink_0()
                    // In the two-column layout the rail stretches to the hero's
                    // height, so both columns end on the same line.
                    .when(two_columns, |el| el.h_full())
                    .child(components::section_heading(
                        "home.section.downloading",
                        "Active downloads",
                        None,
                        Some(
                            ghost_button_with_icon(
                                "home.go_downloads",
                                "Open Downloads",
                                LucideIcon::Download,
                            )
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.navigate(Screen::Downloads, cx);
                            }))
                            .into_any_element(),
                        ),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .when(two_columns, |el| el.flex_1())
                            .rounded(px(theme::RADIUS_LG))
                            .overflow_hidden()
                            .bg(rgb(theme::surface()))
                            .border_1()
                            .border_color(rgba(theme::subtle_border()))
                            .children(rows.into_iter().enumerate().map(|(i, row)| {
                                div()
                                    .when(i > 0, |el| {
                                        el.border_t_1().border_color(rgba(theme::subtle_border()))
                                    })
                                    .child(row)
                            }))
                            .when(more > 0, |el| {
                                el.child(
                                    div()
                                        .px(px(16.0))
                                        .py(px(10.0))
                                        .border_t_1()
                                        .border_color(rgba(theme::subtle_border()))
                                        .text_xs()
                                        .text_color(rgb(theme::text_muted()))
                                        .child(format!(
                                            "+{more} more active transfer{}",
                                            if more == 1 { "" } else { "s" }
                                        )),
                                )
                            }),
                    )
                    .into_any_element(),
            )
        };

        match (hero_block, downloads_block) {
            (Some(hero), Some(downloads)) if two_columns => {
                content = content.child(
                    div()
                        .flex()
                        .flex_row()
                        // stretch: the hero card matches the Active downloads
                        // rail height, so both columns end on one line.
                        .items_stretch()
                        .gap(px(theme::SPACE_6))
                        .w_full()
                        .flex_shrink_0()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .child(hero),
                        )
                        .child(
                            div()
                                .w(px(downloads_column_width))
                                .flex_shrink_0()
                                .child(downloads),
                        ),
                );
            }
            (hero, downloads) => {
                if let Some(hero) = hero {
                    content = content.child(hero);
                }
                if let Some(downloads) = downloads {
                    content = content.child(downloads);
                }
            }
        }

        // --- Recently watched shelf (remaining history) --------------------------
        if history.len() > 1 {
            let cards: Vec<AnyElement> = history
                .iter()
                .skip(1)
                .take(12)
                .map(|entry| self.render_history_card(entry, cx))
                .collect();
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .w_full()
                    .flex_shrink_0()
                    .child(components::section_heading(
                        "home.section.recent",
                        "Recently watched",
                        Some("Jump back into something you were watching."),
                        None,
                    ))
                    .child(horizontal_shelf("home.shelf.recent", cards)),
            );
        }

        // --- Library shelves -----------------------------------------------------

        // --- Recently added library ---------------------------------------------
        let mut library_cards: Vec<AnyElement> = Vec::new();
        let mut card_index = 0usize;
        for item in media_view
            .movies
            .iter()
            .chain(media_view.other.iter())
            .take(12)
        {
            library_cards.push(self.render_home_media_card(item, card_index, compact, cx));
            card_index += 1;
        }
        for series in media_view.series.iter().take(6) {
            library_cards.push(self.render_home_series_card(series, card_index, compact, cx));
            card_index += 1;
        }
        if library_cards.len() < 12 {
            let represented: Vec<&str> = media_view
                .movies
                .iter()
                .chain(media_view.other.iter())
                .map(|item| item.torrent_id.as_str())
                .chain(media_view.series.iter().flat_map(|series| {
                    series
                        .seasons
                        .iter()
                        .flat_map(|season| season.episodes.iter())
                        .map(|episode| episode.torrent_id.as_str())
                }))
                .collect();
            for t in completed
                .iter()
                .filter(|t| !represented.contains(&t.id.as_str()))
                .take(12 - library_cards.len())
            {
                library_cards.push(self.render_home_completed_card(t, compact, cx));
            }
        }
        if library_cards.len() < 12 {
            for entry in local_entries.iter().take(12 - library_cards.len()) {
                library_cards.push(self.render_home_local_card(entry, compact, cx));
            }
        }
        if !library_cards.is_empty() {
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(components::section_heading(
                        "home.section.library",
                        "In your library",
                        Some("Movies, shows and files from your library."),
                        Some(
                            ghost_button_with_icon(
                                "home.go_library",
                                "Open Library",
                                LucideIcon::Library,
                            )
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.navigate(Screen::Library, cx);
                            }))
                            .into_any_element(),
                        ),
                    ))
                    .child(horizontal_shelf("home.shelf.library", library_cards)),
            );
        }

        home_scroll(content)
    }

    /// Continue Watching hero: artwork on top, title and resume action in a
    /// solid footer band below it. The band replaces the full-card gradient
    /// scrim so the title keeps its contrast over any artwork in both themes.
    fn render_continue_hero(
        &self,
        entry: &HistoryEntry,
        compact: bool,
        fill: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fraction = if entry.duration > 0.0 {
            (entry.position / entry.duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        // Cache-only lookup: prefer the last played video frame, then fall
        // back to a cached poster or thumbnail.
        let artwork_state = if let Some(frame) = self.coordinator.last_frame_for_history(
            entry.torrent_id.as_deref(),
            entry.file_index,
            entry
                .source_path
                .as_deref()
                .or(entry.fallback_path.as_deref()),
        ) {
            crate::core::state::ArtworkState::Ready(frame)
        } else {
            self.history_artwork_state(entry)
        };
        let thumbnail = match &artwork_state {
            crate::core::state::ArtworkState::Ready(path) => Some(path.clone()),
            _ => None,
        };
        let hero_pending = matches!(artwork_state, crate::core::state::ArtworkState::Pending);
        let (hero_title, hero_file, hero_meta) = self.hero_title_meta(entry);
        let entry_click = entry.clone();
        let backdrop: AnyElement = match thumbnail {
            Some(path) => div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom_0()
                .overflow_hidden()
                .child(
                    img(path)
                        .size_full()
                        .rounded(px(theme::RADIUS_XL))
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                )
                .into_any_element(),
            None if hero_pending => components::artwork_skeleton(320.0, 220.0, theme::RADIUS_LG),
            None => components::hero_backdrop(&hero_title, LucideIcon::Film),
        };
        let badge = div()
            .id("home.hero.badge")
            .role(gpui::Role::Label)
            .aria_label("CONTINUE WATCHING")
            .accessibility_id("home.hero.badge")
            .debug_selector(|| "home.hero.badge".to_string())
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(theme::RADIUS_SM))
            .bg(rgba(theme::media_scrim(0xD9)))
            .text_size(px(theme::TYPE_CAPTION))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::MEDIA_TEXT))
            .child("CONTINUE WATCHING");

        let played = format!(
            "{} / {}  ·  Last played {}",
            format_time(entry.position),
            format_time(entry.duration),
            format_human_date(entry.last_played_at)
        );
        let played_aria = played.clone();

        div()
            .id("home.continue_hero")
            .role(gpui::Role::Group)
            .aria_label("Continue watching")
            .accessibility_id("home.continue_hero")
            .debug_selector(|| "home.continue_hero".to_string())
            .relative()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .when(fill, |el| el.flex_1().min_h(px(330.0)))
            .when(!fill, |el| el.h(px(if compact { 300.0 } else { 330.0 })))
            .rounded(px(theme::RADIUS_XL))
            .overflow_hidden()
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .bg(rgb(theme::surface()))
            .child(
                // Artwork: the dominant region of the card.
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .bg(rgb(theme::elevated()))
                    .child(backdrop)
                    .child(
                        div()
                            .absolute()
                            .top(px(16.0))
                            .left(px(16.0))
                            .flex()
                            .child(badge),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(4.0))
                            .bg(rgba(theme::media_scrim(0xA6)))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(fraction))
                                    .bg(rgb(theme::MEDIA_ACCENT)),
                            ),
                    ),
            )
            .child(
                // Solid footer band: title, metadata and the resume action.
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(theme::SPACE_4))
                    .w_full()
                    .flex_shrink_0()
                    .px(px(if compact { 16.0 } else { 20.0 }))
                    .py(px(16.0))
                    .bg(rgb(theme::surface()))
                    .border_t_1()
                    .border_color(rgba(theme::subtle_border()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .id("home.hero.title")
                                    .role(gpui::Role::Heading)
                                    .aria_label(hero_title.clone())
                                    .accessibility_id("home.hero.title")
                                    .debug_selector(|| "home.hero.title".to_string())
                                    .text_size(px(if compact {
                                        theme::TYPE_SECTION_TITLE
                                    } else {
                                        24.0
                                    }))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .truncate()
                                    .child(hero_title),
                            )
                            .when_some(hero_file, |el, file| {
                                let aria = file.clone();
                                el.child(
                                    div()
                                        .id("home.hero.file")
                                        .role(gpui::Role::Label)
                                        .aria_label(aria)
                                        .accessibility_id("home.hero.file")
                                        .debug_selector(|| "home.hero.file".to_string())
                                        .text_size(px(theme::TYPE_LABEL))
                                        .font_family(theme::FONT_MONO)
                                        .text_color(rgb(theme::text_muted()))
                                        .truncate()
                                        .child(file),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(theme::SPACE_2))
                                    .min_w_0()
                                    .when_some(hero_meta, |el, meta| {
                                        el.child(
                                            div()
                                                .text_size(px(theme::TYPE_LABEL))
                                                .text_color(rgb(theme::text_muted()))
                                                .truncate()
                                                .child(meta),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id("home.hero.last_played")
                                            .role(gpui::Role::Label)
                                            .aria_label(played_aria)
                                            .accessibility_id("home.hero.last_played")
                                            .debug_selector(|| "home.hero.last_played".to_string())
                                            .text_size(px(theme::TYPE_LABEL))
                                            .font_family(theme::FONT_MONO)
                                            .font_features(theme::tabular_numbers())
                                            .text_color(rgb(theme::text_muted()))
                                            .truncate()
                                            .child(played),
                                    ),
                            ),
                    )
                    .child(
                        div().flex_shrink_0().child(
                            primary_button_with_icon(
                                "home.hero.resume",
                                "Resume",
                                LucideIcon::Play,
                            )
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.coordinator.continue_history(&entry_click);
                                    cx.notify();
                                },
                            )),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn featured_library_hero(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<(String, String, Option<std::path::PathBuf>, AnyElement)> {
        let view = self.media_library_cached();
        if let Some(item) = view.movies.first().or_else(|| view.other.first()) {
            let item = item.clone();
            let torrent_id = item.torrent_id.clone();
            let file_index = item.video.torrent_file_index;
            let action = self.media_item_action(&item);
            let item_id = item.id.clone();
            let restore_id = item.id.clone();
            let mut meta = vec![item.category.label().to_string()];
            if let Some(year) = item.year {
                meta.push(year.to_string());
            }
            if let Some(resolution) = &item.resolution {
                meta.push(resolution.clone());
            }
            let actions = div()
                .flex()
                .items_center()
                .gap_2()
                .when(
                    action == components::MediaItemAction::Playable,
                    |el| {
                        el.child(
                            primary_button_with_icon("home.featured.play", "Play", LucideIcon::Play)
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.handle_command(
                                        Command::PlayTorrent {
                                            torrent_id: torrent_id.clone(),
                                            file_index,
                                        },
                                        cx,
                                    );
                                })),
                        )
                    },
                )
                .when(action == components::MediaItemAction::Restorable, |el| {
                    el.child(
                        primary_button_with_icon(
                            "home.featured.restore",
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
                        })),
                    )
                })
                .when(action == components::MediaItemAction::Unavailable, |el| {
                    el.child(source_unavailable_label("home.featured.source_unavailable"))
                })
                .child(
                    button_with_icon("home.featured.details", "Details", LucideIcon::Info)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.coordinator.state_mut().search.details_item =
                                Some(item_id.clone());
                            cx.notify();
                        })),
                )
                .into_any_element();
            return Some((
                item.title.clone(),
                meta.join(" · "),
                item.poster().map(std::path::PathBuf::from),
                actions,
            ));
        }
        if let Some(series) = view.series.first() {
            let key = series.key.clone();
            let meta = format!(
                "{} · {} season{}, {} episode{}",
                series.category.label(),
                series.seasons.len(),
                if series.seasons.len() == 1 { "" } else { "s" },
                series.episode_count,
                if series.episode_count == 1 { "" } else { "s" }
            );
            let action = button_with_icon(
                "home.featured.details",
                "View episodes",
                LucideIcon::ListVideo,
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                view.coordinator.state_mut().search.details_series_key = Some(key.clone());
                cx.notify();
            }))
            .into_any_element();
            return Some((
                series.title.clone(),
                meta,
                series.poster_path.clone().map(std::path::PathBuf::from),
                action,
            ));
        }
        None
    }

    /// Fallback hero (no watch history yet): real library content in the same
    /// anatomy as Continue watching - artwork above, a solid footer band with
    /// the title, metadata and the existing action below.
    fn render_featured_hero(
        &self,
        title: String,
        meta: String,
        poster: Option<std::path::PathBuf>,
        action: AnyElement,
        compact: bool,
        fill: bool,
    ) -> AnyElement {
        let backdrop: AnyElement = match poster {
            Some(path) => div()
                .size_full()
                .overflow_hidden()
                .child(
                    img(path)
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                )
                .into_any_element(),
            None => components::hero_backdrop(&title, LucideIcon::Clapperboard),
        };
        let badge = div()
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(theme::RADIUS_SM))
            .bg(rgba(theme::media_scrim(0xD9)))
            .text_size(px(theme::TYPE_CAPTION))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::MEDIA_TEXT))
            .child("FEATURED IN YOUR LIBRARY");
        div()
            .id("home.featured_hero")
            .role(gpui::Role::Group)
            .aria_label("Featured in your library")
            .accessibility_id("home.featured_hero")
            .debug_selector(|| "home.featured_hero".to_string())
            .relative()
            .w_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .when(fill, |el| el.flex_1().min_h(px(330.0)))
            .when(!fill, |el| el.h(px(if compact { 300.0 } else { 330.0 })))
            .rounded(px(theme::RADIUS_XL))
            .overflow_hidden()
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .bg(rgb(theme::surface()))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .bg(rgb(theme::elevated()))
                    .child(backdrop)
                    .child(
                        div()
                            .absolute()
                            .top(px(16.0))
                            .left(px(16.0))
                            .flex()
                            .child(badge),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(theme::SPACE_4))
                    .w_full()
                    .flex_shrink_0()
                    .px(px(if compact { 16.0 } else { 20.0 }))
                    .py(px(16.0))
                    .bg(rgb(theme::surface()))
                    .border_t_1()
                    .border_color(rgba(theme::subtle_border()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .min_w_0()
                            .flex_1()
                            .child(
                                div()
                                    .text_size(px(if compact {
                                        theme::TYPE_SECTION_TITLE
                                    } else {
                                        24.0
                                    }))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .truncate()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(theme::TYPE_LABEL))
                                    .text_color(rgb(theme::text_muted()))
                                    .truncate()
                                    .child(meta),
                            ),
                    )
                    .child(div().flex_shrink_0().child(action)),
            )
            .into_any_element()
    }

    /// A Recently watched tile: 2:3 artwork with the title directly beneath
    /// it. No surrounding card surface, so the artwork carries the tile.
    fn render_history_card(&self, entry: &HistoryEntry, cx: &mut Context<Self>) -> AnyElement {
        const TILE_WIDTH: f32 = 176.0;
        let fraction = if entry.duration > 0.0 {
            (entry.position / entry.duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        // Same artwork lifecycle as the History rows: cached poster, then the
        // generated thumbnail's real state (pending shows a skeleton inside the
        // 2:3 poster box, finished/failed shows the monogram).
        let artwork_state = self.history_artwork_state(entry);
        let entry_click = entry.clone();
        let (display_title, file_name) = self.history_display(entry);
        let card_aria = match &file_name {
            Some(file) => format!("{display_title}, file {file}"),
            None => display_title.clone(),
        };
        let preview: AnyElement = match &artwork_state {
            crate::core::state::ArtworkState::Ready(path) => img(path.clone())
                .size_full()
                .rounded(px(theme::RADIUS_LG))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            crate::core::state::ArtworkState::Pending => components::artwork_skeleton(
                TILE_WIDTH,
                layout::poster_height(TILE_WIDTH),
                theme::RADIUS_LG,
            ),
            crate::core::state::ArtworkState::Unavailable => {
                components::poster_placeholder(&display_title, LucideIcon::Film, false)
            }
        };
        div()
            .id(format!("home.history.{}.card", entry.id))
            .role(gpui::Role::Group)
            .aria_label(card_aria)
            .accessibility_id(format!("home.history.{}.card", entry.id))
            .debug_selector({
                let id = format!("home.history.{}.card", entry.id);
                move || id.clone()
            })
            .w(px(TILE_WIDTH))
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_2))
            .flex_shrink_0()
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(layout::poster_height(TILE_WIDTH)))
                    .rounded(px(theme::RADIUS_LG))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .bg(rgb(theme::elevated()))
                    .child(preview)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(4.0))
                            .bg(rgba(theme::media_scrim(0xD9)))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(fraction))
                                    .bg(rgb(theme::MEDIA_ACCENT)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .w_full()
                    .child(
                        div()
                            .text_size(px(theme::TYPE_BODY))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::text()))
                            .truncate()
                            .child(display_title),
                    )
                    .when_some(file_name, |el, file| {
                        let file_id = format!("home.history.{}.file", entry.id);
                        let file_debug = file_id.clone();
                        let aria = file.clone();
                        el.child(
                            div()
                                .id(file_id.clone())
                                .role(gpui::Role::Label)
                                .aria_label(aria)
                                .accessibility_id(file_id)
                                .debug_selector(move || file_debug.clone())
                                .text_size(px(theme::TYPE_CAPTION))
                                .font_family(theme::FONT_MONO)
                                .text_color(rgb(theme::text_muted()))
                                .truncate()
                                .child(file),
                        )
                    })
                    .child({
                        let played = format!(
                            "{} / {}  ·  Last played {}",
                            format_time(entry.position),
                            format_time(entry.duration),
                            format_human_date(entry.last_played_at)
                        );
                        let played_id = format!("home.history.{}.last_played", entry.id);
                        let played_debug = played_id.clone();
                        let aria = played.clone();
                        div()
                            .id(played_id.clone())
                            .role(gpui::Role::Label)
                            .aria_label(aria)
                            .accessibility_id(played_id)
                            .debug_selector(move || played_debug.clone())
                            .text_size(px(theme::TYPE_CAPTION))
                            .font_family(theme::FONT_MONO)
                            .font_features(theme::tabular_numbers())
                            .text_color(rgb(theme::text_muted()))
                            .truncate()
                            .child(played)
                    })
                    .child(
                        div().pt(px(6.0)).flex().child(
                            primary_button_with_icon(
                                format!("home.history.{}.continue", entry.id),
                                "Resume",
                                LucideIcon::Play,
                            )
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.coordinator.continue_history(&entry_click);
                                    cx.notify();
                                },
                            )),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn render_home_media_card(
        &self,
        item: &crate::media::model::MediaItem,
        index: usize,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let torrent_id = item.torrent_id.clone();
        let file_index = item.video.torrent_file_index;
        let action = self.media_item_action(item);
        let status_badge: Option<gpui::SharedString> = self
            .media_item_cleaned(item)
            .then(|| "Cleaned · re-download".into());
        let item_id = item.id.clone();
        let restore_id = item.id.clone();
        let mut meta = vec![item.category.label().to_string()];
        if let Some(year) = item.year {
            meta.push(year.to_string());
        }
        if let Some(resolution) = &item.resolution {
            meta.push(resolution.clone());
        }
        let progress = self
            .coordinator
            .library()
            .history_for(&item.torrent_id, item.video.torrent_file_index)
            .filter(|history| history.duration > 0.0)
            .map(|history| (history.position / history.duration).clamp(0.0, 1.0) as f32);
        let primary = if action == components::MediaItemAction::Playable {
            Some(
                components::card_primary_action(
                    format!("home.media.{index}.play"),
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
                    format!("home.media.{index}.restore"),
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
                source_unavailable_label(format!("home.media.{index}.source_unavailable"))
                    .into_any_element(),
            )
        };
        let details = components::card_icon_action(
            format!("home.media.{index}.details"),
            "Details",
            LucideIcon::Info,
            false,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            view.coordinator.state_mut().search.details_item = Some(item_id.clone());
            cx.notify();
        }))
        .into_any_element();
        let actions = components::card_action_row(primary, vec![details]);
        // Same warning boundary as the Library tile for an item whose source is
        // gone (spec §8.4).
        components::media_poster_card(
            format!("home.media.{index}.card"),
            item.title.clone(),
            meta.join(" · "),
            item.category.label(),
            components::artwork_from_path(item.poster().map(std::path::PathBuf::from)),
            if compact { 150.0 } else { 168.0 },
            if compact { 225.0 } else { 252.0 },
            progress,
            actions,
            action == components::MediaItemAction::Unavailable,
            status_badge,
        )
        .into_any_element()
    }

    fn render_home_series_card(
        &self,
        series: &crate::media::model::SeriesGroup,
        index: usize,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = series.key.clone();
        let meta = format!(
            "{} · {} season{} · {} episode{}",
            series.category.label(),
            series.seasons.len(),
            if series.seasons.len() == 1 { "" } else { "s" },
            series.episode_count,
            if series.episode_count == 1 { "" } else { "s" }
        );
        let episodes = button_with_icon(
            format!("home.series.{index}.details"),
            "Episodes",
            LucideIcon::ListVideo,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            view.coordinator.state_mut().search.details_series_key = Some(key.clone());
            cx.notify();
        }))
        .into_any_element();
        let actions = components::card_action_row(Some(episodes), Vec::new());
        components::media_poster_card(
            format!("home.series.{index}.card"),
            series.title.clone(),
            meta,
            series.category.label(),
            components::artwork_from_path(series.poster_path.clone().map(std::path::PathBuf::from)),
            if compact { 150.0 } else { 168.0 },
            if compact { 225.0 } else { 252.0 },
            None,
            actions,
            false,
            None,
        )
        .into_any_element()
    }

    fn render_home_completed_card(
        &self,
        t: &TorrentView,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let file_index = t.selected_file;
        let id_details = t.id.clone();
        let id_play = t.id.clone();
        // Poster first, otherwise the generated thumbnail's real lifecycle
        // state so a running generation shows a skeleton and a finished one
        // falls back to the monogram.
        let thumbnail_state = match self.coordinator.poster_for_torrent(&t.info_hash) {
            Some(path) => crate::core::state::ArtworkState::Ready(path),
            None => match t.selected_file {
                Some(fi) => self.coordinator.artwork_state_for_torrent(&t.info_hash, fi),
                None => crate::core::state::ArtworkState::Unavailable,
            },
        };
        let selected_name = t
            .selected_file_entry()
            .map(|f| f.relative_path.clone())
            .unwrap_or_else(|| t.name.clone());
        let primary = file_index.map(|fi| {
            components::card_primary_action(
                format!("home.library.{}.play", t.id),
                "Play",
                LucideIcon::Play,
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                view.handle_command(
                    Command::PlayTorrent {
                        torrent_id: id_play.clone(),
                        file_index: fi,
                    },
                    cx,
                );
            }))
            .into_any_element()
        });
        let details = components::card_icon_action(
            format!("home.library.{}.details", t.id),
            "Details",
            LucideIcon::Info,
            false,
        )
        .on_click(cx.listener(move |view, _, _, cx| {
            view.coordinator.select_torrent(id_details.clone());
            cx.notify();
        }))
        .into_any_element();
        let actions = components::card_action_row(primary, vec![details]);
        let badge = if self
            .coordinator
            .state()
            .cleaned_torrents
            .contains(&t.info_hash)
        {
            "Cleaned · re-download"
        } else {
            "Downloaded"
        };
        components::media_poster_card(
            format!("home.library.{}.card", t.id),
            t.name.clone(),
            format!("{} · {}", selected_name, format_bytes(t.stats.total_bytes)),
            badge,
            thumbnail_state.clone(),
            if compact { 150.0 } else { 168.0 },
            if compact { 225.0 } else { 252.0 },
            None,
            actions,
            false,
            None,
        )
        .into_any_element()
    }

    fn render_home_local_card(
        &self,
        entry: &crate::library::models::LibraryEntry,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = entry.local_path.clone();
        let thumbnail_state = match entry.local_path.as_ref() {
            Some(path) => self.coordinator.artwork_state_for_local(path),
            None => crate::core::state::ArtworkState::Unavailable,
        };
        let play = components::card_primary_action(
            format!("home.local.{}.play", entry.id),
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
        components::media_poster_card(
            format!("home.local.{}.card", entry.id),
            entry.name.clone(),
            format_bytes(entry.total_bytes),
            "Local",
            thumbnail_state.clone(),
            if compact { 150.0 } else { 168.0 },
            if compact { 225.0 } else { 252.0 },
            None,
            actions,
            false,
            None,
        )
        .into_any_element()
    }

    #[allow(dead_code)]
    pub(crate) fn history_artwork(&self, entry: &HistoryEntry) -> Option<std::path::PathBuf> {
        if let (Some(torrent_id), Some(file_index)) = (&entry.torrent_id, entry.file_index)
            && let Some(item) = self.coordinator.media_items().iter().find(|item| {
                item.torrent_id == *torrent_id && item.video.torrent_file_index == file_index
            })
            && let Some(poster) = item.poster()
        {
            return Some(std::path::PathBuf::from(poster));
        }
        self.history_thumbnail(entry)
    }

    fn history_media_title(&self, entry: &HistoryEntry) -> Option<String> {
        let (Some(torrent_id), Some(file_index)) = (&entry.torrent_id, entry.file_index) else {
            return None;
        };
        self.coordinator
            .media_items()
            .iter()
            .find(|item| {
                item.torrent_id == *torrent_id && item.video.torrent_file_index == file_index
            })
            .map(|item| item.title.clone())
    }

    /// Cleaned title and optional secondary filename for any history entry.
    pub(crate) fn history_display(&self, entry: &HistoryEntry) -> (String, Option<String>) {
        let media_title = self.history_media_title(entry);
        crate::ui::history::history_display_title(entry, media_title.as_deref())
    }

    fn hero_title_meta(&self, entry: &HistoryEntry) -> (String, Option<String>, Option<String>) {
        let item =
            entry
                .torrent_id
                .as_ref()
                .zip(entry.file_index)
                .and_then(|(torrent_id, file_index)| {
                    self.coordinator.media_items().iter().find(|item| {
                        item.torrent_id == *torrent_id
                            && item.video.torrent_file_index == file_index
                    })
                });
        let (title, file) =
            crate::ui::history::history_display_title(entry, item.map(|i| i.title.as_str()));
        if let Some(item) = item {
            let mut parts = vec![item.category.label().to_string()];
            if let Some(year) = item.year {
                parts.push(year.to_string());
            }
            if let Some(resolution) = &item.resolution {
                parts.push(resolution.clone());
            }
            return (title, file, Some(parts.join(" · ")));
        }
        (title, file, None)
    }

    /// Artwork state for a history entry: a cached poster wins, otherwise the
    /// generated thumbnail's real lifecycle distinguishes pending from
    /// unavailable.
    pub(crate) fn history_artwork_state(
        &self,
        entry: &HistoryEntry,
    ) -> crate::core::state::ArtworkState {
        if let (Some(torrent_id), Some(file_index)) = (&entry.torrent_id, entry.file_index) {
            if let Some(item) = self.coordinator.media_items().iter().find(|item| {
                item.torrent_id == *torrent_id && item.video.torrent_file_index == file_index
            }) && let Some(poster) = item.poster()
            {
                return crate::core::state::ArtworkState::Ready(std::path::PathBuf::from(poster));
            }
            return self
                .coordinator
                .artwork_state_for_torrent(torrent_id, file_index);
        }
        match entry
            .source_path
            .as_deref()
            .or(entry.fallback_path.as_deref())
        {
            Some(path) => self
                .coordinator
                .artwork_state_for_local(std::path::Path::new(path)),
            None => crate::core::state::ArtworkState::Unavailable,
        }
    }

    fn history_thumbnail(&self, entry: &HistoryEntry) -> Option<std::path::PathBuf> {
        if let (Some(torrent_id), Some(file_index)) = (&entry.torrent_id, entry.file_index)
            && let Some(path) = self
                .coordinator
                .thumbnail_for_torrent(torrent_id, file_index)
        {
            return Some(path);
        }
        let local = entry
            .source_path
            .as_ref()
            .or(entry.fallback_path.as_ref())
            .map(std::path::PathBuf::from)?;
        self.coordinator.thumbnail_for_local(&local)
    }

    /// One compact row of the Active downloads rail: title, real progress,
    /// the actual download state and the existing per-transfer actions.
    fn render_home_download_row(&self, t: &TorrentView, cx: &mut Context<Self>) -> AnyElement {
        let fraction = t.stats.progress_fraction();
        let id_details = t.id.clone();
        let id_pause = t.id.clone();
        let id_resume = t.id.clone();
        let id_play = t.id.clone();
        let play_file = t.selected_file;
        let can_pause = matches!(t.status, TorrentStatus::Downloading | TorrentStatus::Queued);
        let can_resume = matches!(
            t.status,
            TorrentStatus::Paused | TorrentStatus::Failed | TorrentStatus::AwaitingSelection
        );
        let can_play = play_file.is_some()
            && !matches!(
                t.status,
                TorrentStatus::ResolvingMetadata | TorrentStatus::Failed
            );
        let total = t.stats.total_bytes.max(t.stats.progress_bytes);
        div()
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_2))
            .px(px(theme::SPACE_4))
            .py(px(14.0))
            .w_full()
            .child(
                div()
                    .text_size(px(theme::TYPE_BODY))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::text()))
                    .truncate()
                    .child(t.name.clone()),
            )
            .child(crate::ui::animation::progress::animated_progress_bar(
                format!("home.progress.{}", t.id),
                fraction,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(theme::SPACE_2))
                    .child(
                        div()
                            .font_family(theme::FONT_MONO)
                            .font_features(theme::tabular_numbers())
                            .text_size(px(theme::TYPE_CAPTION))
                            .text_color(rgb(theme::text_muted()))
                            .truncate()
                            .child(format!(
                                "{} / {}",
                                format_bytes(t.stats.progress_bytes),
                                format_bytes(total)
                            )),
                    )
                    .child(
                        div()
                            .font_family(theme::FONT_MONO)
                            .font_features(theme::tabular_numbers())
                            .text_size(px(theme::TYPE_CAPTION))
                            .text_color(rgb(theme::text_muted()))
                            .flex_shrink_0()
                            .child(format!(
                                "{} · ↓ {}/s",
                                t.status.label(),
                                format_bytes(t.stats.download_bps)
                            )),
                    ),
            )
            .when_some(t.error.clone(), |el, err| {
                el.child(
                    div()
                        .text_size(px(theme::TYPE_LABEL))
                        .text_color(rgb(theme::danger_text()))
                        .child(err),
                )
            })
            .child(
                // Playback (watch the selected file now) is grouped apart from
                // the transfer controls (pause/resume the download); navigation
                // to the details screen stays at the trailing edge.
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(theme::SPACE_2))
                    .pt(px(2.0))
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(theme::SPACE_2))
                            .when(can_play, |el| {
                                el.child(
                                    primary_button_with_icon(
                                        format!("home.torrent.{}.play", t.id),
                                        "Play",
                                        LucideIcon::Play,
                                    )
                                    .on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            if let Some(fi) = play_file {
                                                view.handle_command(
                                                    Command::PlayTorrent {
                                                        torrent_id: id_play.clone(),
                                                        file_index: fi,
                                                    },
                                                    cx,
                                                );
                                            }
                                        },
                                    )),
                                )
                            })
                            .when(can_play && (can_pause || can_resume), |el| {
                                el.child(
                                    div()
                                        .w(px(1.0))
                                        .h(px(20.0))
                                        .bg(rgba(theme::subtle_border())),
                                )
                            })
                            .when(can_pause, |el| {
                                el.child(
                                    button_with_icon(
                                        format!("home.torrent.{}.pause", t.id),
                                        "Pause",
                                        LucideIcon::Pause,
                                    )
                                    .on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            view.handle_command(
                                                Command::PauseDownload {
                                                    torrent_id: id_pause.clone(),
                                                },
                                                cx,
                                            );
                                        },
                                    )),
                                )
                            })
                            .when(can_resume, |el| {
                                el.child(
                                    button_with_icon(
                                        format!("home.torrent.{}.resume", t.id),
                                        "Resume",
                                        LucideIcon::Play,
                                    )
                                    .on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            view.handle_command(
                                                Command::ResumeDownload {
                                                    torrent_id: id_resume.clone(),
                                                },
                                                cx,
                                            );
                                        },
                                    )),
                                )
                            }),
                    )
                    .child(
                        ghost_button_with_icon(
                            format!("home.torrent.{}.details", t.id),
                            "Details",
                            LucideIcon::Info,
                        )
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.coordinator.select_torrent(id_details.clone());
                            cx.notify();
                        })),
                    ),
            )
            .into_any_element()
    }
}

fn home_scroll(content: impl IntoElement) -> AnyElement {
    div()
        .id("home.screen")
        .role(gpui::Role::Group)
        .aria_label("Home")
        .accessibility_id("home.screen")
        .debug_selector(|| "home.screen".to_string())
        .size_full()
        .overflow_y_scroll()
        .restrict_scroll_to_axis()
        .child(content)
        .into_any_element()
}

fn horizontal_shelf(id: &'static str, cards: Vec<AnyElement>) -> AnyElement {
    div()
        .id(id)
        .role(gpui::Role::Group)
        .aria_label("Media shelf")
        .accessibility_id(id)
        .debug_selector(move || id.to_string())
        .flex()
        .flex_row()
        .flex_wrap()
        .items_start()
        .gap(px(layout::CARD_GAP))
        .w_full()
        .flex_shrink_0()
        .children(cards.into_iter().map(|card| div().flex_none().child(card)))
        .into_any_element()
}
