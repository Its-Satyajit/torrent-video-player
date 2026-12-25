//! Shared GPUI-CE UI primitives for the application-wide redesign.
//!
//! Mirrors gpuicn/shadcn Nova token structure and component patterns in
//! project-owned GPUI-CE elements (see docs/adr/0008-app-wide-design-system.md).
//! Every interactive control is a keyboard tab stop with a visible focus ring
//! and uses GPUI's built-in Enter/Space keyboard click activation.

use crate::ui::theme;
use crate::ui::widgets::{icon, tooltip_text};
use gpui::{
    AnyElement, FontWeight, ObjectFit, Role, SharedString, Stateful, Toggled, div,
    linear_color_stop, linear_gradient, prelude::*, px, relative, rgb, rgba,
};
use gpui_icons::LucideIcon;
use std::path::PathBuf;

/// Make a clickable element keyboard focusable in tree order with the shared
/// visible focus ring. Call before attaching `.on_click(...)`.
/// What a media-library item can do right now: it has a live torrent to play,
/// only its stored source to restore, or nothing at all. Derived once so every
/// surface (Library card, Home card, Home hero, item dialog, series rows)
/// answers the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaItemAction {
    Playable,
    Restorable,
    Unavailable,
}

pub fn focusable(el: Stateful<gpui::Div>) -> Stateful<gpui::Div> {
    el.focusable()
        .tab_stop(true)
        .focus_visible(|style| style.border_1().border_color(rgb(theme::focus())))
}

/// Underline-style category / filter tab. Never a pill: used for compact
/// horizontal page navigation (Discover categories already follow this style).
pub fn underline_tab(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    icon_kind: Option<LucideIcon>,
) -> Stateful<gpui::Div> {
    let id = id.into();
    let id_string = id.to_string();
    let label = label.into();
    let debug_id = id_string.clone();
    let fg = if selected {
        theme::text()
    } else {
        theme::text_muted()
    };
    let mut el = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_selected(selected)
        .aria_toggled(Toggled::from(selected))
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(crate::ui::layout::CONTROL_HEIGHT))
        .px(px(4.0))
        .border_b_2()
        .border_color(if selected {
            rgb(theme::accent())
        } else {
            rgba(0x00000000)
        })
        .text_sm()
        .font_weight(if selected {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .text_color(rgb(fg))
        .cursor_pointer()
        .hover(|style| style.text_color(rgb(theme::text())));
    if let Some(icon_kind) = icon_kind {
        el = el.child(icon(icon_kind).size(px(14.0)).text_color(rgb(if selected {
            theme::accent_soft()
        } else {
            theme::text_muted()
        })));
    }
    focusable(el.child(label))
}

/// Compact segmented option used for sorting / density switches.
pub fn segmented_option(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
) -> Stateful<gpui::Div> {
    let id = id.into();
    let id_string = id.to_string();
    let label = label.into();
    let debug_id = id_string.clone();
    let mut el = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .aria_selected(selected)
        .aria_toggled(Toggled::from(selected))
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .items_center()
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(theme::RADIUS_SM))
        .border_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .child(label);
    if selected {
        el = el
            .bg(rgba(theme::control_glass_strong()))
            .backdrop_blur(px(12.0))
            .border_color(rgb(theme::accent()))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::text()));
    } else {
        el = el
            .border_color(rgba(0x00000000))
            .text_color(rgb(theme::text_muted()))
            .hover(|style| {
                style
                    .bg(rgba(theme::control_glass()))
                    .text_color(rgb(theme::text()))
            });
    }
    focusable(el)
}

/// Accessible on/off switch. The caller attaches `.on_click(...)`.
pub fn switch(id: impl Into<gpui::ElementId>, label: &str, value: bool) -> Stateful<gpui::Div> {
    let id = id.into();
    let id_string = id.to_string();
    let debug_id = id_string.clone();
    let aria = format!("{label}: {}", if value { "On" } else { "Off" });
    let track = div()
        .flex()
        .items_center()
        .when(value, |el| el.justify_end())
        .when(!value, |el| el.justify_start())
        .w(px(38.0))
        .h(px(22.0))
        .p(px(3.0))
        .rounded_full()
        .when(value, |el| el.bg(rgb(theme::accent())))
        .when(!value, |el| {
            el.bg(rgb(theme::surface_elevated()))
                .border_1()
                .border_color(rgb(theme::border()))
        })
        .child(
            div()
                .size(px(if value { 16.0 } else { 14.0 }))
                .rounded_full()
                .when(value, |el| el.bg(rgb(theme::ink())))
                .when(!value, |el| el.bg(rgb(theme::text_muted()))),
        );
    let el = div()
        .id(id)
        .role(Role::Switch)
        .aria_label(aria)
        .aria_toggled(Toggled::from(value))
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .items_center()
        .justify_center()
        .p_1()
        .rounded_full()
        .border_1()
        .border_color(rgba(0x00000000))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::surface_elevated())))
        .child(track);
    focusable(el)
}

/// Page header with title, supporting sentence and optional right-side action.
pub fn page_header(
    title_id: &'static str,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    action: Option<AnyElement>,
) -> AnyElement {
    let title = title.into();
    let subtitle = subtitle.into();
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap_4()
        .w_full()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w_0()
                .child(
                    div()
                        .id(title_id)
                        .role(Role::Heading)
                        .aria_label(title.clone())
                        .accessibility_id(title_id)
                        .debug_selector(move || title_id.to_string())
                        .text_size(px(theme::TYPE_PAGE_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child(title),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::text_muted()))
                        .child(subtitle),
                ),
        )
        .when_some(action, |el, action| el.child(action))
        .into_any_element()
}

/// Section heading row with optional supporting text and action.
pub fn section_heading(
    id: &'static str,
    title: impl Into<SharedString>,
    subtitle: Option<&'static str>,
    action: Option<AnyElement>,
) -> AnyElement {
    let title = title.into();
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(title.clone())
        .accessibility_id(id)
        .debug_selector(move || id.to_string())
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .w_full()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(theme::TYPE_SECTION_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::text()))
                        .child(title),
                )
                .when_some(subtitle, |el, subtitle| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::text_muted()))
                            .child(subtitle),
                    )
                }),
        )
        .when_some(action, |el, action| el.child(action))
        .into_any_element()
}

/// Tint pair derived from a title so a placeholder is stable for the same
/// content and follows the active theme.
fn placeholder_tints(title: &str) -> (u32, u32) {
    let hash = title.bytes().fold(11_u32, |acc, byte| {
        acc.wrapping_mul(33).wrapping_add(byte as u32)
    });
    let base = theme::placeholder_base();
    let highlight = theme::placeholder_highlight().wrapping_add((hash & 0x07) << 8);
    (highlight, base)
}

/// Wide banner backdrop shown when a hero has no artwork.
///
/// Poster placeholders centre a monogram, which reads as a stranded letter when
/// blown up to a full-width banner. The hero instead keeps the left third dark
/// for the title block and puts a large, quiet watermark on the right so the
/// empty space looks composed rather than unfinished.
pub fn hero_backdrop(title: &str, icon_kind: LucideIcon) -> AnyElement {
    let (tint, base) = placeholder_tints(title);
    div()
        .size_full()
        .relative()
        .overflow_hidden()
        .bg(linear_gradient(
            90.0,
            linear_color_stop(rgb(base), 0.0),
            linear_color_stop(rgb(tint), 1.0),
        ))
        .child(
            div()
                .absolute()
                .top_0()
                .right(px(36.0))
                .bottom_0()
                .flex()
                .items_center()
                .opacity(0.18)
                .child(
                    icon(icon_kind)
                        .size(px(200.0))
                        .text_color(rgb(theme::accent_soft())),
                ),
        )
        .into_any_element()
}

/// Designed monogram gradient shown when real artwork is unavailable.
pub fn poster_placeholder(title: &str, icon_kind: LucideIcon, large: bool) -> AnyElement {
    let mut initials = String::new();
    for word in title
        .split_whitespace()
        .filter(|word| !word.is_empty())
        .take(2)
    {
        if let Some(ch) = word.chars().find(|ch| ch.is_alphanumeric()) {
            initials.extend(ch.to_uppercase());
        }
    }
    if initials.is_empty() {
        initials.push('?');
    }
    let (top, bottom) = placeholder_tints(title);
    div()
        .size_full()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .bg(linear_gradient(
            135.0,
            linear_color_stop(rgb(top), 0.0),
            linear_color_stop(rgb(bottom), 1.0),
        ))
        .child(
            div().absolute().bottom(px(14.0)).left(px(12.0)).child(
                icon(icon_kind)
                    .size(px(if large { 18.0 } else { 14.0 }))
                    .text_color(rgb(theme::accent_soft())),
            ),
        )
        .child(
            div()
                .text_color(rgb(theme::text_muted()))
                .font_weight(FontWeight::SEMIBOLD)
                .when(large, |el| el.text_3xl())
                .when(!large, |el| el.text_2xl())
                .child(initials),
        )
        .into_any_element()
}

/// Wraps a resolved artwork path into its presentation state.
pub fn artwork_from_path(path: Option<PathBuf>) -> crate::core::state::ArtworkState {
    match path {
        Some(path) => crate::core::state::ArtworkState::Ready(path),
        None => crate::core::state::ArtworkState::Unavailable,
    }
}

/// Neutral loading block that occupies an artwork slot while thumbnail
/// generation runs. Same radius and size as the artwork it replaces, so the
/// layout never shifts.
pub fn artwork_skeleton(width: f32, height: f32, radius: f32) -> AnyElement {
    use gpui::{Animation, AnimationExt, pulsating_between};
    div()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .rounded(px(radius))
        .bg(rgba(theme::control_glass_strong()))
        .border_1()
        .border_color(rgba(theme::text_alpha(0x24)))
        .with_animation(
            gpui::ElementId::Name(gpui::SharedString::from(format!(
                "artwork_skeleton_{width}_{height}"
            ))),
            Animation::new(std::time::Duration::from_millis(1400))
                .repeat()
                .with_easing(pulsating_between(0.55, 0.9)),
            |el, delta| el.opacity(delta),
        )
        .into_any_element()
}

/// Poster-first tile used by the Library and the Home shelves: artwork on top,
/// title and one quieter metadata line directly beneath it, then the actions.
/// There is no surrounding card surface — the poster itself carries the tile.
#[allow(clippy::too_many_arguments)]
pub fn media_poster_card(
    id: impl Into<gpui::ElementId>,
    title: impl Into<SharedString>,
    meta: impl Into<SharedString>,
    badge: impl Into<SharedString>,
    poster: crate::core::state::ArtworkState,
    width: f32,
    poster_height: f32,
    progress: Option<f32>,
    actions: AnyElement,
    warning: bool,
    status_badge: Option<SharedString>,
) -> Stateful<gpui::Div> {
    let id = id.into();
    let id_string = id.to_string();
    let debug_id = id_string.clone();
    let status_debug_id = format!("{id_string}.status-badge");
    let title = title.into();
    let card_label = title.to_string();
    let has_artwork = matches!(poster, crate::core::state::ArtworkState::Ready(_));
    let preview: AnyElement = match poster {
        crate::core::state::ArtworkState::Pending => {
            artwork_skeleton(width, poster_height, theme::RADIUS_LG)
        }
        crate::core::state::ArtworkState::Unavailable => {
            poster_placeholder(&title, LucideIcon::Film, poster_height >= 220.0)
        }
        crate::core::state::ArtworkState::Ready(path) => div()
            .size_full()
            .overflow_hidden()
            .rounded(px(theme::RADIUS_LG))
            .child(
                gpui::img(path)
                    .size_full()
                    // Round the image itself: overflow_hidden on the parent
                    // does not clip image quads to the corner radius, which
                    // left square poster corners poking past the tile.
                    .rounded(px(theme::RADIUS_LG))
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
            )
            .into_any_element(),
    };
    let badge = badge.into();
    let meta = meta.into();
    let badge_bg = if has_artwork {
        rgba(theme::media_scrim(0xD9))
    } else {
        rgba(theme::with_alpha(theme::bg(), 0xF2))
    };
    let badge_border = if has_artwork {
        rgba(theme::media_alpha(0x33))
    } else {
        rgba(theme::subtle_border())
    };
    let badge_fg = if has_artwork {
        rgb(theme::MEDIA_TEXT)
    } else {
        rgb(theme::text())
    };
    let progress_track = if has_artwork {
        rgba(theme::media_scrim(0xA6))
    } else {
        rgb(theme::surface_elevated())
    };
    let progress_fill = if has_artwork {
        rgb(theme::MEDIA_ACCENT)
    } else {
        rgb(theme::accent())
    };
    div()
        .id(id)
        .role(Role::Group)
        .aria_label(card_label)
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .flex_col()
        .gap(px(theme::SPACE_2))
        .flex_shrink_0()
        .w(px(width))
        .child(
            div()
                .relative()
                .w_full()
                .h(px(poster_height))
                .rounded(px(theme::RADIUS_LG))
                .overflow_hidden()
                .bg(rgb(theme::elevated()))
                .border_1()
                .border_color(if warning {
                    rgba(theme::warning_alpha(0x80))
                } else {
                    rgba(theme::subtle_border())
                })
                .hover(|style| {
                    style.border_color(if warning {
                        rgba(theme::warning_alpha(0xCC))
                    } else {
                        rgba(theme::accent_alpha(0x80))
                    })
                })
                .child(preview)
                .child(
                    div().absolute().top(px(8.0)).left(px(8.0)).flex().child(
                        div()
                            .px(px(7.0))
                            .py(px(3.0))
                            .rounded(px(theme::RADIUS_SM))
                            .bg(badge_bg)
                            .border_1()
                            .border_color(badge_border)
                            .text_size(px(theme::TYPE_CAPTION))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(badge_fg)
                            .child(badge.clone()),
                    ),
                )
                .when_some(status_badge, |el, status| {
                    let debug_status = status_debug_id.clone();
                    let status_label = status.to_string();
                    el.child(
                        div()
                            .id(status_debug_id.clone())
                            .role(Role::Status)
                            .aria_label(status_label)
                            .accessibility_id(status_debug_id.clone())
                            .debug_selector(move || debug_status.clone())
                            .absolute()
                            .top(px(8.0))
                            .right(px(8.0))
                            .px(px(7.0))
                            .py(px(3.0))
                            .rounded(px(theme::RADIUS_SM))
                            .bg(badge_bg)
                            .border_1()
                            .border_color(badge_border)
                            .text_size(px(theme::TYPE_CAPTION))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if has_artwork {
                                rgb(theme::MEDIA_ACCENT)
                            } else {
                                rgb(theme::accent())
                            })
                            .child(status),
                    )
                })
                .when_some(progress, |el, fraction| {
                    el.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(4.0))
                            .bg(progress_track)
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(fraction.clamp(0.0, 1.0)))
                                    .bg(progress_fill),
                            ),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .w_full()
                .min_w_0()
                .child(
                    // Reserve two lines so a one-line title and a two-line
                    // title keep the metadata and actions on the same baseline
                    // across a row of tiles.
                    div()
                        .line_clamp(2)
                        .min_h(px(36.0))
                        .text_size(px(theme::TYPE_BODY))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(theme::text()))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(theme::TYPE_CAPTION))
                        .text_color(rgb(theme::text_muted()))
                        .truncate()
                        .child(meta),
                ),
        )
        .child(actions)
}

/// Footer row for a poster card: the labelled primary action stays on the left
/// and secondary actions become quiet icon buttons on the right, so a card in
/// a grid keeps one compact footer row instead of a stacked button per action
/// and every card in the row keeps the same height.
pub fn card_action_row(primary: Option<AnyElement>, secondary: Vec<AnyElement>) -> AnyElement {
    // Actions sit together under the tile's title so they read as part of the
    // item instead of a floating icon at the far edge.
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .w_full()
        // Every tile keeps the same action-row height, even when an item shows
        // a text state instead of a button.
        .min_h(px(28.0))
        .when_some(primary, |el, primary| el.child(primary))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(2.0))
                .flex_none()
                .children(secondary),
        )
        .into_any_element()
}

/// Quiet icon action used in a poster-card footer (Details, Pause, Remove...).
/// Keeps the row tidy; the accessible name and tooltip carry the action, so an
/// icon never has to be guessed. Destructive actions take the danger colour.
pub fn card_icon_action(
    id: impl Into<gpui::ElementId>,
    label: &str,
    icon_kind: LucideIcon,
    destructive: bool,
) -> Stateful<gpui::Div> {
    let id = id.into();
    let id_string = id.to_string();
    let debug_id = id_string.clone();
    let fg = if destructive {
        theme::danger_text()
    } else {
        theme::text_muted()
    };
    let hover_border = if destructive {
        theme::danger_alpha(0x66)
    } else {
        theme::accent_alpha(0x66)
    };
    focusable(
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .accessibility_id(id_string)
            .debug_selector(move || debug_id)
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .size(px(28.0))
            .rounded(px(theme::RADIUS_MD))
            .border_1()
            .border_color(rgba(theme::subtle_border()))
            .bg(rgba(theme::control_glass()))
            .cursor_pointer()
            .hover(move |style| {
                style
                    .bg(rgb(theme::surface_elevated()))
                    .border_color(rgba(hover_border))
            })
            .tooltip(tooltip_text(label.to_string()))
            .child(icon(icon_kind).size(px(14.0)).text_color(rgb(fg))),
    )
}

/// The primary action of a poster-card footer. Compactly sized so a card that
/// also needs three icon actions still fits one row at the narrowest grid width
/// (spec §9.3); the label and action are the same as the page-level button.
pub fn card_primary_action(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    icon_kind: LucideIcon,
) -> Stateful<gpui::Div> {
    let id = id.into();
    let id_string = id.to_string();
    let label = label.into();
    let debug_id = id_string.clone();
    focusable(
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label.clone())
            .accessibility_id(id_string)
            .debug_selector(move || debug_id)
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .gap(px(5.0))
            .h(px(28.0))
            .px(px(9.0))
            .rounded(px(theme::RADIUS_MD))
            .bg(rgba(theme::with_alpha(theme::accent(), 0xE0)))
            .backdrop_blur(px(12.0))
            .text_size(px(theme::TYPE_LABEL))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(theme::ink()))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::accent_hover())))
            .active(|style| style.bg(rgb(theme::accent_active())))
            .child(
                icon(icon_kind)
                    .size(px(12.0))
                    .flex_none()
                    .text_color(rgb(theme::ink())),
            )
            .child(label),
    )
}

/// Small icon action button with an accessible label.
pub fn icon_button(
    id: impl Into<gpui::ElementId>,
    label: &str,
    icon_kind: LucideIcon,
    selected: bool,
) -> Stateful<gpui::Div> {
    let id = id.into();
    let id_string = id.to_string();
    let debug_id = id_string.clone();
    let fg = if selected {
        theme::accent_soft()
    } else {
        theme::text_muted()
    };
    let mut el = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .aria_selected(selected)
        .aria_toggled(Toggled::from(selected))
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(crate::ui::layout::CONTROL_HEIGHT))
        .rounded(px(theme::RADIUS_MD))
        .border_1()
        .border_color(rgba(0x00000000))
        .cursor_pointer()
        .text_color(rgb(fg))
        .hover(|style| {
            style
                .bg(rgb(theme::surface_elevated()))
                .text_color(rgb(theme::text()))
        })
        .tooltip(tooltip_text(label.to_string()))
        .child(icon(icon_kind).size(px(17.0)).text_color(rgb(fg)));
    if selected {
        el = el
            .bg(rgb(theme::selected_bg()))
            .border_color(rgba(theme::accent_alpha(0x66)));
    }
    focusable(el)
}

/// Quiet inline text action (no fill until hovered).
pub fn text_action(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    icon_kind: Option<LucideIcon>,
) -> Stateful<gpui::Div> {
    let id = id.into();
    let id_string = id.to_string();
    let label = label.into();
    let debug_id = id_string.clone();
    let mut el = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .accessibility_id(id_string)
        .debug_selector(move || debug_id)
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(30.0))
        .px(px(9.0))
        .rounded(px(theme::RADIUS_MD))
        .border_1()
        .border_color(rgba(0x00000000))
        .text_sm()
        .text_color(rgb(theme::text_muted()))
        .cursor_pointer()
        .hover(|style| {
            style
                .bg(rgb(theme::surface_elevated()))
                .text_color(rgb(theme::text()))
        });
    if let Some(icon_kind) = icon_kind {
        el = el.child(icon(icon_kind).size(px(14.0)));
    }
    focusable(el.child(label))
}

/// Dividers for grouped rows/sections.
pub fn divider() -> impl IntoElement {
    div().w_full().h(px(1.0)).bg(rgba(theme::subtle_border()))
}
