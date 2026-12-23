use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{
    HistoryEntry, Screen, TorrentStatus, TorrentView, format_bytes, format_human_date, format_time,
};
use crate::ui::components;
use crate::ui::layout;
use crate::ui::theme;
use crate::ui::widgets::{
    button_with_icon, empty_state, ghost_button_with_icon, primary_button_with_icon, progress_bar,
    progress_bar_on_media, source_unavailable_label, tooltip_text,
};
use gpui::{
    AnyElement, Context, FontWeight, ObjectFit, Window, div, img, linear_color_stop,
    linear_gradient, prelude::*, px, relative, rgb, rgba,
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
                            .text_3xl()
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

        // --- Hero: continue watching, or real featured library content ----------
        if let Some(entry) = history.first().cloned() {
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .w_full()
                    .flex_shrink_0()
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
                    .child(self.render_continue_hero(&entry, compact, cx)),
            );
        } else if let Some((title, meta, poster, action)) = self.featured_library_hero(cx) {
            content =
                content.child(self.render_featured_hero(title, meta, poster, action, compact));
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

        // --- Active downloads summary -------------------------------------------
        if !active.is_empty() {
            let rows: Vec<AnyElement> = active
                .iter()
                .take(4)
                .map(|t| self.render_home_download_row(t, cx))
                .collect();
            let more = active.len().saturating_sub(4);
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(components::section_heading(
                        "home.section.downloading",
                        "Active downloads",
                        Some(if more > 0 {
                            "Transfer progress updates live. Open Downloads to see every transfer."
                        } else {
                            "Transfer progress updates live."
                        }),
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
                            .rounded(px(theme::RADIUS_LG))
                            .bg(rgb(theme::surface()))
                            .border_1()
                            .border_color(rgba(theme::subtle_border()))
                            .when(!rows.is_empty(), |el| {
                                el.child(div().flex().flex_col().children(
                                    rows.into_iter().enumerate().map(|(i, row)| {
                                        div()
                                            .when(i > 0, |el| {
                                                el.border_t_1()
                                                    .border_color(rgba(theme::subtle_border()))
                                            })
                                            .child(row)
                                    }),
                                ))
                            })
                            .when(more > 0, |el| {
                                el.child(
                                    div()
                                        .px_4()
                                        .py_2()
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
                    ),
            );
        }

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

    fn render_continue_hero(
        &self,
        entry: &HistoryEntry,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fraction = if entry.duration > 0.0 {
            (entry.position / entry.duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let thumbnail = self.history_artwork(entry);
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
                        .object_fit(ObjectFit::Cover)
                        .into_any_element(),
                )
                .into_any_element(),
            None => components::hero_backdrop(&hero_title, LucideIcon::Film),
        };
        div()
            .id("home.continue_hero")
            .role(gpui::Role::Group)
            .aria_label("Continue watching")
            .accessibility_id("home.continue_hero")
            .debug_selector(|| "home.continue_hero".to_string())
            .relative()
            .w_full()
            .flex_shrink_0()
            .h(px(if compact { 340.0 } else { 300.0 }))
            .rounded(px(theme::RADIUS_XL))
            .overflow_hidden()
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .bg(rgb(theme::elevated()))
            .child(backdrop)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .bg(linear_gradient(
                        0.0,
                        linear_color_stop(rgba(theme::media_scrim(0xFA)), 0.0),
                        linear_color_stop(rgba(theme::media_scrim(0x00)), 0.55),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .p(px(if compact { 18.0 } else { 26.0 }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .max_w(px(620.0))
                            .child(
                                div()
                                    .id("home.hero.badge")
                                    .role(gpui::Role::Label)
                                    .aria_label("CONTINUE WATCHING")
                                    .accessibility_id("home.hero.badge")
                                    .debug_selector(|| "home.hero.badge".to_string())
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(theme::RADIUS_SM))
                                    .bg(rgba(theme::media_scrim(0xCC)))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::MEDIA_TEXT))
                                    .child("CONTINUE WATCHING"),
                            )
                            .child(
                                div()
                                    .id("home.hero.title")
                                    .role(gpui::Role::Heading)
                                    .aria_label(hero_title.clone())
                                    .accessibility_id("home.hero.title")
                                    .debug_selector(|| "home.hero.title".to_string())
                                    .when(compact, |el| el.text_2xl())
                                    .when(!compact, |el| el.text_3xl())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::MEDIA_TEXT))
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
                                        .text_xs()
                                        .font_family(theme::FONT_MONO)
                                        .text_color(rgb(theme::MEDIA_TEXT_MUTED))
                                        .truncate()
                                        .child(file),
                                )
                            })
                            .when_some(hero_meta, |el, meta| {
                                el.child(
                                    div()
                                        .text_sm()
                                        .text_color(rgb(theme::MEDIA_TEXT_MUTED))
                                        .child(meta),
                                )
                            })
                            .child({
                                let played = format!(
                                    "{} / {}  ·  Last played {}",
                                    format_time(entry.position),
                                    format_time(entry.duration),
                                    format_human_date(entry.last_played_at)
                                );
                                let aria = played.clone();
                                div()
                                    .id("home.hero.last_played")
                                    .role(gpui::Role::Label)
                                    .aria_label(aria)
                                    .accessibility_id("home.hero.last_played")
                                    .debug_selector(|| "home.hero.last_played".to_string())
                                    .text_xs()
                                    .font_family(theme::FONT_MONO)
                                    .text_color(rgb(theme::MEDIA_TEXT_MUTED))
                                    .child(played)
                            })
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(380.0))
                                    .pt_1()
                                    .child(progress_bar_on_media(fraction)),
                            )
                            .child(
                                div().pt_2().flex().items_center().gap_2().child(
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

    fn render_featured_hero(
        &self,
        title: String,
        meta: String,
        poster: Option<std::path::PathBuf>,
        action: AnyElement,
        compact: bool,
    ) -> AnyElement {
        let backdrop: AnyElement = match poster {
            Some(path) => img(path)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => components::hero_backdrop(&title, LucideIcon::Clapperboard),
        };
        div()
            .id("home.featured_hero")
            .role(gpui::Role::Group)
            .aria_label("Featured in your library")
            .accessibility_id("home.featured_hero")
            .debug_selector(|| "home.featured_hero".to_string())
            .relative()
            .w_full()
            .flex_shrink_0()
            .h(px(if compact { 300.0 } else { 260.0 }))
            .rounded(px(theme::RADIUS_XL))
            .overflow_hidden()
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .bg(rgb(theme::elevated()))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .overflow_hidden()
                    .child(backdrop),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .bg(linear_gradient(
                        0.0,
                        linear_color_stop(rgba(theme::media_scrim(0xFA)), 0.0),
                        linear_color_stop(rgba(theme::media_scrim(0x00)), 0.55),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .p(px(if compact { 18.0 } else { 24.0 }))
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::MEDIA_TEXT))
                            .child("FEATURED IN YOUR LIBRARY"),
                    )
                    .child(
                        div()
                            .when(compact, |el| el.text_2xl())
                            .when(!compact, |el| el.text_3xl())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::MEDIA_TEXT))
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::MEDIA_TEXT_MUTED))
                            .child(meta),
                    )
                    .child(div().pt_1().flex().items_center().gap_2().child(action)),
            )
            .into_any_element()
    }

    fn render_history_card(&self, entry: &HistoryEntry, cx: &mut Context<Self>) -> AnyElement {
        let fraction = if entry.duration > 0.0 {
            (entry.position / entry.duration).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let thumbnail = self.history_thumbnail(entry);
        let entry_click = entry.clone();
        let (display_title, file_name) = self.history_display(entry);
        let card_aria = match &file_name {
            Some(file) => format!("{display_title}, file {file}"),
            None => display_title.clone(),
        };
        let preview: AnyElement = match thumbnail {
            Some(path) => img(path)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => components::poster_placeholder(&display_title, LucideIcon::Film, false),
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
            .w(px(260.0))
            .flex()
            .flex_col()
            .flex_shrink_0()
            .rounded(px(theme::RADIUS_LG))
            .overflow_hidden()
            .bg(rgb(theme::surface()))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(146.0))
                    .bg(rgb(theme::elevated()))
                    .overflow_hidden()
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
                    .gap_1()
                    .p_3()
                    .child(
                        div()
                            .text_sm()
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
                                .text_xs()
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
                            .text_xs()
                            .font_family(theme::FONT_MONO)
                            .text_color(rgb(theme::text_muted()))
                            .truncate()
                            .child(played)
                    })
                    .child(
                        div().pt_1().flex().child(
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
        let actions = div()
            .flex()
            .items_center()
            .gap_2()
            .when(action == components::MediaItemAction::Playable, |el| {
                el.child(
                    primary_button_with_icon(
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
                    })),
                )
            })
            .when(action == components::MediaItemAction::Restorable, |el| {
                el.child(
                    primary_button_with_icon(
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
                    })),
                )
            })
            .when(action == components::MediaItemAction::Unavailable, |el| {
                el.child(source_unavailable_label(format!(
                    "home.media.{index}.source_unavailable"
                )))
            })
            .child(
                button_with_icon(
                    format!("home.media.{index}.details"),
                    "Details",
                    LucideIcon::Info,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.coordinator.state_mut().search.details_item = Some(item_id.clone());
                    cx.notify();
                })),
            )
            .into_any_element();
        components::media_poster_card(
            format!("home.media.{index}.card"),
            item.title.clone(),
            meta.join(" · "),
            item.category.label(),
            item.poster().map(std::path::PathBuf::from),
            if compact { 168.0 } else { 186.0 },
            if compact { 226.0 } else { 250.0 },
            progress,
            actions,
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
        let actions = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                button_with_icon(
                    format!("home.series.{index}.details"),
                    "Episodes",
                    LucideIcon::ListVideo,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.coordinator.state_mut().search.details_series_key = Some(key.clone());
                    cx.notify();
                })),
            )
            .into_any_element();
        components::media_poster_card(
            format!("home.series.{index}.card"),
            series.title.clone(),
            meta,
            series.category.label(),
            series.poster_path.clone().map(std::path::PathBuf::from),
            if compact { 168.0 } else { 186.0 },
            if compact { 226.0 } else { 250.0 },
            None,
            actions,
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
        let thumbnail = self
            .coordinator
            .poster_for_torrent(&t.info_hash)
            .or_else(|| {
                t.selected_file
                    .and_then(|fi| self.coordinator.thumbnail_for_torrent(&t.info_hash, fi))
            });
        let selected_name = t
            .selected_file_entry()
            .map(|f| f.relative_path.clone())
            .unwrap_or_else(|| t.name.clone());
        let actions = div()
            .flex()
            .items_center()
            .gap_2()
            .when(file_index.is_some(), |el| {
                el.child(
                    primary_button_with_icon(
                        format!("home.library.{}.play", t.id),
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
                    })),
                )
            })
            .child(
                button_with_icon(
                    format!("home.library.{}.details", t.id),
                    "Details",
                    LucideIcon::Info,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.coordinator.select_torrent(id_details.clone());
                    cx.notify();
                })),
            )
            .into_any_element();
        components::media_poster_card(
            format!("home.library.{}.card", t.id),
            t.name.clone(),
            format!("{} · {}", selected_name, format_bytes(t.stats.total_bytes)),
            "Downloaded",
            thumbnail,
            if compact { 168.0 } else { 186.0 },
            if compact { 226.0 } else { 250.0 },
            None,
            actions,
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
        let thumbnail = entry
            .local_path
            .as_ref()
            .and_then(|p| self.coordinator.thumbnail_for_local(p));
        let actions = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                primary_button_with_icon(
                    format!("home.local.{}.play", entry.id),
                    "Play",
                    LucideIcon::Play,
                )
                .on_click(cx.listener(move |view, _, _, cx| {
                    if let Some(path) = path.clone() {
                        view.handle_command(Command::OpenLocalFile { path }, cx);
                    }
                })),
            )
            .into_any_element();
        components::media_poster_card(
            format!("home.local.{}.card", entry.id),
            entry.name.clone(),
            format!("{} · {}", entry.name, format_bytes(entry.total_bytes)),
            "Local",
            thumbnail,
            if compact { 168.0 } else { 186.0 },
            if compact { 226.0 } else { 250.0 },
            None,
            actions,
        )
        .into_any_element()
    }

    fn history_artwork(&self, entry: &HistoryEntry) -> Option<std::path::PathBuf> {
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
            .gap_2()
            .p_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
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
                                    .truncate()
                                    .child(t.name.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(theme::FONT_MONO)
                                    .text_color(rgb(theme::text_muted()))
                                    .child(format!(
                                        "{} / {}  ·  {}  ·  ↓ {}/s",
                                        format_bytes(t.stats.progress_bytes),
                                        format_bytes(total),
                                        t.status.label(),
                                        format_bytes(t.stats.download_bps)
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap_2()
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
                            })
                            .child(
                                ghost_button_with_icon(
                                    format!("home.torrent.{}.details", t.id),
                                    "Details",
                                    LucideIcon::Info,
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.coordinator.select_torrent(id_details.clone());
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            )
            .child(progress_bar(fraction))
            .when_some(t.error.clone(), |el, err| {
                el.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::danger_text()))
                        .child(err),
                )
            })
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
        .gap_4()
        .w_full()
        .flex_shrink_0()
        .children(cards.into_iter().map(|card| div().flex_none().child(card)))
        .into_any_element()
}
