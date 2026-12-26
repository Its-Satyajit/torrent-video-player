//! Details dialogs: media item details (classification, subtitle association,
//! artwork selection), series episodes, and Discover result inspection details.

use crate::app::{AppView, DestructiveAction};
use crate::core::commands::Command;
use crate::core::state::ResultInspection;
use crate::media::classify::VideoCategory;
use crate::media::model::{MediaItem, SeasonGroup, SeriesGroup};
use crate::ui::components::MediaItemAction;
use crate::ui::theme;
use crate::ui::widgets::{
    button, button_with_icon, chip, danger_button_with_icon, icon_only_button,
    primary_button_with_icon, source_unavailable_label, tooltip_text,
};
use gpui::{
    Animation, AnimationExt, AnyElement, Context, FontWeight, div, img, prelude::*, px, relative,
    rgb, rgba,
};
use gpui_icons::LucideIcon;

fn cleaned_status_badge(id: String) -> AnyElement {
    let debug_id = id.clone();
    div()
        .id(id.clone())
        .role(gpui::Role::Status)
        .aria_label("Cleaned · re-download")
        .accessibility_id(id)
        .debug_selector(move || debug_id.clone())
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(theme::RADIUS_SM))
        .bg(rgba(theme::with_alpha(theme::bg(), 0xF2)))
        .border_1()
        .border_color(rgba(theme::subtle_border()))
        .text_size(px(theme::TYPE_CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(theme::accent()))
        .child("Cleaned · re-download")
        .into_any_element()
}

/// Shared overlay + dialog frame for every media dialog.
fn dialog_frame(
    id: &'static str,
    title: String,
    close: AnyElement,
    body: AnyElement,
) -> AnyElement {
    div()
        .id(format!("{id}.overlay"))
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .bg(rgba(theme::scrim()))
        .occlude()
        .child(
            div()
                .id(id)
                .key_context("Dialog")
                .role(gpui::Role::Dialog)
                .aria_label(title.clone())
                .aria_modal(true)
                .accessibility_id(id)
                .debug_selector(move || id.to_string())
                .occlude()
                .w_full()
                .max_w(px(720.0))
                .max_h(relative(0.86))
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .flex()
                .flex_col()
                .gap_4()
                .p_6()
                .rounded(px(theme::RADIUS_XL))
                .bg(rgb(theme::surface()))
                .border_1()
                .border_color(rgb(theme::elevated()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::text()))
                                .child(title),
                        )
                        .child(close),
                )
                .child(body)
                .with_animation(
                    format!("{id}.enter"),
                    Animation::new(std::time::Duration::from_millis(240))
                        .with_easing(gpui::ease_in_out),
                    move |el, delta| {
                        el.opacity(delta.clamp(0.0, 1.0))
                            .relative()
                            .top(px(10.0 * (1.0 - delta)))
                    },
                ),
        )
        .into_any_element()
}

fn placeholder_poster(width: f32, height: f32, text: &'static str) -> AnyElement {
    div()
        .w(px(width))
        .h(px(height))
        .rounded(px(theme::RADIUS_MD))
        .bg(rgb(theme::bg()))
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .text_color(rgb(theme::text_muted()))
        .child(text)
        .into_any_element()
}

impl AppView {
    /// Render whichever media details dialog is open, if any.
    pub(crate) fn render_media_details_overlay(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let search = self.coordinator.state().search.clone();
        if let Some(item_id) = search.details_item.clone() {
            return self.render_media_item_dialog(&item_id, cx);
        }
        if let Some(key) = search.details_series_key.clone() {
            return self.render_series_dialog(&key, cx);
        }
        if let Some(key) = search.details_key.clone() {
            return self.render_search_details_dialog(&key, cx);
        }
        None
    }

    /// Streaming availability offers for the open item. Distinct capability:
    /// links out to legal services, never a playback source.
    fn render_availability_section(
        &self,
        item: &MediaItem,
        state: &crate::core::state::AvailabilityState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use crate::core::state::AvailabilityState;
        let matching_item = match state {
            AvailabilityState::Loading { item_id, .. }
            | AvailabilityState::Loaded { item_id, .. }
            | AvailabilityState::Failed { item_id, .. } => item_id == &item.id,
            AvailabilityState::Idle => false,
        };
        let mut section = div()
            .id("media_details.availability")
            .role(gpui::Role::Group)
            .aria_label("Streaming availability")
            .accessibility_id("media_details.availability")
            .debug_selector(|| "media_details.availability".to_string())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::text()))
                    .child("Where to watch"),
            );
        if !matching_item {
            section = section.child(div().text_xs().text_color(rgb(theme::text_muted())).child(
                "Availability is loaded when the details dialog opens for a TMDB-matched title.",
            ));
        } else {
            match state {
                AvailabilityState::Loading { region, .. } => {
                    section = section.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(format!("Checking streaming availability ({region})…")),
                    );
                }
                AvailabilityState::Failed { region, .. } => {
                    section =
                        section.child(div().text_xs().text_color(rgb(theme::text_muted())).child(
                            format!("Streaming availability is unavailable right now ({region})."),
                        ));
                }
                AvailabilityState::Loaded { region, info, .. } => match info {
                    Some(info) if info.offers.is_empty() => {
                        section = section.child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::text_muted()))
                                .child(format!("No streaming offers listed for {}.", info.region)),
                        );
                    }
                    Some(info) => {
                        let mut offer_lines = Vec::new();
                        for offer_type in [
                            crate::media::availability::OfferType::Stream,
                            crate::media::availability::OfferType::Free,
                            crate::media::availability::OfferType::Ads,
                            crate::media::availability::OfferType::Rent,
                            crate::media::availability::OfferType::Buy,
                        ] {
                            let names: Vec<&str> = info
                                .offers
                                .iter()
                                .filter(|offer| offer.offer_type == offer_type)
                                .map(|offer| offer.provider_name.as_str())
                                .collect();
                            if names.is_empty() {
                                continue;
                            }
                            offer_lines.push(format!(
                                "{}: {}",
                                offer_type.label(),
                                names.join(", ")
                            ));
                        }
                        let summary = offer_lines.join(" · ");
                        let mut offers = div()
                            .id("media_details.availability.offers")
                            .role(gpui::Role::Status)
                            .aria_label(format!("Streaming offers in {} - {summary}", info.region))
                            .accessibility_id("media_details.availability.offers")
                            .debug_selector(|| "media_details.availability.offers".to_string())
                            .flex()
                            .flex_col()
                            .gap(px(1.0));
                        for line in offer_lines {
                            offers = offers
                                .child(div().text_xs().text_color(rgb(theme::text())).child(line));
                        }
                        section = section.child(offers);
                    }
                    None => {
                        section = section.child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::text_muted()))
                                .child(format!("No streaming availability data for {}.", region)),
                        );
                    }
                },
                AvailabilityState::Idle => {}
            }
            if let AvailabilityState::Loaded {
                info: Some(info), ..
            } = state
                && let Some(link) = info.link.clone()
            {
                section = section.child(
                    button_with_icon(
                        "media_details.availability.link",
                        "Open watch page on TMDB",
                        LucideIcon::ExternalLink,
                    )
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if let Err(error) = crate::ui::search::open_in_browser(&link) {
                            view.coordinator.report_error(error);
                        }
                        cx.notify();
                    })),
                );
            }
        }
        section
            .child(
                div()
                    .id("media_details.availability.attribution")
                    .role(gpui::Role::Status)
                    .aria_label(crate::media::availability::ATTRIBUTION)
                    .accessibility_id("media_details.availability.attribution")
                    .debug_selector(|| "media_details.availability.attribution".to_string())
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child(crate::media::availability::ATTRIBUTION),
            )
            .into_any_element()
    }

    fn render_media_item_dialog(
        &mut self,
        item_id: &str,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let item: MediaItem = self.coordinator.media_item(item_id)?.clone();
        let show_adult = self.coordinator.state().settings.show_adult_content;
        let action = self.media_item_action(&item);
        let cleaned = self.media_item_cleaned(&item);
        let enrichment_pending = self.coordinator.metadata_enrichment_in_flight(&item.id);

        // --- Header summary ---------------------------------------------------
        let poster_preview: AnyElement = match item.poster() {
            Some(path) if std::path::Path::new(path).is_file() => {
                img(std::path::PathBuf::from(path))
                    .w(px(120.0))
                    .h(px(180.0))
                    .rounded(px(theme::RADIUS_MD))
                    .object_fit(gpui::ObjectFit::Cover)
                    .into_any_element()
            }
            _ => placeholder_poster(120.0, 180.0, "Artwork unavailable"),
        };
        let mut summary_parts: Vec<String> = vec![item.category.label().to_string()];
        if item.is_uncertain() {
            summary_parts.push("uncertain classification".to_string());
        }
        if item.user_corrected {
            summary_parts.push("corrected by you".to_string());
        }
        summary_parts.push(item.format.label().to_string());
        if let Some(year) = item.year {
            summary_parts.push(year.to_string());
        }
        if let Some(resolution) = &item.resolution {
            summary_parts.push(resolution.clone());
        }
        if let Some(label) = item.episode_label() {
            summary_parts.push(label);
        }
        summary_parts.push(format!(
            "confidence {:.0}%",
            (item.confidence * 100.0).round()
        ));
        let header = div().flex().gap_4().child(poster_preview).child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .child(summary_parts.join(" · ")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .child(format!(
                            "{}  •  {}",
                            item.video.relative_path,
                            crate::core::state::format_bytes(item.video.size)
                        )),
                )
                .when(cleaned, |el| {
                    el.child(cleaned_status_badge(
                        "media_details.cleaned_badge".to_string(),
                    ))
                })
                .when_some(item.overview.clone(), |el, overview| {
                    el.child(div().text_sm().text_color(rgb(theme::text())).child(overview))
                })
                .when_some(item.metadata_provenance.clone(), |el, provenance| {
                    let matched = provenance
                        .matched_title
                        .clone()
                        .unwrap_or_else(|| item.title.clone());
                    let field = provenance
                        .matched_title_field
                        .clone()
                        .unwrap_or_else(|| "title".to_string());
                    let supplied = if provenance.supplied_fields.is_empty() {
                        "none (user corrected)".to_string()
                    } else {
                        provenance.supplied_fields.join(", ")
                    };
                    let provenance_text = format!(
                        "Matched via {} · \"{matched}\" ({field}) · confidence {:.0}% · supplied: {supplied}",
                        provenance.provider,
                        provenance.confidence * 100.0
                    );
                    el.child(
                        div()
                            .id("media_details.provenance")
                            .role(gpui::Role::Status)
                            .aria_label(format!("Match provenance - {provenance_text}"))
                            .accessibility_id("media_details.provenance")
                            .debug_selector(|| "media_details.provenance".to_string())
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(provenance_text),
                    )
                })
                .when(enrichment_pending, |el| {
                    el.child(
                        div()
                            .id("media_details.metadata_progress")
                            .role(gpui::Role::Status)
                            .aria_label("Looking up metadata")
                            .accessibility_id("media_details.metadata_progress")
                            .debug_selector(|| "media_details.metadata_progress".to_string())
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(
                                crate::ui::animation::spinner::spinner(
                                    "media_details.metadata_progress.spinner",
                                    12.0,
                                    rgb(theme::accent_soft()),
                                ),
                            )
                            .child("Looking up metadata…"),
                    )
                }),
        );
        let mut body = div().flex().flex_col().gap_4().child(header);

        // --- Streaming availability (separate capability; links only) ---------
        let availability_enabled = self
            .coordinator
            .state()
            .settings
            .streaming_availability_enabled;
        let availability_state = self.coordinator.state().search.availability.clone();
        let tmdb_matched = item.external_provider.as_deref() == Some("tmdb")
            || item
                .metadata_provenance
                .as_ref()
                .is_some_and(|provenance| provenance.provider == "tmdb");
        if availability_enabled && tmdb_matched {
            body = body.child(self.render_availability_section(&item, &availability_state, cx));
        }

        // --- Category correction ---------------------------------------------
        let mut categories: Vec<VideoCategory> = vec![
            VideoCategory::Movie,
            VideoCategory::TvShow,
            VideoCategory::Anime,
            VideoCategory::MusicVideo,
            VideoCategory::Concert,
            VideoCategory::Sports,
            VideoCategory::Documentary,
            VideoCategory::Educational,
        ];
        if show_adult {
            categories.push(VideoCategory::Adult);
        }
        categories.push(VideoCategory::Other);
        categories.push(VideoCategory::Unknown);
        let item_id_for_category = item.id.clone();
        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::text()))
                        .child("Category"),
                )
                .child(div().flex().flex_wrap().items_center().gap_2().children(
                    categories.into_iter().map(|category| {
                        let active = item.category == category;
                        let item_id = item_id_for_category.clone();
                        chip(
                            format!("media_details.category.{}", category.as_str()),
                            category.label(),
                            active,
                        )
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.coordinator.execute(Command::MediaSetCategory {
                                item_id: item_id.clone(),
                                category: category.as_str().to_string(),
                            });
                            cx.notify();
                        }))
                    }),
                )),
        );

        // --- Subtitles --------------------------------------------------------
        let item_id_subs = item.id.clone();
        let mut subtitle_rows: Vec<AnyElement> = Vec::new();
        for (index, subtitle) in item.subtitles.iter().enumerate() {
            let preferred = item.preferred_subtitle_id.as_deref() == Some(subtitle.id.as_str());
            let attached = subtitle.associated_video_index == Some(item.video.torrent_file_index);
            let state_text = if preferred {
                "Preferred for this item"
            } else if attached {
                "Attached to this video"
            } else if subtitle.user_assigned {
                "Detached by you"
            } else if subtitle.associated_video_index.is_some() || index == 0 {
                "Attached to this video"
            } else {
                "Not attached automatically"
            };
            let subtitle_id = subtitle.id.clone();
            let subtitle_id_attach = subtitle.id.clone();
            let item_id_prefer = item_id_subs.clone();
            let item_id_attach = item_id_subs.clone();
            subtitle_rows.push(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .p_3()
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::bg()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(theme::text()))
                                    .child(format!(
                                        "{}  ·  {}  ·  {}",
                                        subtitle.display_label(),
                                        subtitle.format.label(),
                                        subtitle.relative_path
                                    )),
                            )
                            .child(div().text_xs().text_color(rgb(theme::text_muted())).child(
                                format!(
                                    "{state_text}  ·  {}",
                                    if subtitle.local_path.is_some() {
                                        "file retrieved"
                                    } else {
                                        "retrieved on demand"
                                    }
                                ),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                button(
                                    format!("media_details.subtitle.{index}.prefer"),
                                    if preferred {
                                        "Preferred ✓"
                                    } else {
                                        "Use for this item"
                                    },
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.coordinator.execute(
                                            Command::MediaSetPreferredSubtitle {
                                                item_id: item_id_prefer.clone(),
                                                subtitle_id: if preferred {
                                                    None
                                                } else {
                                                    Some(subtitle_id.clone())
                                                },
                                            },
                                        );
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                button(
                                    format!("media_details.subtitle.{index}.attach"),
                                    if attached {
                                        "Detach"
                                    } else {
                                        "Attach to this video"
                                    },
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.coordinator.execute(Command::MediaReassignSubtitle {
                                            item_id: item_id_attach.clone(),
                                            subtitle_id: subtitle_id_attach.clone(),
                                            assigned: !attached,
                                        });
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .into_any_element(),
            );
        }
        let mut subtitle_section = div().flex().flex_col().gap_2().child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::text()))
                .child("Subtitles"),
        );
        if subtitle_rows.is_empty() {
            subtitle_section = subtitle_section.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("No external subtitle files were detected in this torrent. Embedded subtitle tracks are available in the player."),
            );
        } else {
            subtitle_section = subtitle_section.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("Subtitle files are listed from the torrent's file list and only retrieved when selected. Embedded tracks appear in the player."),
            );
            for row in subtitle_rows {
                subtitle_section = subtitle_section.child(row);
            }
        }
        body = body.child(subtitle_section);

        // --- Artwork ----------------------------------------------------------
        let item_id_art = item.id.clone();
        let mut artwork_rows: Vec<AnyElement> = Vec::new();
        for (index, art) in item.artwork.iter().enumerate() {
            let available = art.available();
            let is_current_poster = item.poster_torrent_file_index == Some(art.torrent_file_index)
                && item.poster_path.is_some()
                && (art.role.is_poster() || art.user_selected);
            let preview: AnyElement = if available {
                img(std::path::PathBuf::from(
                    art.display_path.clone().unwrap_or_default(),
                ))
                .w(px(54.0))
                .h(px(78.0))
                .rounded(px(theme::RADIUS_SM))
                .object_fit(gpui::ObjectFit::Cover)
                .into_any_element()
            } else {
                placeholder_poster(54.0, 78.0, "-")
            };
            let dimensions = match (art.width, art.height) {
                (Some(w), Some(h)) => format!("{w}×{h}"),
                _ => "dimensions unknown".to_string(),
            };
            let source_label = if art.external_url.is_some() {
                "external metadata provider".to_string()
            } else {
                art.relative_path.clone()
            };
            let artwork_id = art.id.clone();
            let item_id_use = item_id_art.clone();
            artwork_rows.push(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_3()
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::bg()))
                    .child(preview)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(theme::text()))
                                    .child(format!(
                                        "{}  ·  {}{}",
                                        art.role.label(),
                                        source_label,
                                        if is_current_poster {
                                            "  ·  current poster"
                                        } else if art.user_selected {
                                            "  ·  chosen by you"
                                        } else {
                                            ""
                                        }
                                    )),
                            )
                            .child(div().text_xs().text_color(rgb(theme::text_muted())).child(
                                if available {
                                    format!("Validated image  ·  {dimensions}")
                                } else if art.validated {
                                    "Validated image (cached file missing - use Refresh artwork)"
                                        .to_string()
                                } else if art.role == crate::media::ArtworkType::Unknown {
                                    "Unidentified image - not used as artwork".to_string()
                                } else {
                                    "Artwork unavailable (not fetched or not a valid image)"
                                        .to_string()
                                },
                            )),
                    )
                    .child(
                        button(
                            format!("media_details.art.{index}.use"),
                            if is_current_poster && art.user_selected {
                                "Selected ✓"
                            } else {
                                "Use as poster"
                            },
                        )
                        .aria_disabled(!available)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.coordinator.execute(Command::MediaSetPoster {
                                item_id: item_id_use.clone(),
                                artwork_id: artwork_id.clone(),
                            });
                            cx.notify();
                        })),
                    )
                    .into_any_element(),
            );
        }
        let mut artwork_section = div().flex().flex_col().gap_2().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::text()))
                        .child("Artwork"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            button_with_icon(
                                "media_details.art.refresh",
                                "Refresh artwork",
                                LucideIcon::RefreshCw,
                            )
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.coordinator.execute(Command::MediaRefreshArtwork {
                                        item_id: item_id_art.clone(),
                                    });
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            button_with_icon(
                                "media_details.poster.reset",
                                "Reset to automatic",
                                LucideIcon::RotateCcw,
                            )
                            .on_click(cx.listener({
                                let item_id = item.id.clone();
                                let title = item.title.clone();
                                move |view, _, _, cx| {
                                    view.request_confirmation(
                                        DestructiveAction::ResetPoster {
                                            item_id: item_id.clone(),
                                            title: title.clone(),
                                        },
                                        cx,
                                    );
                                }
                            })),
                        ),
                ),
        );
        let url_item_id = item.id.clone();
        artwork_section = artwork_section.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .w_full()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(self.poster_url_input.clone()),
                )
                .child(
                    button_with_icon("media_details.poster.use_url", "Use URL", LucideIcon::Link)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            let url = view.poster_url_input.read(cx).text().trim().to_string();
                            view.coordinator.execute(Command::MediaSetPosterFromUrl {
                                item_id: url_item_id.clone(),
                                url,
                            });
                            cx.notify();
                        })),
                ),
        );
        if artwork_rows.is_empty() {
            artwork_section = artwork_section.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::text_muted()))
                    .child("No poster or artwork images were identified in this torrent."),
            );
        } else {
            for row in artwork_rows {
                artwork_section = artwork_section.child(row);
            }
        }
        body = body.child(artwork_section);

        // --- Footer -----------------------------------------------------------
        let torrent_id = item.torrent_id.clone();
        let file_index = item.video.torrent_file_index;
        let item_id_restore = item.id.clone();
        let item_id_delete = item.id.clone();
        let item_title_delete = item.title.clone();
        body = body.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(action == MediaItemAction::Playable, |el| {
                            el.child(
                                primary_button_with_icon(
                                    "media_details.play",
                                    "Play",
                                    LucideIcon::Play,
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.coordinator.execute(Command::PlayTorrent {
                                            torrent_id: torrent_id.clone(),
                                            file_index,
                                        });
                                        view.coordinator.state_mut().search.details_item = None;
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                        .when(action == MediaItemAction::Restorable, |el| {
                            el.child(
                                primary_button_with_icon(
                                    "media_details.restore",
                                    "Re-download",
                                    LucideIcon::Download,
                                )
                                .tooltip(tooltip_text(
                                    "Re-download: adds the saved magnet or torrent link again and downloads only this item",
                                ))
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.coordinator.execute(Command::RestoreMediaSource {
                                            item_id: item_id_restore.clone(),
                                        });
                                        view.coordinator.state_mut().search.details_item = None;
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                        .when(action == MediaItemAction::Unavailable, |el| {
                            el.child(source_unavailable_label(
                                "media_details.source_unavailable",
                            ))
                        })
                        .child(
                            danger_button_with_icon(
                                "media_details.delete",
                                "Remove from library",
                                LucideIcon::Trash,
                            )
                            .on_click(cx.listener(
                                move |view, _, _, cx| {
                                    view.request_confirmation(
                                        DestructiveAction::DeleteMediaItem {
                                            item_id: item_id_delete.clone(),
                                            title: item_title_delete.clone(),
                                        },
                                        cx,
                                    );
                                },
                            )),
                        ),
                )
                .child(
                    button_with_icon("media_details.close", "Close", LucideIcon::X).on_click(
                        cx.listener(|view, _, _, cx| {
                            view.coordinator.state_mut().search.details_item = None;
                            cx.notify();
                        }),
                    ),
                ),
        );

        let close = icon_only_button(
            "media_details.close_x",
            "Close media details",
            LucideIcon::X,
        )
        .on_click(cx.listener(|view, _, _, cx| {
            view.coordinator.state_mut().search.details_item = None;
            cx.notify();
        }))
        .into_any_element();
        Some(dialog_frame(
            "media_details.dialog",
            item.title.clone(),
            close,
            body.into_any_element(),
        ))
    }

    fn render_series_dialog(&mut self, key: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let view = self.media_library_cached();
        let series: SeriesGroup = view.series.iter().find(|s| s.key == key)?.clone();
        let mut body = div().flex().flex_col().gap_4();
        body =
            body.child(
                div()
                    .flex()
                    .gap_4()
                    .child(match series.poster_path.clone() {
                        Some(path) if std::path::Path::new(&path).is_file() => {
                            img(std::path::PathBuf::from(path))
                                .w(px(100.0))
                                .h(px(150.0))
                                .rounded(px(theme::RADIUS_MD))
                                .object_fit(gpui::ObjectFit::Cover)
                                .into_any_element()
                        }
                        _ => placeholder_poster(100.0, 150.0, "No poster"),
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_xs().text_color(rgb(theme::text_muted())).child(
                                format!(
                                    "{} · {} season(s) · {} episode(s)",
                                    series.category.label(),
                                    series.seasons.len(),
                                    series.episode_count
                                ),
                            ))
                            .when_some(series.overview.clone(), |el, overview| {
                                el.child(
                                    div()
                                        .text_sm()
                                        .text_color(rgb(theme::text()))
                                        .child(overview),
                                )
                            }),
                    ),
            );
        for season in &series.seasons {
            body = body.child(self.render_season_section(season, cx));
        }
        body = body.child(div().flex().items_center().justify_end().gap_2().child(
            button_with_icon("media_details.close", "Close", LucideIcon::X).on_click(cx.listener(
                |view, _, _, cx| {
                    view.coordinator.state_mut().search.details_series_key = None;
                    cx.notify();
                },
            )),
        ));
        let close = icon_only_button(
            "series_details.close_x",
            "Close series episodes",
            LucideIcon::X,
        )
        .on_click(cx.listener(|view, _, _, cx| {
            view.coordinator.state_mut().search.details_series_key = None;
            cx.notify();
        }))
        .into_any_element();
        Some(dialog_frame(
            "series_details.dialog",
            series.title.clone(),
            close,
            body.into_any_element(),
        ))
    }

    fn render_season_section(&self, season: &SeasonGroup, cx: &mut Context<Self>) -> AnyElement {
        let heading = match season.season {
            Some(number) => format!("Season {number}"),
            None => "Episodes".to_string(),
        };
        let mut section = div()
            .id(format!(
                "series_details.season.{}",
                season
                    .season
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "none".to_string())
            ))
            .role(gpui::Role::Group)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme::text()))
                    .child(heading),
            );
        for episode in &season.episodes {
            let index = self
                .coordinator
                .media_items()
                .iter()
                .position(|item| item.id == episode.id)
                .unwrap_or(0);
            let action = self.media_item_action(episode);
            let cleaned = self.media_item_cleaned(episode);
            let thumbnail = episode
                .artwork
                .iter()
                .find(|art| {
                    art.available()
                        && art.role == crate::media::ArtworkType::EpisodeThumbnail
                        && (art.episode.is_none() || art.episode == episode.episode)
                })
                .and_then(|art| art.display_path.clone());
            let preview: AnyElement = match thumbnail {
                Some(path) => img(std::path::PathBuf::from(path))
                    .w(px(96.0))
                    .h(px(54.0))
                    .rounded(px(theme::RADIUS_SM))
                    .object_fit(gpui::ObjectFit::Cover)
                    .into_any_element(),
                None => placeholder_poster(96.0, 54.0, "-"),
            };
            let torrent_id = episode.torrent_id.clone();
            let file_index = episode.video.torrent_file_index;
            let episode_id = episode.id.clone();
            let restore_episode_id = episode.id.clone();
            let subtitle_languages = episode.subtitle_languages();
            let subtitle_note = if episode.subtitles.is_empty() {
                None
            } else {
                Some(format!(
                    "Subtitles: {}",
                    subtitle_languages
                        .iter()
                        .map(|code| crate::media::subtitles::language_name(code)
                            .unwrap_or(code.as_str())
                            .to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            };
            section = section.child(
                div()
                    .id(format!("series_details.episode.{index}"))
                    .role(gpui::Role::Group)
                    .aria_label(episode.title.clone())
                    .flex()
                    .items_center()
                    .gap_3()
                    .p_2()
                    .rounded(px(theme::RADIUS_MD))
                    .bg(rgb(theme::bg()))
                    .child(preview)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(theme::text()))
                                            .child(match episode.episode_label() {
                                                Some(label) => {
                                                    format!("{label}  ·  {}", episode.title)
                                                }
                                                None => episode.title.clone(),
                                            }),
                                    )
                                    .when(cleaned, |el| {
                                        el.child(cleaned_status_badge(format!(
                                            "series_details.episode.{index}.cleaned_badge"
                                        )))
                                    }),
                            )
                            .child(div().text_xs().text_color(rgb(theme::text_muted())).child(
                                match (&subtitle_note, &episode.resolution) {
                                    (Some(subs), Some(res)) => format!("{res}  ·  {subs}"),
                                    (Some(subs), None) => subs.clone(),
                                    (None, Some(res)) => res.clone(),
                                    (None, None) => "No external subtitles detected".to_string(),
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when(action == MediaItemAction::Playable, |el| {
                                el.child(
                                    primary_button_with_icon(
                                        format!("series_details.episode.{index}.play"),
                                        "Play",
                                        LucideIcon::Play,
                                    )
                                    .on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            view.coordinator.execute(Command::PlayTorrent {
                                                torrent_id: torrent_id.clone(),
                                                file_index,
                                            });
                                            view.coordinator
                                                .state_mut()
                                                .search
                                                .details_series_key = None;
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .when(action == MediaItemAction::Restorable, |el| {
                                el.child(
                                    primary_button_with_icon(
                                        format!("series_details.episode.{index}.restore"),
                                        "Re-download",
                                        LucideIcon::Download,
                                    )
                                    .tooltip(tooltip_text(
                                        "Re-download: adds this episode's saved magnet or torrent link again",
                                    ))
                                    .on_click(cx.listener(
                                        move |view, _, _, cx| {
                                            view.coordinator.execute(
                                                Command::RestoreMediaSource {
                                                    item_id: restore_episode_id.clone(),
                                                },
                                            );
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .when(action == MediaItemAction::Unavailable, |el| {
                                el.child(source_unavailable_label(format!(
                                    "series_details.episode.{index}.source_unavailable"
                                )))
                            })
                            .child(
                                button_with_icon(
                                    format!("series_details.episode.{index}.details"),
                                    "Details",
                                    LucideIcon::Info,
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.coordinator.state_mut().search.details_series_key =
                                            None;
                                        view.coordinator.state_mut().search.details_item =
                                            Some(episode_id.clone());
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            );
        }
        section.into_any_element()
    }

    fn render_search_details_dialog(
        &mut self,
        key: &str,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.coordinator.state().search.clone();
        let result = state
            .results
            .iter()
            .find(|result| crate::search::organize::result_key(result) == key)?
            .clone();
        let inspection_state = state
            .inspections
            .get(key)
            .cloned()
            .unwrap_or(ResultInspection::Pending);
        let title = inspection_state
            .inspection()
            .and_then(|inspection| inspection.classification.title.clone())
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| result.name.clone());
        let mut body = div().flex().flex_col().gap_4();

        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .child(format!("Torrent name: {}", result.name)),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::accent()))
                        .child(inspection_state.state_label()),
                ),
        );

        match &inspection_state {
            ResultInspection::Confirmed(inspection) => {
                let classification = &inspection.classification;
                let mut summary_parts = vec![classification.primary_category.label().to_string()];
                if classification.is_uncertain() {
                    summary_parts.push("uncertain classification".to_string());
                }
                summary_parts.push(classification.format.label().to_string());
                if let Some(year) = classification.year {
                    summary_parts.push(year.to_string());
                }
                if let Some(resolution) = &classification.resolution {
                    summary_parts.push(resolution.clone());
                }
                summary_parts.push(format!(
                    "confidence {:.0}%",
                    (classification.confidence * 100.0).round()
                ));
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .child(summary_parts.join(" · ")),
                );
                let mut videos = div().flex().flex_col().gap_1().child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::text()))
                        .child(format!("Video files ({})", inspection.videos.len())),
                );
                for video in &inspection.videos {
                    videos =
                        videos.child(div().text_xs().text_color(rgb(theme::text_muted())).child(
                            format!(
                                "{}  ·  {}  ·  {}{}",
                                video.relative_path,
                                crate::core::state::format_bytes(video.size),
                                video
                                    .resolution
                                    .clone()
                                    .unwrap_or_else(|| "resolution unknown".to_string()),
                                if video.sample { "  ·  sample" } else { "" }
                            ),
                        ));
                }
                body = body.child(videos);

                let subtitle_count =
                    inspection.subtitles.len() + inspection.unassociated_subtitles.len();
                let mut subtitles = div().flex().flex_col().gap_1().child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::text()))
                        .child(format!("Subtitle files ({subtitle_count})")),
                );
                if subtitle_count == 0 {
                    subtitles = subtitles.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child("No external subtitle files detected."),
                    );
                }
                for subtitle in inspection
                    .subtitles
                    .iter()
                    .chain(inspection.unassociated_subtitles.iter())
                {
                    let attached = subtitle
                        .associated_video_index
                        .and_then(|index| inspection.video_for_index(index))
                        .map(|video| video.relative_path.clone());
                    let note = match (&attached, subtitle.ambiguous) {
                        (Some(path), _) => format!(" → {path}"),
                        (None, true) => "  ·  ambiguous match (not auto-attached)".to_string(),
                        (None, false) => "  ·  not attached automatically".to_string(),
                    };
                    subtitles = subtitles.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(format!(
                                "{}  ·  {}{}",
                                subtitle.relative_path,
                                subtitle.language_label(),
                                note
                            )),
                    );
                }
                body = body.child(subtitles);

                if !inspection.artwork.is_empty() {
                    let mut artwork = div().flex().flex_col().gap_1().child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::text()))
                            .child(format!("Artwork images ({})", inspection.artwork.len())),
                    );
                    for candidate in &inspection.artwork {
                        artwork = artwork.child(
                            div()
                                .text_xs()
                                .text_color(rgb(theme::text_muted()))
                                .child(format!(
                                    "{}  ·  {}",
                                    candidate.relative_path,
                                    candidate.role.label()
                                )),
                        );
                    }
                    body = body.child(artwork);
                }
                let video_indices: Vec<usize> =
                    inspection.videos.iter().map(|v| v.file_index).collect();
                let other_files = inspection
                    .files
                    .iter()
                    .filter(|file| !video_indices.contains(&file.index))
                    .filter(|file| {
                        !inspection
                            .subtitles
                            .iter()
                            .chain(inspection.unassociated_subtitles.iter())
                            .any(|s| {
                                s.torrent_file_index == file.index
                                    || s.companion_file_index == Some(file.index)
                            })
                    })
                    .filter(|file| {
                        !inspection
                            .artwork
                            .iter()
                            .any(|a| a.torrent_file_index == file.index)
                    })
                    .count();
                body = body.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .child(format!(
                            "{other_files} other file(s) are not needed for playback and are not selected."
                        )),
                );
            }
            ResultInspection::NoVideo(inspection) => {
                body = body.child(div().text_sm().text_color(rgb(theme::text())).child(
                    "Metadata resolved, but no supported video file was found in this torrent.",
                ));
                body = body.child(div().text_xs().text_color(rgb(theme::text_muted())).child(
                    format!(
                            "{} file(s): {}",
                            inspection.files.len(),
                            inspection
                                .files
                                .iter()
                                .take(6)
                                .map(|f| f.path.clone())
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                ));
            }
            ResultInspection::Unavailable(message) => {
                body = body.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::danger_text()))
                        .child(format!("Metadata could not be resolved: {message}")),
                );
            }
            ResultInspection::Pending
            | ResultInspection::Resolving
            | ResultInspection::Deferred => {
                body = body.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::text_muted()))
                        .child("The torrent's file list is checked without downloading the video. Results only appear as videos once a supported video file is confirmed."),
                );
            }
        }

        // Sources (all providers that returned this torrent)
        let mut sources = div().flex().flex_col().gap_1().child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::text()))
                .child("Sources"),
        );
        for source in result.sources() {
            sources = sources.child(div().text_xs().text_color(rgb(theme::text_muted())).child(
                format!(
                    "{}  ·  {} seed(s)  ·  {}",
                    source.engine_name, source.seeds, source.link
                ),
            ));
        }
        body = body.child(sources);

        let link_play = result.link.clone();
        let engine_play = result.engine.clone();
        let link_library = result.link.clone();
        let engine_library = result.engine.clone();
        let key_check = key.to_string();
        let link_check = result.link.clone();
        let engine_check = result.engine.clone();
        let confirmed = matches!(inspection_state, ResultInspection::Confirmed(_));
        let deferred = matches!(inspection_state, ResultInspection::Deferred);
        body = body.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(confirmed, |el| {
                            el.child(
                                primary_button_with_icon(
                                    "search_details.play",
                                    "Play / Stream",
                                    LucideIcon::Play,
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.coordinator.state_mut().search.details_key = None;
                                        view.coordinator.execute(Command::SearchOpenResult {
                                            link: link_play.clone(),
                                            engine: engine_play.clone(),
                                            autoplay: true,
                                        });
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                button_with_icon(
                                    "search_details.library",
                                    "Add to Library",
                                    LucideIcon::Plus,
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        view.coordinator.state_mut().search.details_key = None;
                                        view.coordinator.execute(Command::SearchOpenResult {
                                            link: link_library.clone(),
                                            engine: engine_library.clone(),
                                            autoplay: false,
                                        });
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                        .when(deferred, |el| {
                            el.child(
                                button_with_icon(
                                    "search_details.check",
                                    "Check contents",
                                    LucideIcon::Search,
                                )
                                .on_click(cx.listener(
                                    move |view, _, _, cx| {
                                        let _ = &key_check;
                                        view.coordinator.execute(Command::SearchInspectResult {
                                            link: link_check.clone(),
                                            engine: engine_check.clone(),
                                        });
                                        cx.notify();
                                    },
                                )),
                            )
                        }),
                )
                .child(
                    button_with_icon("search_details.close", "Close", LucideIcon::X).on_click(
                        cx.listener(|view, _, _, cx| {
                            view.coordinator.state_mut().search.details_key = None;
                            cx.notify();
                        }),
                    ),
                ),
        );

        let close = icon_only_button(
            "search_details.close_x",
            "Close result details",
            LucideIcon::X,
        )
        .on_click(cx.listener(|view, _, _, cx| {
            view.coordinator.state_mut().search.details_key = None;
            cx.notify();
        }))
        .into_any_element();
        Some(dialog_frame(
            "search_details.dialog",
            title,
            close,
            body.into_any_element(),
        ))
    }
}
