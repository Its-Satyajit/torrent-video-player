use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{TorrentStatus, format_bytes, format_time};
use crate::torrent::files::flatten_file_tree;
use crate::ui::widgets::{button, card, danger_button, primary_button, progress_bar};
use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, px, rgb};

use crate::ui::theme;
impl AppView {
    pub(crate) fn render_torrent_details(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self.coordinator.state().clone();
        let Some(view) = state.selected_torrent_view().cloned() else {
            return div()
                .id("details.screen")
                .role(gpui::Role::Group)
                .aria_label("Torrent details")
                .accessibility_id("details.screen")
                .debug_selector(|| "details.screen".to_string())
                .size_full()
                .p_6()
                .flex()
                .flex_col()
                .gap_3()
                .child(div().text_xl().child("No torrent selected"))
                .child(button("details.home", "Go to Home").on_click(cx.listener(
                    |view, _, _, cx| {
                        view.coordinator.navigate(crate::core::state::Screen::Home);
                        cx.notify();
                    },
                )))
                .into_any_element();
        };

        let mut root = div()
            .id("details.screen")
            .role(gpui::Role::Group)
            .aria_label("Torrent details")
            .accessibility_id("details.screen")
            .debug_selector(|| "details.screen".to_string())
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_4();

        let total_size = if view.stats.total_bytes > 0 {
            view.stats.total_bytes
        } else {
            view.files.iter().map(|f| f.size).sum()
        };
        let info_card = card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(view.name.clone()),
                    )
                    .child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(theme::ELEVATED))
                            .text_sm()
                            .child(view.status.label()),
                    ),
            )
            .child(
                div()
                    .text_sm()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(format!(
                        "Info hash: {}",
                        if view.info_hash.is_empty() {
                            "pending metadata"
                        } else {
                            &view.info_hash
                        }
                    )),
            )
            .child(
                div()
                    .text_sm()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(format!(
                        "Total size: {}  •  Files: {}  •  Directory: {}",
                        format_bytes(total_size),
                        view.files.len(),
                        view.download_dir.display()
                    )),
            );
        root = root.child(info_card);

        if view.status == TorrentStatus::ResolvingMetadata {
            root = root.child(
                card()
                    .child(div().child("Resolving torrent metadata..."))
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child("Magnet metadata resolution can take a little while."),
                    ),
            );
        }
        if let Some(error) = &view.error {
            root = root.child(
                card().border_color(rgb(theme::DANGER_BG)).child(
                    div()
                        .text_color(rgb(theme::DANGER_TEXT))
                        .child(error.clone()),
                ),
            );
        }

        // Progress / stats card
        let stats_card = card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_lg()
                            .child(format!("Download {}", view.stats.engine_state)),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_family(theme::FONT_MONO)
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(format!(
                                "{} / {}",
                                format_bytes(view.stats.progress_bytes),
                                format_bytes(view.stats.total_bytes.max(view.stats.progress_bytes))
                            )),
                    ),
            )
            .child(progress_bar(view.stats.progress_fraction()))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .text_sm()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(format!("Down: {}/s", format_bytes(view.stats.download_bps)))
                    .child(format!("Up: {}/s", format_bytes(view.stats.upload_bps)))
                    .child(format!("Peers: {}", view.stats.peers)),
            );
        root = root.child(stats_card);
        root = root.child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(
            "Peer connections are direct: your IP address is visible to peers you connect to.",
        ));

        // Actions
        let id = view.id.clone();
        let id_start = view.id.clone();
        let id_pause = view.id.clone();
        let id_resume = view.id.clone();
        let id_play = view.id.clone();
        let id_retry = view.id.clone();
        let id_rm_keep = view.id.clone();
        let id_rm_delete = view.id.clone();
        let can_start =
            view.has_selected_files() && matches!(view.status, TorrentStatus::AwaitingSelection);
        let can_pause = matches!(
            view.status,
            TorrentStatus::Downloading | TorrentStatus::Queued
        );
        let can_resume = matches!(
            view.status,
            TorrentStatus::Paused | TorrentStatus::Failed | TorrentStatus::AwaitingSelection
        ) && view.has_selected_files();
        let can_play = view.selected_file.is_some()
            && !matches!(
                view.status,
                TorrentStatus::ResolvingMetadata | TorrentStatus::Failed
            );
        let can_retry = view.status == TorrentStatus::Failed;

        root =
            root.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .when(can_start, |el| {
                        el.child(
                            primary_button("details.start".to_string(), "Start Download").on_click(
                                cx.listener(move |view, _, _, cx| {
                                    view.handle_command(
                                        Command::StartDownload {
                                            torrent_id: id_start.clone(),
                                        },
                                        cx,
                                    );
                                }),
                            ),
                        )
                    })
                    .when(can_pause, |el| {
                        el.child(button("details.pause".to_string(), "Pause").on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.handle_command(
                                    Command::PauseDownload {
                                        torrent_id: id_pause.clone(),
                                    },
                                    cx,
                                );
                            }),
                        ))
                    })
                    .when(can_resume, |el| {
                        el.child(button("details.resume".to_string(), "Resume").on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.handle_command(
                                    Command::ResumeDownload {
                                        torrent_id: id_resume.clone(),
                                    },
                                    cx,
                                );
                            }),
                        ))
                    })
                    .when(can_play, |el| {
                        let file_index = view.selected_file.unwrap_or(0);
                        el.child(primary_button("details.play".to_string(), "Play").on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.handle_command(
                                    Command::PlayTorrent {
                                        torrent_id: id_play.clone(),
                                        file_index,
                                    },
                                    cx,
                                );
                            }),
                        ))
                    })
                    .when(can_retry, |el| {
                        el.child(button("details.retry".to_string(), "Retry").on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.handle_command(
                                    Command::RetryTorrent {
                                        torrent_id: id_retry.clone(),
                                    },
                                    cx,
                                );
                            }),
                        ))
                    })
                    .child(
                        button("details.remove_keep".to_string(), "Remove (keep files)").on_click(
                            cx.listener(move |view, _, _, cx| {
                                view.handle_command(
                                    Command::RemoveTorrent {
                                        torrent_id: id_rm_keep.clone(),
                                        delete_files: false,
                                    },
                                    cx,
                                );
                            }),
                        ),
                    )
                    .child(
                        danger_button("details.remove_delete".to_string(), "Remove + Delete files")
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.handle_command(
                                    Command::RemoveTorrent {
                                        torrent_id: id_rm_delete.clone(),
                                        delete_files: true,
                                    },
                                    cx,
                                );
                            })),
                    ),
            );

        // File listing
        let selected_indices = view.selected_file_indices();
        let has_videos = view.files.iter().any(|f| f.is_video);
        let id_select_all = id.clone();
        let id_deselect_all = id.clone();
        let mut files_card = card()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_lg().child("Files"))
                    .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(
                        "Select one or more video files to download; Play any selected video",
                    )),
            )
            .when(has_videos, |el| {
                el.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            button("details.select_all_videos", "Select all videos").on_click(
                                cx.listener(move |view, _, _, cx| {
                                    view.handle_command(
                                        Command::SelectAllVideos {
                                            torrent_id: id_select_all.clone(),
                                        },
                                        cx,
                                    );
                                }),
                            ),
                        )
                        .child(
                            button("details.deselect_all_videos", "Deselect all").on_click(
                                cx.listener(move |view, _, _, cx| {
                                    view.handle_command(
                                        Command::DeselectAllVideos {
                                            torrent_id: id_deselect_all.clone(),
                                        },
                                        cx,
                                    );
                                }),
                            ),
                        ),
                )
            });
        if view.files.is_empty() {
            files_card = files_card.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("No files available yet."),
            );
        }
        for row in flatten_file_tree(&view.files) {
            let indent = px(16.0 * row.depth as f32);
            if row.is_folder {
                files_card = files_card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .ml(indent)
                        .px_2()
                        .py_1()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme::TEXT))
                                .child(row.label.clone()),
                        ),
                );
                continue;
            }
            let Some(file_index) = row.file_index else {
                continue;
            };
            let selected = selected_indices.contains(&file_index);
            let is_primary = view.selected_file == Some(file_index);
            let can_play_file = selected
                && row.is_video
                && !matches!(
                    view.status,
                    TorrentStatus::ResolvingMetadata | TorrentStatus::Failed
                );
            let torrent_id = id.clone();
            let torrent_id_play = id.clone();
            let row_id = format!("details.file.{file_index}.row");
            let mut item = div()
                .id(row_id.clone())
                .role(gpui::Role::ListItem)
                .aria_label(row.label.clone())
                .aria_selected(selected)
                .accessibility_id(row_id)
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .ml(indent)
                .p_3()
                .rounded_md()
                .bg(if selected {
                    rgb(theme::SELECTED_BG)
                } else {
                    rgb(theme::BG)
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().child(row.label.clone()))
                                .when(row.is_video, |el| {
                                    el.child(
                                        div()
                                            .px_2()
                                            .rounded_sm()
                                            .bg(rgb(theme::ACCENT))
                                            .text_color(rgb(theme::INK))
                                            .text_sm()
                                            .child("VIDEO"),
                                    )
                                })
                                .when(selected, |el| {
                                    el.child(
                                        div()
                                            .px_2()
                                            .rounded_sm()
                                            .bg(rgb(theme::SUCCESS_BG))
                                            .text_sm()
                                            .child("SELECTED"),
                                    )
                                })
                                .when(is_primary, |el| {
                                    el.child(
                                        div()
                                            .px_2()
                                            .rounded_sm()
                                            .bg(rgb(theme::ACCENT))
                                            .text_color(rgb(theme::INK))
                                            .text_sm()
                                            .child("PRIMARY"),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(format_bytes(row.size)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(can_play_file, |el| {
                            el.child(
                                primary_button(format!("details.file.{}.play", file_index), "Play")
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.handle_command(
                                            Command::PlayTorrent {
                                                torrent_id: torrent_id_play.clone(),
                                                file_index,
                                            },
                                            cx,
                                        );
                                    })),
                            )
                        })
                        .child(
                            button(
                                format!("details.file.{}.select", file_index),
                                if selected { "Deselect" } else { "Select" },
                            )
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.handle_command(
                                        Command::ToggleFileSelection {
                                            torrent_id: torrent_id.clone(),
                                            file_index,
                                        },
                                        cx,
                                    );
                                },
                            )),
                        ),
                );
            if selected {
                item = item.border_1().border_color(rgb(theme::ACCENT));
            }
            files_card = files_card.child(item);
        }
        root = root.child(files_card);

        // Selected files summary
        let selected_files: Vec<&_> = view
            .files
            .iter()
            .filter(|f| selected_indices.contains(&f.file_index))
            .collect();
        if !selected_files.is_empty() {
            let total_selected: u64 = selected_files.iter().map(|f| f.size).sum();
            let mut summary = card()
                .child(
                    div()
                        .text_lg()
                        .child(format!("Selected videos ({})", selected_files.len())),
                )
                .child(
                    div()
                        .text_sm()
                        .font_family(theme::FONT_MONO)
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(format!("Total size: {}", format_bytes(total_selected))),
                );
            for file in selected_files.iter().take(5) {
                summary = summary.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().text_sm().child(file.relative_path.clone()))
                        .when(view.selected_file == Some(file.file_index), |el| {
                            el.child(
                                div()
                                    .px_2()
                                    .rounded_sm()
                                    .bg(rgb(theme::ACCENT))
                                    .text_color(rgb(theme::INK))
                                    .text_xs()
                                    .child("PRIMARY"),
                            )
                        }),
                );
            }
            if selected_files.len() > 5 {
                summary = summary.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_MUTED))
                        .child(format!("+{} more selected", selected_files.len() - 5)),
                );
            }
            summary = summary.child(
                div()
                    .text_sm()
                    .font_family(theme::FONT_MONO)
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child(format!(
                        "Playback: {} / {}",
                        format_time(state.player.position),
                        format_time(state.player.duration)
                    )),
            );
            root = root.child(summary);
        }

        root.into_any_element()
    }
}
