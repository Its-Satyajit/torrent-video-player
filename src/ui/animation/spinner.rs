//! Reusable rotating loading indicator. GPUI renders a repeating animation at
//! its start frame when reduced motion is enabled, which gives a static icon.

use gpui::{
    Animation, AnimationExt, AnyElement, ElementId, IntoElement, Transformation, prelude::*, px,
    radians, svg,
};
use gpui_icons::LucideIcon;
use std::time::Duration;

/// A continuously rotating loader that stops rendering frames when unmounted.
pub fn spinner(id: impl Into<ElementId>, size: f32, color: gpui::Rgba) -> AnyElement {
    const SPINNER_PERIOD: Duration = Duration::from_millis(900);
    svg()
        .path(LucideIcon::LoaderCircle.asset_path())
        .size(px(size))
        .text_color(color)
        .with_animation(
            id,
            Animation::new(SPINNER_PERIOD)
                .repeat_synced()
                .with_easing(gpui::linear),
            |el, delta| {
                el.with_transformation(Transformation::rotate(radians(
                    delta * std::f32::consts::TAU,
                )))
            },
        )
        .into_any_element()
}
