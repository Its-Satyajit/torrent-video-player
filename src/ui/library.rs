use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{format_bytes, format_date, format_time, TorrentStatus};
use crate::ui::widgets::{button, card, primary_button, progress_bar};
use gpui::{AnyElement, Context, FontWeight, ObjectFit, Window, div, img, prelude::*, px, rgb};

impl AppView {
    pub(crate) fn render_library(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self.coordinator.state().clone();
        let history = state.history.clone();
        let entries = self.coordinator.library_entries();
        let local_entries = self.coordinator.local_entries();

        let mut root = div()
            .id("library-screen")
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Library"),
            );

        // Continue watching
        let mut history_card = card().child(div().text_lg().child("Continue watching"));
        if history.is_empty() {
            history_card = history_card
                .child(div().text_sm().text_color(rgb(0x9ca3af)).child("Nothing played yet."));
        }
        for entry in history {
            let entry_click = entry.clone();
            let progress = if entry.duration > 0.0 {
                (entry.position / entry.duration).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            history_card = history_card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(0x111113))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap_1()
                            .child(div().child(entry.title.clone()))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x9ca3af))
                                    .child(format!(
                                        "{} / {}  •  Last played {}",
                                        format_time(entry.position),
                                        format_time(entry.duration),
                                        format_date(entry.last_played_at)
                                    )),
                            )
                            .child(progress_bar(progress)),
                    )
                    .child(
                        primary_button(format!("library-continue-{}", entry.id), "Continue").on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.coordinator.continue_history(&entry_click);
                                cx.notify();
                            }),
                        ),
                    ),
            );
        }
        root = root.child(history_card);

        // Torrent library
        let mut torrents_card = card().child(div().text_lg().child("Torrent library"));
        if entries.is_empty() {
            torrents_card = torrents_card
                .child(div().text_sm().text_color(rgb(0x9ca3af)).child("No torrents in the library."));
        }
        for entry in entries {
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
            torrents_card = torrents_card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(0x111113))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .flex_1()
                            .when(thumbnail.is_some(), |el| {
                                let thumb = thumbnail.clone().unwrap();
                                el.child(
                                    img(thumb)
                                        .w(px(96.0))
                                        .h(px(54.0))
                                        .rounded_md()
                                        .object_fit(ObjectFit::Cover),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .child(div().child(entry.name.clone()))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(0x9ca3af))
                                            .child(format!(
                                                "{}  •  {}  •  {}  •  ↓ {}/s  ↑ {}/s",
                                                entry.selected_filename.clone().unwrap_or_default(),
                                                entry.status.label(),
                                                format_bytes(entry.total_bytes),
                                                format_bytes(entry.download_bps),
                                                format_bytes(entry.upload_bps),
                                            )),
                                    )
                                    .child(progress_bar(entry.progress_fraction)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                button(format!("library-details-{}", entry.id.clone()), "Details").on_click(
                                    cx.listener(move |view, _, _, cx| {
                                        view.coordinator.select_torrent(id_details.clone());
                                        cx.notify();
                                    }),
                                ),
                            )
                            .when(playable, |el| {
                                el.child(
                                    primary_button(format!("library-play-{}", entry.id.clone()), "Play")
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
                            .when(can_pause, |el| {
                                el.child(
                                    button(format!("library-pause-{}", entry.id.clone()), "Pause")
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
                                    button(format!("library-resume-{}", entry.id.clone()), "Resume")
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
                                button(format!("library-remove-{}", entry.id.clone()), "Remove")
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.handle_command(
                                            Command::RemoveTorrent {
                                                torrent_id: id_remove.clone(),
                                                delete_files: false,
                                            },
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            );
        }
        root = root.child(torrents_card);

        // Local files
        let mut local_card = card().child(div().text_lg().child("Local files"));
        if local_entries.is_empty() {
            local_card = local_card
                .child(div().text_sm().text_color(rgb(0x9ca3af)).child("No local files opened yet."));
        }
        for entry in local_entries {
            let path = entry.local_path.clone();
            let id = entry.id.clone();
            let thumbnail = entry
                .local_path
                .as_ref()
                .and_then(|p| self.coordinator.thumbnail_for_local(p));
            local_card = local_card.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(0x111113))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .when(thumbnail.is_some(), |el| {
                                let thumb = thumbnail.clone().unwrap();
                                el.child(
                                    img(thumb)
                                        .w(px(96.0))
                                        .h(px(54.0))
                                        .rounded_md()
                                        .object_fit(ObjectFit::Cover),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(div().child(entry.name.clone()))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(0x9ca3af))
                                            .child(entry.selected_filename.clone().unwrap_or_default()),
                                    ),
                            ),
                    )
                    .child(
                        primary_button(format!("library-local-play-{}", id), "Play").on_click(
                            cx.listener(move |view, _, _, cx| {
                                if let Some(path) = path.clone() {
                                    view.handle_command(
                                        Command::OpenLocalFile { path },
                                        cx,
                                    );
                                }
                            }),
                        ),
                    ),
            );
        }
        root = root.child(local_card);

        root.into_any_element()
    }
}
