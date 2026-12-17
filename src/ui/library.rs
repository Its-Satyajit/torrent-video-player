use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{TorrentStatus, format_bytes};
use crate::library::models::LibraryEntry;
use crate::ui::theme;
use crate::ui::widgets::{button, card, media_card, primary_button};
use gpui::{AnyElement, Context, FontWeight, Window, div, prelude::*, rgb};

impl AppView {
    pub(crate) fn render_library(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entries = self.coordinator.library_entries();
        let local_entries = self.coordinator.local_entries();

        let mut root = div()
            .id("library.screen")
            .role(gpui::Role::Group)
            .aria_label("Library")
            .accessibility_id("library.screen")
            .debug_selector(|| "library.screen".to_string())
            .size_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_2xl()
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

        // Torrent library
        let torrent_cards: Vec<AnyElement> = entries
            .iter()
            .map(|entry| self.render_torrent_card(entry, cx))
            .collect();
        let mut torrent_section = div().flex().flex_col().gap_3().child(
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
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_4()
                    .children(torrent_cards),
            );
        }
        root = root.child(torrent_section);

        // Local files
        let local_cards: Vec<AnyElement> = local_entries
            .iter()
            .map(|entry| self.render_local_card(entry, cx))
            .collect();
        let mut local_section = div().flex().flex_col().gap_3().child(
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
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_4()
                    .children(local_cards),
            );
        }
        root = root.child(local_section);

        root.into_any_element()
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
