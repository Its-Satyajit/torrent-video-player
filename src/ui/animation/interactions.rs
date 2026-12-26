//! Small shared interaction feedback helpers.

use gpui::{Div, Stateful, StatefulInteractiveElement, Styled};

/// Adds a consistent pressed-opacity response to custom clickable surfaces.
/// Hover and active colors stay with the component so each surface can define
/// its own contrast while sharing the press feedback.
pub fn press_feedback(element: Stateful<Div>) -> Stateful<Div> {
    element.active(|style| style.opacity(0.82))
}
