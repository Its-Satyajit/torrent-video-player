use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{TorrentStatus, format_bytes};
use crate::ui::theme;
use crate::ui::widgets::{
    button, card, chip, danger_button, empty_state, ghost_button, primary_button, progress_bar,
};
use gpui::{AnyElement, Context, FontWeight, ObjectFit, Window, div, img, prelude::*, px, rgb};

impl AppView {
    pub(crate) fn render_downloads(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self.coordinator.state().clone();
        let torrents = state.torrents.clone();
        let mut root =
            div()
                .id("downloads.screen")
                .role(gpui::Role::Group)
                .aria_label("Downloads")
                .accessibility_id("downloads.screen")
                .debug_selector(|| "downloads.screen".to_string())
                .size_full()
                .overflow_y_scroll()
                .p_6()
                .flex()
                .flex_col()
                .gap_5()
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
                                .child("Downloads"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .gap_2()
                                .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(
                                    format!(
                                        "{} torrents  •  up to {} downloading at once",
                                        torrents.len(),
                                        state.settings.max_concurrent_downloads
                                    ),
                                ))
                                .when(!torrents.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                chip(
                                                    "downloads.density.comfortable",
                                                    "Comfortable",
                                                    !self.downloads_compact,
                                                )
                                                .on_click(cx.listener(|view, _, _, cx| {
                                                    view.downloads_compact = false;
                                                    cx.notify();
                                                })),
                                            )
                                            .child(
                                                chip(
                                                    "downloads.density.compact",
                                                    "Compact",
                                                    self.downloads_compact,
                                                )
                                                .on_click(cx.listener(|view, _, _, cx| {
                                                    view.downloads_compact = true;
                                                    cx.notify();
                                                })),
                                            ),
                                    )
                                }),
                        ),
                );
        if torrents.is_empty() {
            // Centre the empty state in the space the list would occupy instead
            // of leaving it pinned under the header.
            root = root.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(empty_state(
                        "downloads.empty",
                        "Nothing downloading",
                        "Add a video and it will appear here while it downloads or prepares for playback.",
                        Some(
                            primary_button("downloads.empty_add_video", "Add Video")
                                .on_click(cx.listener(|view, _, window, cx| {
                                    view.open_add_video(window, cx);
                                }))
                                .into_any_element(),
                        ),
                    )),
            );
            return root.into_any_element();
        }
        for t in torrents {
            let id_details = t.id.clone();
            let id_pause = t.id.clone();
            let id_resume = t.id.clone();
            let id_remove = t.id.clone();
            let id_delete = t.id.clone();
            let id_play = t.id.clone();
            let id_priority = t.id.clone();
            let id_advanced = t.id.clone();
            let priority = t.priority;
            let play_file = t.selected_file;
            let selected_indices = t.selected_file_indices();
            let selected_count = selected_indices.len();
            let can_pause = matches!(t.status, TorrentStatus::Downloading | TorrentStatus::Queued);
            let can_resume = matches!(
                t.status,
                TorrentStatus::Paused | TorrentStatus::Failed | TorrentStatus::AwaitingSelection
            ) && selected_count > 0;
            let can_play = t.selected_file.is_some()
                && !matches!(
                    t.status,
                    TorrentStatus::ResolvingMetadata | TorrentStatus::Failed
                );
            let selected_name = if selected_count > 1 {
                format!("{selected_count} files selected")
            } else {
                t.selected_file_entry()
                    .map(|f| f.relative_path.clone())
                    .unwrap_or_else(|| "No file selected".to_string())
            };
            let thumbnail = t
                .selected_file
                .and_then(|fi| self.coordinator.thumbnail_for_torrent(&t.info_hash, fi));
            let advanced = self.downloads_advanced.contains(&t.id);
            let subtitle = if t.status == TorrentStatus::ResolvingMetadata {
                "Resolving metadata...".to_string()
            } else {
                format!(
                    "{}  •  {} / {}",
                    selected_name,
                    format_bytes(t.stats.progress_bytes),
                    format_bytes(t.stats.total_bytes.max(t.stats.progress_bytes))
                )
            };
            let compact = self.downloads_compact;
            let mut item = card()
                .when(compact, |el| el.p_3().gap_2())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .min_w_0()
                                .when(!compact && thumbnail.is_some(), |el| {
                                    let thumb = thumbnail.clone().unwrap();
                                    el.child(
                                        img(thumb)
                                            .w(px(120.0))
                                            .h(px(68.0))
                                            .rounded(px(theme::RADIUS_MD))
                                            .object_fit(ObjectFit::Cover),
                                    )
                                })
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
                                        .when(!compact, |el| {
                                            el.child(
                                                div()
                                                    .text_sm()
                                                    .text_color(rgb(theme::TEXT_MUTED))
                                                    .truncate()
                                                    .child(subtitle),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .px_2()
                                .py_1()
                                .rounded(px(theme::RADIUS_SM))
                                .bg(rgb(theme::ELEVATED))
                                .text_sm()
                                .text_color(rgb(theme::TEXT))
                                .child(t.status.label()),
                        ),
                )
                .child(progress_bar(t.stats.progress_fraction()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::FONT_MONO)
                                .text_color(rgb(theme::TEXT_MUTED))
                                .child(format!("↓ {}/s", format_bytes(t.stats.download_bps))),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .when(can_play, |el| {
                                    el.child(
                                        primary_button(
                                            format!("downloads.torrent.{}.play", t.id.clone()),
                                            "Play",
                                        )
                                        .on_click(
                                            cx.listener(move |view, _, _, cx| {
                                                if let Some(fi) = play_file {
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
                                        button(
                                            format!("downloads.torrent.{}.pause", t.id.clone()),
                                            "Pause",
                                        )
                                        .on_click(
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
                                        button(
                                            format!("downloads.torrent.{}.resume", t.id.clone()),
                                            "Resume",
                                        )
                                        .on_click(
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
                                    ghost_button(
                                        format!("downloads.torrent.{}.details", t.id.clone()),
                                        "Details",
                                    )
                                    .on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            view.coordinator.select_torrent(id_details.clone());
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    ghost_button(
                                        format!("downloads.torrent.{}.advanced", t.id.clone()),
                                        if advanced { "Hide options" } else { "More" },
                                    )
                                    .on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            if !view.downloads_advanced.remove(&id_advanced) {
                                                view.downloads_advanced.insert(id_advanced.clone());
                                            }
                                            cx.notify();
                                        },
                                    )),
                                ),
                        ),
                );
            if advanced {
                item = item
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::FONT_MONO)
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(format!(
                                "{}  •  ↑ {}/s  •  ↑ {}  •  {} peers",
                                t.stats.engine_state,
                                format_bytes(t.stats.upload_bps),
                                format_bytes(t.stats.progress_bytes),
                                t.stats.peers
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                button(
                                    format!("downloads.torrent.{}.priority", t.id.clone()),
                                    if priority > 0 {
                                        "Normal priority"
                                    } else {
                                        "Prioritize"
                                    },
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.handle_command(
                                            Command::SetTorrentPriority {
                                                torrent_id: id_priority.clone(),
                                                priority: if priority > 0 { 0 } else { 1 },
                                            },
                                            cx,
                                        );
                                    },
                                )),
                            )
                            .child(
                                button(
                                    format!("downloads.torrent.{}.remove", t.id.clone()),
                                    "Remove",
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.handle_command(
                                            Command::RemoveTorrent {
                                                torrent_id: id_remove.clone(),
                                                delete_files: false,
                                            },
                                            cx,
                                        );
                                    },
                                )),
                            )
                            .child(
                                danger_button(
                                    format!("downloads.torrent.{}.delete", t.id.clone()),
                                    "Remove + delete files",
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.handle_command(
                                            Command::RemoveTorrent {
                                                torrent_id: id_delete.clone(),
                                                delete_files: true,
                                            },
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    );
            }
            if let Some(err) = &t.error {
                item = item.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::DANGER_TEXT))
                        .child(err.clone()),
                );
            }
            root = root.child(item);
        }
        root.into_any_element()
    }
}
