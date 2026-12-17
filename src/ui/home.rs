use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{Screen, TorrentStatus, format_bytes, format_date, format_time};
use crate::ui::widgets::{button, card, primary_button, progress_bar};
use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, rgb};

use crate::ui::theme;
impl AppView {
    pub(crate) fn render_home(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self.coordinator.state().clone();
        let active_ids: Vec<String> = state
            .torrents
            .iter()
            .filter(|t| t.status != TorrentStatus::Completed)
            .map(|t| t.id.clone())
            .collect();
        let completed_ids: Vec<String> = state
            .torrents
            .iter()
            .filter(|t| t.status == TorrentStatus::Completed)
            .map(|t| t.id.clone())
            .collect();
        let history = state.history.clone();
        let download_dir = state.settings.download_dir.clone();

        let mut root = div()
            .id("home.screen")
            .role(gpui::Role::Group)
            .aria_label("Home")
            .accessibility_id("home.screen")
            .debug_selector(|| "home.screen".to_string())
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_4();

        // --- Add torrent ---
        root =
            root.child(
                card()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Add torrent"),
                    )
                    .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(
                        "Paste a magnet link, a .torrent file path, or an HTTP(S) .torrent URL.",
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_1().min_w_0().child(self.torrent_input.clone()))
                            .child(primary_button("home.add_torrent", "Add Torrent").on_click(
                                cx.listener(|view, _, _, cx| view.submit_torrent_input(cx)),
                            )),
                    ),
            );

        // --- Local file ---
        root = root.child(
            card()
                .child(div().text_lg().child("Open local video"))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .items_center()
                        .child(
                            primary_button("home.open_file_dialog", "Open File...")
                                .on_click(cx.listener(|view, _, _, cx| view.prompt_open_file(cx))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(self.local_path_input.clone()),
                        )
                        .child(
                            button("home.open_local_path", "Open Local")
                                .on_click(cx.listener(|view, _, _, cx| view.submit_local_path(cx))),
                        ),
                ),
        );

        // --- Download directory ---
        root = root.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .px_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(format!("Download directory: {}", download_dir.display())),
                )
                .child(
                    button("home.choose_dir", "Change...")
                        .on_click(cx.listener(|view, _, _, cx| view.prompt_download_dir(cx))),
                ),
        );

        // --- Active downloads ---
        let mut active_section = card().child(div().text_lg().child("Active downloads"));
        if active_ids.is_empty() {
            active_section = active_section.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("No active downloads."),
            );
        }
        for id in active_ids {
            let Some(t) = state.torrent(&id).cloned() else {
                continue;
            };
            let fraction = t.stats.progress_fraction();
            let id_for_click = t.id.clone();
            let id_for_pause = t.id.clone();
            let id_for_resume = t.id.clone();
            let can_pause = matches!(t.status, TorrentStatus::Downloading | TorrentStatus::Queued);
            let can_resume = matches!(
                t.status,
                TorrentStatus::Paused | TorrentStatus::Failed | TorrentStatus::AwaitingSelection
            );
            let row = div()
                .flex()
                .flex_col()
                .gap_1()
                .p_3()
                .rounded_md()
                .bg(rgb(theme::BG))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().font_weight(FontWeight::MEDIUM).child(t.name.clone()))
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(t.status.label()),
                        ),
                )
                .child(progress_bar(fraction))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_sm()
                        .font_family(theme::FONT_MONO)
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(format!(
                            "{} / {}  •  ↓ {}/s  ↑ {}/s  •  {} peers",
                            format_bytes(t.stats.progress_bytes),
                            format_bytes(t.stats.total_bytes.max(t.stats.progress_bytes)),
                            format_bytes(t.stats.download_bps),
                            format_bytes(t.stats.upload_bps),
                            t.stats.peers
                        ))
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    button(
                                        format!("home.torrent.{}.details", t.id.clone()),
                                        "Details",
                                    )
                                    .on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            view.coordinator.select_torrent(id_for_click.clone());
                                            cx.notify();
                                        },
                                    )),
                                )
                                .when(can_pause, |el| {
                                    el.child(
                                        button(
                                            format!("home.torrent.{}.pause", t.id.clone()),
                                            "Pause",
                                        )
                                        .on_click(
                                            cx.listener(move |view, _, _, cx| {
                                                view.handle_command(
                                                    Command::PauseDownload {
                                                        torrent_id: id_for_pause.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                                })
                                .when(can_resume, |el| {
                                    el.child(
                                        button(
                                            format!("home.torrent.{}.resume", t.id.clone()),
                                            "Resume",
                                        )
                                        .on_click(
                                            cx.listener(move |view, _, _, cx| {
                                                view.handle_command(
                                                    Command::ResumeDownload {
                                                        torrent_id: id_for_resume.clone(),
                                                    },
                                                    cx,
                                                );
                                            }),
                                        ),
                                    )
                                }),
                        ),
                )
                .when_some(t.error.clone(), |el, err| {
                    el.child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::DANGER_TEXT))
                            .child(err),
                    )
                });
            active_section = active_section.child(row);
        }
        root = root.child(active_section);

        // --- Completed downloads ---
        let mut completed_section = card().child(div().text_lg().child("Completed downloads"));
        if completed_ids.is_empty() {
            completed_section = completed_section.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("No completed downloads."),
            );
        }
        for id in completed_ids {
            let Some(t) = state.torrent(&id).cloned() else {
                continue;
            };
            let id_for_details = t.id.clone();
            let id_for_play = t.id.clone();
            let play_file = t.selected_file;
            let selected_name = t
                .selected_file_entry()
                .map(|f| f.relative_path.clone())
                .unwrap_or_default();
            let row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .p_3()
                .rounded_md()
                .bg(rgb(theme::BG))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().child(t.name.clone()))
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::FONT_MONO)
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(format!(
                                    "{}  •  {}",
                                    selected_name,
                                    format_bytes(t.stats.total_bytes)
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            button(
                                format!("home.completed.{}.details", t.id.clone()),
                                "Details",
                            )
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.coordinator.select_torrent(id_for_details.clone());
                                    cx.notify();
                                },
                            )),
                        )
                        .when(play_file.is_some(), |el| {
                            el.child(
                                primary_button(
                                    format!("home.completed.{}.play", t.id.clone()),
                                    "Play",
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        if let Some(fi) = play_file {
                                            view.handle_command(
                                                Command::PlayTorrent {
                                                    torrent_id: id_for_play.clone(),
                                                    file_index: fi,
                                                },
                                                cx,
                                            );
                                        }
                                    },
                                )),
                            )
                        }),
                );
            completed_section = completed_section.child(row);
        }
        root = root.child(completed_section);

        // --- Recently played ---
        let mut recent = card().child(div().text_lg().child("Recently played"));
        if history.is_empty() {
            recent = recent.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("Nothing played yet."),
            );
        }
        for entry in history.into_iter().take(5) {
            let entry_for_click = entry.clone();
            let row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .p_3()
                .rounded_md()
                .bg(rgb(theme::BG))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().child(entry.title.clone()))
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
                        ),
                )
                .child(
                    primary_button(format!("home.history.{}.continue", entry.id), "Continue")
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.coordinator.continue_history(&entry_for_click);
                            cx.notify();
                        })),
                );
            recent = recent.child(row);
        }
        root = root.child(recent);

        root = root.child(
            div()
                .flex()
                .gap_2()
                .child(
                    button("home.go_downloads", "Open Downloads").on_click(cx.listener(
                        |view, _, _, cx| {
                            view.coordinator.navigate(Screen::Downloads);
                            cx.notify();
                        },
                    )),
                )
                .child(
                    button("home.go_library", "Open Library").on_click(cx.listener(
                        |view, _, _, cx| {
                            view.coordinator.navigate(Screen::Library);
                            cx.notify();
                        },
                    )),
                ),
        );

        root.into_any_element()
    }
}
