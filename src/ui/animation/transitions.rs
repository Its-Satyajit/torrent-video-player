//! Reusable enter transitions for screens, dialogs, menus and overlays.

use super::tokens::{DIALOG_OFFSET, FAST, MENU_OFFSET, NORMAL, SCREEN, SCREEN_OFFSET, ease_out};
use gpui::{Animation, AnimationExt, AnyElement, ElementId, IntoElement, div, prelude::*, px};
use std::time::Duration;

fn fade_slide(
    id: impl Into<ElementId>,
    content: AnyElement,
    duration: Duration,
    offset_y: f32,
) -> AnyElement {
    let id = id.into();
    div()
        .child(content)
        .with_animation(
            id,
            Animation::new(duration).with_easing(ease_out()),
            move |el, delta| {
                el.opacity(delta.clamp(0.0, 1.0))
                    .relative()
                    .top(px(offset_y * (1.0 - delta)))
            },
        )
        .into_any_element()
}

/// Fade and lift a screen into place when navigating.
pub fn screen_enter(id: impl Into<ElementId>, content: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(content)
        .with_animation(
            id,
            Animation::new(SCREEN).with_easing(ease_out()),
            move |el, delta| {
                el.opacity(delta.clamp(0.0, 1.0))
                    .relative()
                    .top(px(SCREEN_OFFSET * (1.0 - delta)))
            },
        )
        .into_any_element()
}

/// Dialog and modal content entrance.
pub fn dialog_enter(id: impl Into<ElementId>, content: AnyElement) -> AnyElement {
    fade_slide(id, content, NORMAL, DIALOG_OFFSET)
}

/// Menu and popover content entrance.
pub fn menu_enter(id: impl Into<ElementId>, content: AnyElement) -> AnyElement {
    fade_slide(id, content, FAST, MENU_OFFSET)
}

/// Toast, notification and banner entrance.
pub fn notice_enter(id: impl Into<ElementId>, content: AnyElement) -> AnyElement {
    fade_slide(id, content, NORMAL, MENU_OFFSET)
}

/// Fade an overlay root without moving its layout.
pub fn overlay_fade(
    id: impl Into<ElementId>,
    content: AnyElement,
    duration: Duration,
) -> AnyElement {
    div()
        .child(content)
        .with_animation(id, Animation::new(duration), |el, delta| {
            el.opacity(delta.clamp(0.0, 1.0))
        })
        .into_any_element()
}
