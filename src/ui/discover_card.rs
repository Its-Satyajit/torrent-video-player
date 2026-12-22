//! Cinematic Discover result cards and loading skeleton cards.

use crate::app::AppView;
use crate::core::commands::Command;
use crate::core::state::{ResultInspection, format_bytes};
use crate::media::classify::{ConfidenceBand, confidence_band};
use crate::search::DiscoverEntry;
use crate::ui::components;
use crate::ui::search::open_in_browser;
use crate::ui::theme;
use crate::ui::widgets::{icon, tooltip_text};
use gpui::{
    Animation, AnimationExt, AnyElement, Context, Div, FontWeight, ObjectFit, Role, Stateful, div,
    img, linear_color_stop, linear_gradient, prelude::*, pulsating_between, px, rgb, rgba,
};
use gpui_icons::LucideIcon;
use std::time::Duration;

fn format_size(size_bytes: i64) -> String {
    if size_bytes <= 0 {
        "—".to_string()
    } else {
        format_bytes(size_bytes as u64)
    }
}

fn format_count(value: i64) -> String {
    if value < 0 {
        "—".to_string()
    } else {
        value.to_string()
    }
}

/// Confidence note used on cards and in details: never hides uncertainty.
pub fn confidence_note(confidence: f32) -> Option<&'static str> {
    match confidence_band(confidence) {
        ConfidenceBand::High => None,
        ConfidenceBand::Medium => Some("uncertain"),
        ConfidenceBand::Low => Some("low confidence"),
    }
}

fn image_action(id: String, label: &'static str, icon_kind: LucideIcon) -> Stateful<Div> {
    let debug_id = id.clone();
    components::focusable(
        div()
            .id(id.clone())
            .role(Role::Button)
            .aria_label(label)
            .accessibility_id(id)
            .debug_selector(move || debug_id.clone())
            .flex()
            .items_center()
            .justify_center()
            .size(px(26.0))
            .rounded(px(7.0))
            .bg(rgba(theme::media_scrim(0xCC)))
            .border_1()
            .border_color(rgba(theme::media_alpha(0x33)))
            .cursor_pointer()
            .hover(|style| style.bg(rgba(theme::media_scrim(0xF2))))
            .tooltip(tooltip_text(label.to_string()))
            .child(
                icon(icon_kind)
                    .size(px(13.0))
                    .text_color(rgb(theme::MEDIA_TEXT)),
            ),
    )
}

fn skeleton_block(animation_id: String, height: f32, width: Option<f32>) -> AnyElement {
    let mut block = div()
        .h(px(height))
        .rounded(px(6.0))
        .bg(rgb(theme::elevated()));
    if let Some(width) = width {
        block = block.w(px(width));
    } else {
        block = block.w_full();
    }
    block
        .with_animation(
            animation_id,
            Animation::new(Duration::from_millis(1100))
                .repeat()
                .with_easing(pulsating_between(0.35, 0.8)),
            |el, delta| el.opacity(delta),
        )
        .into_any_element()
}

/// Skeleton placeholder for one Discover grid card while a search runs.
pub(crate) fn render_discover_skeleton_card(index: usize, image_height: f32) -> AnyElement {
    let debug_id = format!("search.skeleton.{index}");
    let accessibility_id = debug_id.clone();
    div()
        .id(debug_id.clone())
        .role(Role::Group)
        .aria_label("Loading result")
        .accessibility_id(accessibility_id)
        .debug_selector(move || debug_id.clone())
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(12.0))
        .overflow_hidden()
        .bg(rgb(theme::surface()))
        .border_1()
        .border_color(rgba(theme::subtle_border()))
        .child(skeleton_block(
            format!("discover-skeleton-{index}-image"),
            image_height,
            None,
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .child(skeleton_block(
                    format!("discover-skeleton-{index}-title"),
                    14.0,
                    Some(182.0),
                ))
                .child(skeleton_block(
                    format!("discover-skeleton-{index}-meta"),
                    11.0,
                    Some(118.0),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(skeleton_block(
                            format!("discover-skeleton-{index}-size"),
                            11.0,
                            Some(52.0),
                        ))
                        .child(skeleton_block(
                            format!("discover-skeleton-{index}-seeds"),
                            11.0,
                            Some(92.0),
                        )),
                )
                .child(skeleton_block(
                    format!("discover-skeleton-{index}-source"),
                    11.0,
                    Some(96.0),
                ))
                .child(skeleton_block(
                    format!("discover-skeleton-{index}-action"),
                    32.0,
                    None,
                )),
        )
        .into_any_element()
}

impl AppView {
    pub(crate) fn render_discover_result_card(
        &mut self,
        entry: &DiscoverEntry,
        busy: bool,
        image_height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let index = entry.index;
        let result = &entry.result;
        let link = result.link.clone();
        let link_library = result.link.clone();
        let engine = result.engine.clone();
        let engine_library = result.engine.clone();
        let desc_link = result.desc_link.clone();
        let key = crate::search::organize::result_key(result);
        let key_details = key.clone();
        let link_check = result.link.clone();
        let engine_check = result.engine.clone();

        let inspection = entry.inspection.inspection();
        let title = inspection
            .and_then(|i| i.classification.title.clone())
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| {
                if result.name.trim().is_empty() {
                    result.link.clone()
                } else {
                    result.name.clone()
                }
            });

        let monogram = title
            .chars()
            .find(|ch| ch.is_alphanumeric())
            .map(|ch| ch.to_uppercase().to_string())
            .unwrap_or_else(|| "•".to_string());

        let (category_text, year, resolution) = match inspection {
            Some(inspection) => {
                let classification = &inspection.classification;
                let category = match confidence_note(classification.confidence) {
                    Some(note) => {
                        format!("{} ({note})", classification.primary_category.label())
                    }
                    None => classification.primary_category.label().to_string(),
                };
                (
                    Some(category),
                    classification.year,
                    classification.resolution.clone(),
                )
            }
            None => (None, None, None),
        };

        let size_bytes = inspection
            .map(|inspection| inspection.total_size as i64)
            .filter(|size| *size > 0)
            .unwrap_or(result.size_bytes);
        let size_text = format_size(size_bytes);
        let seeds_text = format_count(result.seeds);
        let leech_text = format_count(result.leech);
        let provider_text = if entry.provider_count > 1 {
            format!("{} +{} more", result.engine_name, entry.provider_count - 1)
        } else {
            result.engine_name.clone()
        };

        let (state_short, state_full, state_color, state_is_error, confirmed) =
            match &entry.inspection {
                ResultInspection::Confirmed(_) => (
                    "",
                    "Video detected".to_string(),
                    theme::MEDIA_SUCCESS,
                    false,
                    true,
                ),
                ResultInspection::Pending => (
                    "Queued",
                    "Queued for checking…".to_string(),
                    theme::MEDIA_ACCENT,
                    false,
                    false,
                ),
                ResultInspection::Resolving => (
                    "Checking…",
                    "Resolving magnet metadata and checking video contents…".to_string(),
                    theme::MEDIA_ACCENT,
                    false,
                    false,
                ),
                ResultInspection::Deferred => (
                    "Not checked",
                    "Not checked yet".to_string(),
                    theme::MEDIA_TEXT_MUTED,
                    false,
                    false,
                ),
                ResultInspection::NoVideo(_) => (
                    "No video",
                    "No supported video found".to_string(),
                    theme::MEDIA_DANGER,
                    true,
                    false,
                ),
                ResultInspection::Unavailable(message) => (
                    "Unavailable",
                    format!("Metadata unavailable: {message}"),
                    theme::MEDIA_DANGER,
                    true,
                    false,
                ),
            };
        let play_enabled = !busy
            && !matches!(
                entry.inspection,
                ResultInspection::NoVideo(_) | ResultInspection::Unavailable(_)
            );

        let state_id = format!("search.result.{index}.state");
        let accessibility_id = state_id.clone();
        let debug_id = state_id.clone();
        let (image_status, confirmed_badge) = if confirmed {
            let tick = div()
                .id(state_id)
                .role(Role::Status)
                .aria_label(state_full.clone())
                .accessibility_id(accessibility_id)
                .debug_selector(move || debug_id.clone())
                .flex_none()
                .child(
                    icon(LucideIcon::CircleCheck)
                        .size(px(13.0))
                        .text_color(rgb(theme::success())),
                )
                .into_any_element();
            (None, Some(tick))
        } else {
            let badge = div()
                .id(state_id)
                .role(Role::Status)
                .aria_label(state_full.clone())
                .accessibility_id(accessibility_id)
                .debug_selector(move || debug_id.clone())
                .absolute()
                .top(px(8.0))
                .right(px(8.0))
                .px_2()
                .py_0p5()
                .rounded(px(5.0))
                .bg(rgba(theme::media_scrim(0xE6)))
                .border_1()
                .border_color(rgba(theme::media_alpha(0x33)))
                .text_xs()
                .text_color(rgb(state_color))
                .child(state_short)
                .into_any_element();
            (Some(badge), None)
        };

        // A different infohash with the same title and video bytes is almost
        // certainly the same release re-uploaded; warn, never merge.
        let duplicate_badge: Option<AnyElement> = if entry.same_content > 1 && confirmed {
            let duplicate_id = format!("search.result.{index}.duplicate");
            let label = format!("{} uploads", entry.same_content);
            let aria = format!(
                "{label} — likely the same release as {} other result{}",
                entry.same_content - 1,
                if entry.same_content == 2 { "" } else { "s" }
            );
            let debug_id = duplicate_id.clone();
            Some(
                div()
                    .id(duplicate_id)
                    .role(Role::Status)
                    .aria_label(aria.clone())
                    .accessibility_id(format!("search.result.{index}.duplicate"))
                    .debug_selector(move || debug_id.clone())
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_0p5()
                    .rounded(px(5.0))
                    .border_1()
                    .border_color(rgba(theme::subtle_border()))
                    .tooltip(tooltip_text(aria))
                    .child(
                        icon(LucideIcon::Copy)
                            .size(px(12.0))
                            .text_color(rgb(theme::warning())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(theme::warning()))
                            .child(label),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

        let artwork: AnyElement = match &entry.poster {
            Some(path) => img(path.clone())
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => div()
                .relative()
                .size_full()
                .bg(linear_gradient(
                    135.0,
                    linear_color_stop(rgb(theme::surface_elevated()), 0.0),
                    linear_color_stop(rgb(theme::elevated()), 1.0),
                ))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(66.0))
                        .rounded(px(20.0))
                        .bg(rgba(theme::accent_alpha(0x1F)))
                        .border_1()
                        .border_color(rgba(theme::accent_alpha(0x4D)))
                        .child(
                            div()
                                .text_3xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::text()))
                                .child(monogram),
                        ),
                )
                .child(
                    div().absolute().right(px(10.0)).bottom(px(9.0)).child(
                        icon(LucideIcon::Clapperboard)
                            .size(px(15.0))
                            .text_color(rgba(theme::text_alpha(0x33))),
                    ),
                )
                .into_any_element(),
        };

        let mut meta_parts: Vec<String> = Vec::new();
        if let Some(year) = year {
            meta_parts.push(year.to_string());
        }
        if let Some(category) = category_text {
            meta_parts.push(category);
        }
        let meta_text = if meta_parts.is_empty() {
            "—".to_string()
        } else {
            meta_parts.join(" · ")
        };

        let details_id = format!("search.result.{index}.details");
        let details_button = image_action(details_id, "View details", LucideIcon::Info).on_click(
            cx.listener(move |view, _, _, cx| {
                view.coordinator.state_mut().search.details_key = Some(key_details.clone());
                cx.notify();
            }),
        );
        let description_button = desc_link.as_ref().map(|desc| {
            let id = format!("search.result.{index}.desc");
            let desc = desc.clone();
            image_action(id, "Open source page", LucideIcon::ExternalLink).on_click(cx.listener(
                move |view, _, _, cx| {
                    if let Err(error) = open_in_browser(&desc) {
                        view.coordinator.report_error(error);
                    }
                    cx.notify();
                },
            ))
        });
        let overlay_actions = {
            let mut actions = div()
                .absolute()
                .bottom(px(8.0))
                .right(px(8.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(details_button);
            if let Some(description_button) = description_button {
                actions = actions.child(description_button);
            }
            actions
        };
        let check_action = if matches!(entry.inspection, ResultInspection::Deferred) {
            let check_id = format!("search.result.{index}.check");
            let debug_id = check_id.clone();
            Some(
                components::focusable(
                    div()
                        .id(check_id.clone())
                        .role(Role::Button)
                        .aria_label("Check contents")
                        .accessibility_id(check_id)
                        .debug_selector(move || debug_id.clone())
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_xs()
                        .text_color(rgb(theme::accent()))
                        .cursor_pointer()
                        .hover(|style| style.text_color(rgb(theme::text())))
                        .child(
                            icon(LucideIcon::RefreshCw)
                                .size(px(11.0))
                                .text_color(rgb(theme::accent())),
                        )
                        .child("Check contents")
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.coordinator.execute(Command::SearchInspectResult {
                                link: link_check.clone(),
                                engine: engine_check.clone(),
                            });
                            cx.notify();
                        })),
                )
                .into_any_element(),
            )
        } else {
            None
        };

        let play_id = format!("search.result.{index}.play");
        let play_debug = play_id.clone();
        let play_fg = if play_enabled {
            theme::ink()
        } else {
            theme::text_muted()
        };
        let stream_button = div()
            .id(play_id.clone())
            .role(Role::Button)
            .aria_label("Play now")
            .aria_disabled(!play_enabled)
            .accessibility_id(play_id)
            .debug_selector(move || play_debug.clone())
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .flex_1()
            .h(px(34.0))
            .rounded(px(8.0))
            .bg(if play_enabled {
                rgb(theme::accent())
            } else {
                rgb(theme::elevated())
            })
            .text_color(rgb(play_fg))
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .when(play_enabled, |el| {
                el.cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::accent_hover())))
            })
            .tooltip(tooltip_text("Play now: start watching right away"))
            .child(
                icon(LucideIcon::Play)
                    .size(px(12.0))
                    .text_color(rgb(play_fg)),
            )
            .child("Play now")
            .on_click(cx.listener(move |view, _, _, cx| {
                view.coordinator.execute(Command::SearchOpenResult {
                    link: link.clone(),
                    engine: engine.clone(),
                    autoplay: true,
                });
                cx.notify();
            }));
        let stream_button = if play_enabled {
            components::focusable(stream_button)
        } else {
            stream_button
        };

        let add_id = format!("search.result.{index}.library");
        let add_debug = add_id.clone();
        let seeders_id = format!("search.result.{index}.seeders");
        let leechers_id = format!("search.result.{index}.leechers");
        let add_button = div()
            .id(add_id.clone())
            .role(Role::Button)
            .aria_label("Add to library")
            .aria_disabled(!play_enabled)
            .accessibility_id(add_id)
            .debug_selector(move || add_debug.clone())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(5.0))
            .h(px(34.0))
            .px(px(12.0))
            .rounded(px(8.0))
            .bg(rgb(theme::elevated()))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .text_color(rgb(if play_enabled {
                theme::text()
            } else {
                theme::text_muted()
            }))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .when(play_enabled, |el| {
                el.cursor_pointer()
                    .hover(|style| style.bg(rgb(theme::surface())))
            })
            .tooltip(tooltip_text("Add to library: download without playing"))
            .child("Add to library")
            .on_click(cx.listener(move |view, _, _, cx| {
                view.coordinator.execute(Command::SearchOpenResult {
                    link: link_library.clone(),
                    engine: engine_library.clone(),
                    autoplay: false,
                });
                cx.notify();
            }));
        let add_button = if play_enabled {
            components::focusable(add_button)
        } else {
            add_button
        };

        let card_id = format!("search.result.{index}");
        let card_debug = card_id.clone();
        let card_accessibility = card_id.clone();
        let card_label = title.clone();
        let hover_error = state_is_error;

        div()
            .id(card_id)
            .role(Role::Group)
            .aria_label(card_label)
            .accessibility_id(card_accessibility)
            .debug_selector(move || card_debug.clone())
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(12.0))
            .overflow_hidden()
            .bg(rgb(theme::surface()))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .when(hover_error, |el| el.opacity(0.86))
            .hover(|style| {
                style
                    .border_color(rgba(theme::accent_alpha(0x80)))
                    .bg(rgb(theme::elevated()))
            })
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(image_height))
                    .bg(rgb(theme::bg()))
                    .overflow_hidden()
                    .child(artwork)
                    .when_some(resolution, |el, resolution| {
                        el.child(
                            div()
                                .absolute()
                                .top(px(8.0))
                                .left(px(8.0))
                                .px_2()
                                .py_0p5()
                                .rounded(px(5.0))
                                .bg(rgba(theme::media_scrim(0xCC)))
                                .border_1()
                                .border_color(rgba(theme::media_alpha(0x33)))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(theme::MEDIA_TEXT))
                                .child(resolution),
                        )
                    })
                    .when_some(image_status, |el, status| el.child(status))
                    .child(overlay_actions),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .p_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(theme::text()))
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .min_h(px(14.0))
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .truncate()
                            .child(meta_text),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(theme::FONT_MONO)
                                    .text_color(rgb(theme::text_muted()))
                                    .child(size_text),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .flex_none()
                                    .child(
                                        div()
                                            .id(seeders_id)
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .tooltip(tooltip_text("People sharing this torrent"))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(theme::text_muted()))
                                                    .child("Seeders"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_family(theme::FONT_MONO)
                                                    .text_color(rgb(theme::success()))
                                                    .child(seeds_text),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id(leechers_id)
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .tooltip(tooltip_text(
                                                "People downloading this torrent",
                                            ))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(theme::text_muted()))
                                                    .child("Leechers"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_family(theme::FONT_MONO)
                                                    .text_color(rgb(theme::text_muted()))
                                                    .child(leech_text),
                                            ),
                                    ),
                            ),
                    )
                    .child({
                        // The globe and the provider name are the only content on
                        // this row; the `Source · ` prefix was eating the width
                        // the name needs next to the confirmed / duplicate
                        // badges, truncating it to "Demo En…". The full sentence
                        // stays in the accessible label.
                        let source_id = format!("search.result.{index}.source");
                        let source_debug_id = source_id.clone();
                        div()
                            .id(source_id.clone())
                            .role(Role::Group)
                            .aria_label(format!("Source: {provider_text}"))
                            .accessibility_id(source_id)
                            .debug_selector(move || source_debug_id.clone())
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .child(
                                icon(LucideIcon::Globe)
                                    .size(px(11.0))
                                    .flex_none()
                                    .text_color(rgb(theme::accent())),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(rgb(theme::text_muted()))
                                    .truncate()
                                    .child(provider_text),
                            )
                            .when_some(confirmed_badge, |el, tick| el.child(tick))
                            .when_some(duplicate_badge, |el, badge| el.child(badge))
                    })
                    .when_some(check_action, |el, action| el.child(action))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .pt(px(2.0))
                            .child(stream_button)
                            .child(add_button),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confidence_notes_flag_uncertain_classifications() {
        assert_eq!(confidence_note(0.9), None);
        assert_eq!(confidence_note(0.6), Some("uncertain"));
        assert_eq!(confidence_note(0.2), Some("low confidence"));
    }

    #[test]
    fn unknown_sizes_and_counts_render_as_dash() {
        assert_eq!(format_size(-1), "—");
        assert_eq!(format_size(0), "—");
        assert_eq!(format_count(-1), "—");
        assert_eq!(format_count(42), "42");
    }
}
