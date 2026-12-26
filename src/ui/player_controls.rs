//! Platform-neutral auto-hide state for the player's cinematic overlays.

use crate::core::state::PlaybackStatus;
use std::time::{Duration, Instant};

/// How long pointer/keyboard inactivity is allowed while playing before the
/// controls hide.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(3);
/// Fade-out duration after the idle timeout elapses.
pub const FADE_OUT_SECS: f32 = 0.22;
/// Fade-in duration used when non-playing states force the controls back.
pub const FADE_IN_SECS: f32 = 0.12;

#[derive(Clone, Debug)]
pub struct PlayerControlsState {
    visible: bool,
    opacity: f32,
    last_activity: Instant,
    last_tick: Instant,
    pointer_over_controls: bool,
    focus_within: bool,
    menu_open: bool,
    manual_hidden: bool,
}

impl Default for PlayerControlsState {
    fn default() -> Self {
        Self::new(Instant::now())
    }
}

impl PlayerControlsState {
    pub fn new(now: Instant) -> Self {
        Self {
            visible: true,
            opacity: 1.0,
            last_activity: now,
            last_tick: now,
            pointer_over_controls: false,
            focus_within: false,
            menu_open: false,
            manual_hidden: false,
        }
    }

    /// Desired visibility (false once the idle timeout starts the fade out).
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Current overlay opacity, 0.0..=1.0.
    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    /// True while any part of the overlay should still be painted.
    pub fn is_rendered(&self) -> bool {
        self.visible || self.opacity > 0.0
    }

    /// Record pointer/keyboard activity. Reveals hidden controls immediately
    /// and returns true when the visible target changed.
    pub fn record_activity(&mut self, now: Instant) -> bool {
        self.last_activity = now;
        self.manual_hidden = false;
        if self.visible {
            false
        } else {
            self.visible = true;
            self.opacity = 1.0;
            true
        }
    }

    /// Hide the controls immediately at the user's request and keep them hidden
    /// until the next pointer or keyboard activity.
    pub fn hide_now(&mut self, now: Instant) -> bool {
        self.last_activity = now;
        self.pointer_over_controls = false;
        self.focus_within = false;
        self.menu_open = false;
        self.manual_hidden = true;
        let changed = self.visible;
        self.visible = false;
        changed
    }

    /// Keep controls visible while the pointer hovers the overlay chrome.
    pub fn set_pointer_over_controls(&mut self, over: bool, now: Instant) -> bool {
        if self.pointer_over_controls == over {
            return false;
        }
        self.pointer_over_controls = over;
        if over {
            self.last_activity = now;
        }
        true
    }

    /// Keep controls visible while keyboard focus is inside the control area,
    /// including menu items and sliders.
    pub fn set_focus_within(&mut self, within: bool, now: Instant) -> bool {
        if self.focus_within == within {
            return false;
        }
        self.focus_within = within;
        if within {
            self.last_activity = now;
        }
        true
    }

    /// Keep controls visible while a menu or popover is open.
    pub fn set_menu_open(&mut self, open: bool, now: Instant) -> bool {
        if self.menu_open == open {
            return false;
        }
        self.menu_open = open;
        if open {
            self.last_activity = now;
        }
        true
    }

    /// Reconcile visibility with playback state and input flags. `changed`
    /// indicates the caller should repaint.
    /// Whether the controls are still fading towards their target opacity.
    pub fn is_animating(&self) -> bool {
        let target = if self.visible { 1.0 } else { 0.0 };
        (self.opacity - target).abs() > 0.0001
    }

    pub fn sync(&mut self, status: PlaybackStatus, now: Instant, reduce_motion: bool) -> bool {
        let previous_visible = self.visible;
        let previous_opacity = self.opacity;
        let hold = status != PlaybackStatus::Playing
            || self.focus_within
            || self.menu_open
            || self.pointer_over_controls;
        if self.manual_hidden {
            self.visible = false;
        } else if hold {
            // Paused/opening/buffering/seeking/ended/failed/idle, focused
            // controls, open menus and hovered chrome always keep controls up
            // and reset the idle clock for when playback resumes.
            self.last_activity = now;
            if !self.visible || self.opacity < 1.0 {
                self.visible = true;
                self.opacity = 1.0;
            }
        } else if self.visible && now.saturating_duration_since(self.last_activity) >= IDLE_TIMEOUT
        {
            self.visible = false;
        }

        let target = if self.visible { 1.0 } else { 0.0 };
        let elapsed = now.saturating_duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        if reduce_motion {
            self.opacity = target;
        } else if self.opacity < target {
            self.opacity = (self.opacity + elapsed / FADE_IN_SECS).min(1.0);
        } else if self.opacity > target {
            self.opacity = (self.opacity - elapsed / FADE_OUT_SECS).max(0.0);
        }
        self.visible != previous_visible || (self.opacity - previous_opacity).abs() > 0.0001
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playing_hides_controls_after_idle_timeout() {
        let start = Instant::now();
        let mut controls = PlayerControlsState::new(start);
        assert!(controls.is_visible());
        assert!(!controls.sync(
            PlaybackStatus::Playing,
            start + Duration::from_secs(2),
            false
        ));
        assert!(controls.is_visible());
        assert!(controls.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT, false));
        assert!(!controls.is_visible());
        assert_eq!(controls.opacity(), 0.0);
    }

    #[test]
    fn activity_reveals_controls_and_restarts_timer() {
        let start = Instant::now();
        let mut controls = PlayerControlsState::new(start);
        controls.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT, false);
        assert!(!controls.is_visible());
        let active_at = start + IDLE_TIMEOUT + Duration::from_millis(500);
        assert!(controls.record_activity(active_at));
        assert!(controls.is_visible());
        assert_eq!(controls.opacity(), 1.0);
        assert!(!controls.sync(
            PlaybackStatus::Playing,
            active_at + Duration::from_millis(1500),
            false
        ));
        assert!(controls.is_visible());
        assert!(controls.sync(PlaybackStatus::Playing, active_at + IDLE_TIMEOUT, false));
        assert!(!controls.is_visible());
    }

    #[test]
    fn fade_out_is_gradual_and_respects_reduced_motion() {
        let start = Instant::now();
        let mut controls = PlayerControlsState::new(start);
        // Tick just before the timeout, then cross it a frame later.
        let mut previous = start + IDLE_TIMEOUT - Duration::from_millis(33);
        controls.sync(PlaybackStatus::Playing, previous, false);
        let now = previous + Duration::from_millis(33);
        controls.sync(PlaybackStatus::Playing, now, false);
        previous = now;
        assert!(!controls.is_visible());
        assert!(controls.opacity() > 0.0, "should fade rather than snap");
        let mut now = previous;
        for _ in 0..30 {
            now += Duration::from_millis(33);
            if !controls.sync(PlaybackStatus::Playing, now, false) {
                break;
            }
        }
        assert_eq!(controls.opacity(), 0.0);
        assert!(!controls.is_rendered());

        let mut reduced = PlayerControlsState::new(start);
        reduced.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT, true);
        assert!(!reduced.is_visible());
        assert_eq!(reduced.opacity(), 0.0);
    }

    #[test]
    fn non_playing_states_always_show_controls() {
        let start = Instant::now();
        for status in [
            PlaybackStatus::Idle,
            PlaybackStatus::Opening,
            PlaybackStatus::Buffering,
            PlaybackStatus::Paused,
            PlaybackStatus::Seeking,
            PlaybackStatus::Ended,
            PlaybackStatus::Failed,
        ] {
            let mut controls = PlayerControlsState::new(start);
            controls.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT, false);
            assert!(!controls.is_visible());
            assert!(controls.sync(status, start + IDLE_TIMEOUT, false));
            assert!(controls.is_visible(), "{status:?} must show controls");
            assert!(
                !controls.sync(status, start + IDLE_TIMEOUT * 4, false),
                "{status:?} must remain visible"
            );
        }
    }

    #[test]
    fn pausing_keeps_controls_visible_and_resuming_gets_fresh_timeout() {
        let start = Instant::now();
        let mut controls = PlayerControlsState::new(start);
        controls.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT, false);
        assert!(!controls.is_visible());
        assert!(controls.sync(PlaybackStatus::Paused, start + IDLE_TIMEOUT, false));
        assert!(controls.is_visible());
        let paused_at = start + Duration::from_secs(30);
        assert!(!controls.sync(PlaybackStatus::Paused, paused_at, false));
        assert!(controls.is_visible());
        assert!(!controls.sync(
            PlaybackStatus::Playing,
            paused_at + Duration::from_secs(2),
            false
        ));
        assert!(controls.is_visible());
        assert!(controls.sync(PlaybackStatus::Playing, paused_at + IDLE_TIMEOUT, false));
        assert!(!controls.is_visible());
    }

    #[test]
    fn manual_hide_keeps_controls_hidden_until_activity() {
        let start = Instant::now();
        let mut controls = PlayerControlsState::new(start);
        assert!(controls.hide_now(start));
        assert!(!controls.is_visible());
        controls.sync(
            PlaybackStatus::Paused,
            start + Duration::from_secs(1),
            false,
        );
        assert!(!controls.is_visible(), "manual hide wins while paused");
        controls.record_activity(start + Duration::from_secs(2));
        assert!(controls.is_visible());
        assert!(!controls.is_animating());
    }

    #[test]
    fn focus_menu_and_hover_prevent_hiding() {
        let start = Instant::now();
        let mut controls = PlayerControlsState::new(start);
        controls.set_focus_within(true, start);
        controls.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT * 2, false);
        assert!(controls.is_visible(), "focus must keep controls visible");
        assert_eq!(controls.opacity(), 1.0);

        let mut menu = PlayerControlsState::new(start);
        menu.set_menu_open(true, start);
        menu.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT * 2, false);
        assert!(menu.is_visible(), "open menu must keep controls visible");

        let mut hover = PlayerControlsState::new(start);
        hover.set_pointer_over_controls(true, start);
        hover.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT * 2, false);
        assert!(hover.is_visible(), "hover must keep controls visible");

        // Releasing the hold starts a fresh idle window.
        hover.set_pointer_over_controls(false, start + IDLE_TIMEOUT * 2);
        hover.sync(
            PlaybackStatus::Playing,
            start + IDLE_TIMEOUT * 2 + Duration::from_millis(500),
            false,
        );
        assert!(hover.is_visible());
        hover.sync(
            PlaybackStatus::Playing,
            start + IDLE_TIMEOUT * 3 + Duration::from_millis(500),
            false,
        );
        assert!(!hover.is_visible());
    }

    #[test]
    fn controls_never_hide_while_focus_is_within_even_after_timeout() {
        let start = Instant::now();
        let mut controls = PlayerControlsState::new(start);
        controls.set_focus_within(true, start);
        controls.sync(
            PlaybackStatus::Playing,
            start + Duration::from_secs(60),
            false,
        );
        assert!(controls.is_visible());
        controls.set_focus_within(false, start + Duration::from_secs(60));
        controls.sync(
            PlaybackStatus::Playing,
            start + Duration::from_secs(61),
            false,
        );
        assert!(controls.is_visible());
        controls.sync(
            PlaybackStatus::Playing,
            start + Duration::from_secs(63),
            false,
        );
        assert!(!controls.is_visible());
    }
}
