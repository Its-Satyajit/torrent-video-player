//! Smooth progress-fill transitions backed by GPUI springs.

use crate::ui::theme;
use gpui::{
    AnimationExt, AnyElement, ElementId, IntoElement, Motion, SpringConfig, Styled, div,
    prelude::*, px, relative, rgb,
};

/// Progress bar whose fill eases to a new fraction instead of jumping.
pub fn animated_progress_bar(id: impl Into<ElementId>, fraction: f32) -> AnyElement {
    let fraction = fraction.clamp(0.0, 1.0);
    let motion = Motion::spring(SpringConfig::new(180.0, 24.0, 1.0))
        .with_epsilon(0.001)
        .to(fraction);
    div()
        .id(id)
        .w_full()
        .h(px(6.0))
        .rounded_full()
        .border_1()
        .border_color(rgb(theme::border()))
        .bg(rgb(theme::surface_elevated()))
        .child(
            div()
                .h_full()
                .rounded_full()
                .bg(rgb(theme::accent_soft()))
                .with_spring("progress-fill", motion, |el, value| {
                    let value = value.clamp(0.0, 1.0);
                    if value > 0.0 {
                        el.w(relative(value)).min_w(px(4.0))
                    } else {
                        el.w(relative(0.0))
                    }
                }),
        )
        .into_any_element()
}
