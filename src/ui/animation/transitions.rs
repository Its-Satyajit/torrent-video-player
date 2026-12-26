//! Reusable enter transitions for screens, dialogs, menus and overlays.

use super::tokens::{
    DIALOG_OFFSET, FAST, MENU_OFFSET, NORMAL, PANEL, SCREEN, SCREEN_OFFSET, ease_out,
};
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

/// Simple dialog presence lifecycle: Hidden -> Entering/Visible -> Exiting -> Hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DialogPhase {
    #[default]
    Hidden,
    Entering,
    Visible,
    Exiting,
}

/// Tracks whether a dialog should render and whether it is animating out.
/// `epoch` prevents a stale exit timer from closing a dialog that was reopened.
#[derive(Clone, Debug)]
pub struct DialogPresence {
    phase: DialogPhase,
    epoch: u64,
}

impl Default for DialogPresence {
    fn default() -> Self {
        Self {
            phase: DialogPhase::Hidden,
            epoch: 0,
        }
    }
}

impl DialogPresence {
    pub fn phase(&self) -> DialogPhase {
        self.phase
    }

    pub fn is_open(&self) -> bool {
        self.phase != DialogPhase::Hidden
    }

    pub fn is_closing(&self) -> bool {
        self.phase == DialogPhase::Exiting
    }

    pub fn open(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.phase = DialogPhase::Entering;
    }

    /// Mark the dialog as exiting. Returns the epoch the exit timer must match.
    pub fn begin_close(&mut self) -> Option<u64> {
        if !self.is_open() || self.is_closing() {
            return None;
        }
        self.epoch = self.epoch.wrapping_add(1);
        self.phase = DialogPhase::Exiting;
        Some(self.epoch)
    }

    /// Finish an exit if the timer belongs to the current lifecycle.
    pub fn finish_close(&mut self, epoch: u64) -> bool {
        if self.phase == DialogPhase::Exiting && self.epoch == epoch {
            self.phase = DialogPhase::Hidden;
            true
        } else {
            false
        }
    }

    /// Close immediately (reduced motion, app navigation, or direct cleanup).
    pub fn force_close(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.phase = DialogPhase::Hidden;
    }
}

/// Simple fade transition.
pub fn fade(id: impl Into<ElementId>, content: AnyElement, duration: Duration) -> AnyElement {
    div()
        .child(content)
        .with_animation(id, Animation::new(duration), |el, delta| {
            el.opacity(delta.clamp(0.0, 1.0))
        })
        .into_any_element()
}

fn fade_translate(
    id: impl Into<ElementId>,
    content: AnyElement,
    duration: Duration,
    dx: f32,
    dy: f32,
) -> AnyElement {
    div()
        .child(content)
        .with_animation(
            id.into(),
            Animation::new(duration).with_easing(ease_out()),
            move |el, delta| {
                el.opacity(delta.clamp(0.0, 1.0))
                    .relative()
                    .left(px(dx * (1.0 - delta)))
                    .top(px(dy * (1.0 - delta)))
            },
        )
        .into_any_element()
}

/// Fade and slide from below.
pub fn fade_slide_up(id: impl Into<ElementId>, content: AnyElement) -> AnyElement {
    fade_translate(id, content, FAST, 0.0, MENU_OFFSET)
}

/// Fade and slide from above.
pub fn fade_slide_down(id: impl Into<ElementId>, content: AnyElement) -> AnyElement {
    fade_translate(id, content, FAST, 0.0, -MENU_OFFSET)
}

/// Fade and slide from the right.
pub fn fade_slide_left(id: impl Into<ElementId>, content: AnyElement) -> AnyElement {
    fade_translate(id, content, PANEL, MENU_OFFSET, 0.0)
}

/// Fade and slide from the left.
pub fn fade_slide_right(id: impl Into<ElementId>, content: AnyElement) -> AnyElement {
    fade_translate(id, content, PANEL, -MENU_OFFSET, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_presence_handles_open_exit_and_reopen() {
        let mut presence = DialogPresence::default();
        assert!(!presence.is_open());
        presence.open();
        assert_eq!(presence.phase(), DialogPhase::Entering);

        let exit_epoch = presence.begin_close().expect("starts exiting");
        assert!(presence.is_closing());

        presence.open();
        assert_eq!(presence.phase(), DialogPhase::Entering);
        assert!(
            !presence.finish_close(exit_epoch),
            "an old exit timer must not close a reopened dialog"
        );

        let exit_epoch = presence.begin_close().unwrap();
        assert!(presence.finish_close(exit_epoch));
        assert!(!presence.is_open());
    }

    #[test]
    fn dialog_presence_force_close_clears_exit() {
        let mut presence = DialogPresence::default();
        presence.open();
        let epoch = presence.begin_close().unwrap();
        presence.force_close();
        assert!(!presence.is_open());
        assert!(!presence.finish_close(epoch));
    }
}
