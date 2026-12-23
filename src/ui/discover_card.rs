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

/// Skeleton placeholder for one Discover list row while a search runs.
pub(crate) fn render_discover_skeleton_row(index: usize) -> AnyElement {
    let debug_id = format!("search.skeleton.{index}");
    let accessibility_id = debug_id.clone();
    div()
        .id(debug_id.clone())
        .role(Role::Group)
        .aria_label("Loading result")
        .accessibility_id(accessibility_id)
        .debug_selector(move || debug_id.clone())
        .w_full()
        .h(px(70.0))
        .flex()
        .items_center()
        .gap(px(12.0))
        .px(px(8.0))
        .py(px(7.0))
        .rounded(px(10.0))
        .bg(rgb(theme::surface()))
        .border_1()
        .border_color(rgba(theme::subtle_border()))
        .child(
            div()
                .flex_none()
                .w(px(96.0))
                .h(px(54.0))
                .rounded(px(7.0))
                .overflow_hidden()
                .child(skeleton_block(
                    format!("discover-skeleton-{index}-image"),
                    54.0,
                    None,
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(div().w_full().max_w(px(240.0)).child(skeleton_block(
                    format!("discover-skeleton-{index}-title"),
                    14.0,
                    None,
                )))
                .child(div().w_full().max_w(px(180.0)).child(skeleton_block(
                    format!("discover-skeleton-{index}-meta"),
                    11.0,
                    None,
                ))),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .child(skeleton_block(
                    format!("discover-skeleton-{index}-play"),
                    30.0,
                    Some(74.0),
                ))
                .child(skeleton_block(
                    format!("discover-skeleton-{index}-action"),
                    30.0,
                    Some(96.0),
                )),
        )
        .into_any_element()
}

/// Tone of a result state chip. Each inspection state maps to exactly one
/// tone so two states can never share a treatment (spec §7.7, §8.3).
type ChipTone = (u32, u32, u32);

fn info_chip() -> ChipTone {
    (theme::elevated(), theme::subtle_border(), theme::accent())
}

fn quiet_chip() -> ChipTone {
    (
        theme::elevated(),
        theme::subtle_border(),
        theme::text_muted(),
    )
}

fn danger_chip() -> ChipTone {
    (
        theme::danger_bg(),
        theme::danger_alpha(0x33),
        theme::danger_text(),
    )
}

/// One right-aligned numeric cell of the result row. The fixed width keeps the
/// digits in a column across rows so sizes, seeders and leechers can be
/// compared by scanning a single edge (spec §8.3).
fn numeric_cell(
    id: String,
    label: Option<&'static str>,
    icon_kind: Option<LucideIcon>,
    value: String,
    value_color: u32,
    width: f32,
    tooltip: &'static str,
) -> AnyElement {
    let debug_id = id.clone();
    let mut cell = div()
        .id(id.clone())
        .accessibility_id(id)
        .debug_selector(move || debug_id.clone())
        .flex()
        .items_center()
        .justify_end()
        .flex_none()
        .gap(px(4.0))
        .w(px(width))
        .overflow_hidden()
        .tooltip(tooltip_text(tooltip));
    if let Some(icon_kind) = icon_kind {
        cell = cell.child(
            icon(icon_kind)
                .size(px(11.0))
                .flex_none()
                .text_color(rgb(theme::text_muted())),
        );
    }
    if let Some(label) = label {
        cell = cell.child(
            div()
                .flex_none()
                .text_xs()
                .text_color(rgb(theme::text_muted()))
                .child(label),
        );
    }
    cell.child(
        div()
            .flex_none()
            .text_xs()
            .font_family(theme::FONT_MONO)
            .text_color(rgb(value_color))
            .child(value),
    )
    .into_any_element()
}

fn row_icon_button(id: String, label: &'static str, icon_kind: LucideIcon) -> Stateful<Div> {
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
            .flex_none()
            .size(px(28.0))
            .rounded(px(7.0))
            .bg(rgb(theme::surface()))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::elevated())))
            .tooltip(tooltip_text(label.to_string()))
            .child(
                icon(icon_kind)
                    .size(px(13.0))
                    .text_color(rgb(theme::text_muted())),
            ),
    )
}

impl AppView {
    /// Concise single-row Discover result item. Keeps the previous debug and
    /// accessibility ids so actions and tests remain stable.
    pub(crate) fn render_discover_result_row(
        &mut self,
        entry: &DiscoverEntry,
        busy: bool,
        compact: bool,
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

        // One-to-one mapping from the real inspection state to its chip tone:
        // queued and checking are informational, deferred is quiet, and both
        // failure states are destructive. No two states share a treatment.
        let (state_short, state_full, chip_tone, chip_icon, state_is_error, confirmed) =
            match &entry.inspection {
                ResultInspection::Confirmed(_) => (
                    "",
                    "Verified: video detected".to_string(),
                    info_chip(),
                    Some(LucideIcon::CircleCheck),
                    false,
                    true,
                ),
                ResultInspection::Pending => (
                    "Queued",
                    "Queued for checking…".to_string(),
                    quiet_chip(),
                    Some(LucideIcon::Clock),
                    false,
                    false,
                ),
                ResultInspection::Resolving => (
                    "Checking…",
                    "Resolving magnet metadata and checking video contents…".to_string(),
                    info_chip(),
                    Some(LucideIcon::Loader),
                    false,
                    false,
                ),
                ResultInspection::Deferred => (
                    "Not checked",
                    "Not checked yet".to_string(),
                    quiet_chip(),
                    None,
                    false,
                    false,
                ),
                ResultInspection::NoVideo(_) => (
                    "No video",
                    "No supported video found".to_string(),
                    danger_chip(),
                    Some(LucideIcon::CircleSlash),
                    true,
                    false,
                ),
                ResultInspection::Unavailable(message) => (
                    "Unavailable",
                    format!("Metadata unavailable: {message}"),
                    danger_chip(),
                    Some(LucideIcon::CircleAlert),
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
        let (state_badge, confirmed_badge) = if confirmed {
            let tick = div()
                .id(state_id)
                .role(Role::Status)
                .aria_label(state_full.clone())
                .accessibility_id(accessibility_id)
                .debug_selector(move || debug_id.clone())
                .flex()
                .items_center()
                .flex_none()
                .gap(px(3.0))
                .tooltip(tooltip_text(state_full.clone()))
                .child(
                    icon(LucideIcon::CircleCheck)
                        .size(px(13.0))
                        .text_color(rgb(theme::success())),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::success()))
                        .child("Verified"),
                )
                .into_any_element();
            (None, Some(tick))
        } else {
            let (chip_bg, chip_border, chip_fg) = chip_tone;
            let mut badge = div()
                .id(state_id)
                .role(Role::Status)
                .aria_label(state_full.clone())
                .accessibility_id(accessibility_id)
                .debug_selector(move || debug_id.clone())
                .flex()
                .items_center()
                .gap(px(4.0))
                .flex_none()
                .px_2()
                .py_0p5()
                .rounded(px(theme::RADIUS_XS))
                .bg(rgb(chip_bg))
                .border_1()
                .border_color(rgba(chip_border))
                .text_xs()
                .text_color(rgb(chip_fg));
            if let Some(chip_icon) = chip_icon {
                badge = badge.child(
                    icon(chip_icon)
                        .size(px(11.0))
                        .flex_none()
                        .text_color(rgb(chip_fg)),
                );
            }
            let badge = badge.child(state_short).into_any_element();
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

        let thumb_width = if compact { 64.0 } else { 96.0 };
        let thumb_height = if compact { 40.0 } else { 54.0 };
        let monogram_size = if compact { 26.0 } else { 34.0 };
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
                        .size(px(monogram_size))
                        .rounded(px(9.0))
                        .bg(rgba(theme::accent_alpha(0x1F)))
                        .border_1()
                        .border_color(rgba(theme::accent_alpha(0x4D)))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(theme::text()))
                                .child(monogram),
                        ),
                )
                .child(
                    div().absolute().right(px(5.0)).bottom(px(4.0)).child(
                        icon(LucideIcon::Clapperboard)
                            .size(px(11.0))
                            .text_color(rgba(theme::text_alpha(0x33))),
                    ),
                )
                .into_any_element(),
        };

        // Descriptive metadata stays on the left of the row; size, seeders and
        // leechers are numeric columns so they line up under one another. A
        // narrow row keeps the year and the quality, which are what tells two
        // releases of the same title apart, and drops the category.
        let mut meta_parts: Vec<String> = Vec::new();
        if let Some(year) = year {
            meta_parts.push(year.to_string());
        }
        if !compact && let Some(category) = category_text {
            meta_parts.push(category);
        }
        if let Some(resolution) = resolution.clone() {
            meta_parts.push(resolution);
        }
        let meta_text = if meta_parts.is_empty() {
            "—".to_string()
        } else {
            meta_parts.join(" · ")
        };

        let details_id = format!("search.result.{index}.details");
        let details_button = row_icon_button(details_id, "View details", LucideIcon::Info)
            .on_click(cx.listener(move |view, _, _, cx| {
                view.coordinator.state_mut().search.details_key = Some(key_details.clone());
                cx.notify();
            }));
        let description_button = desc_link.as_ref().map(|desc| {
            let id = format!("search.result.{index}.desc");
            let desc = desc.clone();
            row_icon_button(id, "Open source page", LucideIcon::ExternalLink).on_click(cx.listener(
                move |view, _, _, cx| {
                    if let Err(error) = open_in_browser(&desc) {
                        view.coordinator.report_error(error);
                    }
                    cx.notify();
                },
            ))
        });
        // Checking a deferred result is one of the row's icon actions so the
        // action group keeps a constant width and the numeric columns stay
        // aligned across rows.
        let check_action = if matches!(entry.inspection, ResultInspection::Deferred) {
            let check_id = format!("search.result.{index}.check");
            Some(
                row_icon_button(check_id, "Check contents", LucideIcon::RefreshCw)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.coordinator.execute(Command::SearchInspectResult {
                            link: link_check.clone(),
                            engine: engine_check.clone(),
                        });
                        cx.notify();
                    }))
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
            .flex_none()
            .gap_1()
            .h(px(30.0))
            .px(px(10.0))
            .rounded(px(7.0))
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
                    .size(px(11.0))
                    .text_color(rgb(play_fg)),
            )
            .child(if compact { "Play" } else { "Play now" })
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
            .flex_none()
            .gap(px(5.0))
            .h(px(30.0))
            .px(px(10.0))
            .rounded(px(7.0))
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
            .child(if compact { "Add" } else { "Add to library" })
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

        let source_id = format!("search.result.{index}.source");
        let source_debug_id = source_id.clone();
        // The source column has a fixed width so a long provider name cannot
        // push the numeric columns out of alignment.
        let source_width = 132.0;
        let source_el = div()
            .id(source_id.clone())
            .role(Role::Group)
            .aria_label(format!("Source: {provider_text}"))
            .accessibility_id(source_id)
            .debug_selector(move || source_debug_id.clone())
            .flex()
            .items_center()
            .flex_none()
            .gap(px(4.0))
            .min_w_0()
            .when(!compact, |el| el.w(px(source_width)))
            .tooltip(tooltip_text(format!("Source: {provider_text}")))
            .child(
                icon(LucideIcon::Globe)
                    .size(px(11.0))
                    .flex_none()
                    .text_color(rgb(theme::accent())),
            )
            .when(!compact, |el| {
                el.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(rgb(theme::text_muted()))
                        .truncate()
                        .child(provider_text.clone()),
                )
            });

        // Numeric columns: fixed widths, right-aligned monospace digits.
        let seeders_id = format!("search.result.{index}.seeders");
        let leechers_id = format!("search.result.{index}.leechers");
        let size_cell = numeric_cell(
            format!("search.result.{index}.size"),
            None,
            None,
            size_text.clone(),
            theme::text(),
            if compact { 62.0 } else { 72.0 },
            "Total size of this torrent",
        );
        let seeders_cell = numeric_cell(
            seeders_id.clone(),
            if compact { None } else { Some("Seeders") },
            compact.then_some(LucideIcon::ArrowUp),
            seeds_text.clone(),
            theme::success(),
            if compact { 52.0 } else { 100.0 },
            "People sharing this torrent",
        );
        let leechers_cell = numeric_cell(
            leechers_id.clone(),
            if compact { None } else { Some("Leechers") },
            compact.then_some(LucideIcon::ArrowDown),
            leech_text.clone(),
            theme::text_muted(),
            if compact { 52.0 } else { 104.0 },
            "People downloading this torrent",
        );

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
            .h(px(70.0))
            .flex()
            .items_center()
            .gap(px(if compact { 8.0 } else { 12.0 }))
            .px(px(8.0))
            .py(px(7.0))
            .rounded(px(10.0))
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
                    .flex_none()
                    .w(px(thumb_width))
                    .h(px(thumb_height))
                    .rounded(px(7.0))
                    .overflow_hidden()
                    .bg(rgb(theme::bg()))
                    .child(artwork),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(theme::TYPE_CARD_TITLE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(theme::text()))
                                    .truncate()
                                    .child(title),
                            )
                            .when_some(confirmed_badge, |el, tick| el.child(tick))
                            .when_some(duplicate_badge, |el, badge| el.child(badge))
                            .when_some(state_badge, |el, badge| el.child(badge)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(if compact { 6.0 } else { 10.0 }))
                            .w_full()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_xs()
                                    .text_color(rgb(theme::text_muted()))
                                    .truncate()
                                    .child(meta_text),
                            )
                            .when(!compact, |el| el.child(source_el))
                            .child(size_cell)
                            .child(seeders_cell)
                            .child(leechers_cell),
                    ),
            )
            // Fixed-width action group: rows with fewer actions (no description
            // page, no pending check) keep the numeric columns in one column.
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .flex_none()
                    .gap(px(if compact { 4.0 } else { 6.0 }))
                    .w(px(if compact { 216.0 } else { 324.0 }))
                    .when_some(check_action, |el, action| el.child(action))
                    .child(details_button)
                    .when_some(description_button, |el, button| el.child(button))
                    .child(stream_button)
                    .child(add_button),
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
