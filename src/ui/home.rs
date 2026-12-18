use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{
    HistoryEntry, Screen, TorrentStatus, TorrentView, format_bytes, format_date, format_time,
};
use crate::ui::theme;
use crate::ui::widgets::{
    button, card, empty_state, ghost_button, icon, media_card, primary_button, progress_bar,
    section_header,
};
use gpui::{AnyElement, Context, FontWeight, ObjectFit, Window, div, img, prelude::*, px, rgb};
use gpui_icons::LucideIcon;

impl AppView {
    pub(crate) fn render_home(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let compact = window.viewport_size().width.as_f32() < 720.0;
        let state = self.coordinator.state().clone();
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
        let has_content =
            !history.is_empty() || !state.torrents.is_empty() || !local_entries.is_empty();

        let mut root = div()
            .id("home.screen")
            .role(gpui::Role::Group)
            .aria_label("Home")
            .accessibility_id("home.screen")
            .debug_selector(|| "home.screen".to_string())
            .size_full()
            .overflow_y_scroll()
            .when(compact, |el| el.p_4().gap_4())
            .when(!compact, |el| el.px_8().py_8().gap_8())
            .flex()
            .flex_col()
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
                            .child("Home"),
                    )
                    .child(primary_button("home.add_video", "Add Video").on_click(
                        cx.listener(|view, _, window, cx| view.open_add_video(window, cx)),
                    )),
            );

        if !has_content {
            let actions = div()
                .flex()
                .gap_2()
                .child(
                    primary_button("home.empty_add_video", "Add Video").on_click(
                        cx.listener(|view, _, window, cx| view.open_add_video(window, cx)),
                    ),
                )
                .child(
                    button("home.empty_open_video", "Open video file...")
                        .on_click(cx.listener(|view, _, _, cx| view.prompt_open_file(cx))),
                )
                .child(
                    button("home.empty_open_torrent", "Open .torrent file...")
                        .on_click(cx.listener(|view, _, _, cx| view.prompt_open_torrent_file(cx))),
                )
                .into_any_element();
            return root
                .child(empty_state(
                    "home.empty",
                    "Start watching",
                    "Add a magnet link, a .torrent file, or a local video. Torrents stream while they download, so playback can begin in seconds. You can also drag and drop a file anywhere on the window.",
                    Some(actions),
                ))
                .into_any_element();
        }

        // --- Continue watching hero -------------------------------------------------
        if let Some(entry) = history.first().cloned() {
            let fraction = if entry.duration > 0.0 {
                (entry.position / entry.duration).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            let thumbnail = self.history_thumbnail(&entry);
            let entry_for_click = entry.clone();
            let preview: AnyElement = match thumbnail {
                Some(path) => img(path)
                    .when(compact, |el| el.w_full().h(px(200.0)))
                    .when(!compact, |el| el.w(px(288.0)).h(px(162.0)))
                    .rounded(px(theme::RADIUS_LG))
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                None => div()
                    .when(compact, |el| el.w_full().h(px(200.0)))
                    .when(!compact, |el| el.w(px(288.0)).h(px(162.0)))
                    .rounded(px(theme::RADIUS_LG))
                    .bg(rgb(theme::BG))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        icon(LucideIcon::Film)
                            .size(px(28.0))
                            .text_color(rgb(theme::TEXT_MUTED)),
                    )
                    .into_any_element(),
            };
            root = root.child(
                div()
                    .id("home.continue_hero")
                    .role(gpui::Role::Group)
                    .aria_label("Continue watching")
                    .accessibility_id("home.continue_hero")
                    .debug_selector(|| "home.continue_hero".to_string())
                    .flex()
                    .when(compact, |el| el.flex_col().items_start().gap_4())
                    .when(!compact, |el| el.items_center().gap_6())
                    .p_5()
                    .rounded(px(theme::RADIUS_XL))
                    .bg(rgb(theme::SURFACE))
                    .border_1()
                    .border_color(rgb(theme::ELEVATED))
                    .child(preview)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::ACCENT))
                                    .child("CONTINUE WATCHING"),
                            )
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::TEXT))
                                    .truncate()
                                    .child(entry.title.clone()),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_family(theme::FONT_MONO)
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(format!(
                                        "{} / {}  •  Last played {}",
                                        format_time(entry.position),
                                        format_time(entry.duration),
                                        format_date(entry.last_played_at)
                                    )),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(360.0))
                                    .child(progress_bar(fraction)),
                            )
                            // `flex` keeps the button at its natural width
                            // instead of stretching across a wide window.
                            .child(div().pt_1().flex().child(
                                primary_button("home.hero.resume", "Resume").on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.coordinator.continue_history(&entry_for_click);
                                        cx.notify();
                                    },
                                )),
                            )),
                    ),
            );
        }

        // --- Downloading / Preparing ------------------------------------------------
        if !active.is_empty() {
            let mut section = div().flex().flex_col().gap_3().child(section_header(
                "home.section.downloading",
                "Downloading",
                Some(
                    ghost_button("home.go_downloads", "Open Downloads")
                        .on_click(cx.listener(|view, _, _, cx| {
                            view.coordinator.navigate(Screen::Downloads);
                            cx.notify();
                        }))
                        .into_any_element(),
                ),
            ));
            for t in active {
                section = section.child(self.render_home_download_row(&t, cx));
            }
            root = root.child(section);
        }

        // --- Recently watched ---------------------------------------------------------
        let recent: Vec<&HistoryEntry> = history.iter().skip(1).collect();
        if !recent.is_empty() {
            let mut row_cards: Vec<AnyElement> = Vec::new();
            for entry in recent.iter().take(12) {
                let entry_click = (*entry).clone();
                let fraction = if entry.duration > 0.0 {
                    (entry.position / entry.duration).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                };
                let thumbnail = self.history_thumbnail(entry);
                let actions = div()
                    .flex()
                    .gap_2()
                    .child(
                        primary_button(format!("home.history.{}.continue", entry.id), "Resume")
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.coordinator.continue_history(&entry_click);
                                cx.notify();
                            })),
                    )
                    .into_any_element();
                row_cards.push(
                    media_card(
                        format!("home.history.{}.card", entry.id),
                        entry.title.clone(),
                        format!(
                            "{} / {}  •  {}",
                            format_time(entry.position),
                            format_time(entry.duration),
                            format_date(entry.last_played_at)
                        ),
                        "Watched",
                        thumbnail,
                        Some(fraction),
                        actions,
                    )
                    .into_any_element(),
                );
            }
            if history.len() > 1 {
                root = root.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(section_header(
                            "home.section.recent",
                            "Recently watched",
                            Some(
                                ghost_button("home.history_see_all", "See all")
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.coordinator.navigate(Screen::History);
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                            ),
                        ))
                        .child(horizontal_shelf("home.shelf.recent", row_cards)),
                );
            }
        } else if !history.is_empty() {
            // Single history entry: still offer "See all" to reach the History screen.
            root = root.child(div().flex().justify_end().child(
                ghost_button("home.history_see_all", "View history").on_click(cx.listener(
                    |view, _, _, cx| {
                        view.coordinator.navigate(Screen::History);
                        cx.notify();
                    },
                )),
            ));
        }

        // --- Your Library ---------------------------------------------------------------
        if !completed.is_empty() || !local_entries.is_empty() {
            let mut cards: Vec<AnyElement> = Vec::new();
            for t in completed.iter().take(12) {
                let file_index = t.selected_file;
                let id_details = t.id.clone();
                let id_play = t.id.clone();
                let thumbnail = t
                    .selected_file
                    .and_then(|fi| self.coordinator.thumbnail_for_torrent(&t.info_hash, fi));
                let selected_name = t
                    .selected_file_entry()
                    .map(|f| f.relative_path.clone())
                    .unwrap_or_else(|| t.name.clone());
                let actions = div()
                    .flex()
                    .gap_2()
                    .when(file_index.is_some(), |el| {
                        el.child(
                            primary_button(format!("home.library.{}.play", t.id), "Play").on_click(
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
                    .child(
                        button(format!("home.library.{}.details", t.id), "Details").on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.coordinator.select_torrent(id_details.clone());
                                cx.notify();
                            }),
                        ),
                    )
                    .into_any_element();
                cards.push(
                    media_card(
                        format!("home.library.{}.card", t.id),
                        t.name.clone(),
                        format!(
                            "{}  •  {}",
                            selected_name,
                            format_bytes(t.stats.total_bytes)
                        ),
                        "Downloaded",
                        thumbnail,
                        None,
                        actions,
                    )
                    .into_any_element(),
                );
            }
            for entry in local_entries.iter().take(12) {
                let path = entry.local_path.clone();
                let thumbnail = entry
                    .local_path
                    .as_ref()
                    .and_then(|p| self.coordinator.thumbnail_for_local(p));
                let actions = div()
                    .flex()
                    .gap_2()
                    .child(
                        primary_button(format!("home.local.{}.play", entry.id), "Play").on_click(
                            cx.listener(move |view, _, _, cx| {
                                if let Some(path) = path.clone() {
                                    view.handle_command(Command::OpenLocalFile { path }, cx);
                                }
                            }),
                        ),
                    )
                    .into_any_element();
                cards.push(
                    media_card(
                        format!("home.local.{}.card", entry.id),
                        entry.name.clone(),
                        entry
                            .local_path
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| entry.name.clone()),
                        "Local",
                        thumbnail,
                        None,
                        actions,
                    )
                    .into_any_element(),
                );
            }
            root = root.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(section_header(
                        "home.section.library",
                        "Your Library",
                        Some(
                            ghost_button("home.go_library", "Open Library")
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.coordinator.navigate(Screen::Library);
                                    cx.notify();
                                }))
                                .into_any_element(),
                        ),
                    ))
                    .child(horizontal_shelf("home.shelf.library", cards)),
            );
        }

        root.into_any_element()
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
        let subtitle = if t.status == TorrentStatus::ResolvingMetadata {
            "Resolving metadata...".to_string()
        } else {
            format!(
                "{} / {}  •  {}",
                format_bytes(t.stats.progress_bytes),
                format_bytes(t.stats.total_bytes.max(t.stats.progress_bytes)),
                t.status.label()
            )
        };
        card()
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
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme::TEXT))
                                    .truncate()
                                    .child(t.name.clone()),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_family(theme::FONT_MONO)
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(subtitle),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(can_play, |el| {
                                el.child(
                                    primary_button(format!("home.torrent.{}.play", t.id), "Play")
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            if let Some(fi) = play_file {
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
                            .when(can_pause, |el| {
                                el.child(
                                    button(format!("home.torrent.{}.pause", t.id), "Pause")
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.handle_command(
                                                Command::PauseDownload {
                                                    torrent_id: id_pause.clone(),
                                                },
                                                cx,
                                            );
                                        })),
                                )
                            })
                            .when(can_resume, |el| {
                                el.child(
                                    button(format!("home.torrent.{}.resume", t.id), "Resume")
                                        .on_click(cx.listener(move |view, _, _, cx| {
                                            view.handle_command(
                                                Command::ResumeDownload {
                                                    torrent_id: id_resume.clone(),
                                                },
                                                cx,
                                            );
                                        })),
                                )
                            })
                            .child(
                                ghost_button(format!("home.torrent.{}.details", t.id), "Details")
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.coordinator.select_torrent(id_details.clone());
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(progress_bar(fraction))
            .when_some(t.error.clone(), |el, err| {
                el.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::DANGER_TEXT))
                        .child(err),
                )
            })
            .into_any_element()
    }
}

fn horizontal_shelf(id: &'static str, cards: Vec<AnyElement>) -> AnyElement {
    div()
        .id(id)
        .flex()
        .flex_row()
        .flex_nowrap()
        .items_start()
        .gap_4()
        .w_full()
        .pb_1()
        .overflow_x_scroll()
        .children(cards.into_iter().map(|card| div().flex_none().child(card)))
        .into_any_element()
}
