//! Platform-neutral auto-hide state for the player controls panel.

use crate::core::state::PlaybackStatus;
use std::time::{Duration, Instant};

/// How long mouse/keyboard inactivity is allowed while playing before the
/// controls panel hides.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone, Debug)]
pub struct PlayerControlsState {
    visible: bool,
    last_activity: Instant,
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
            last_activity: now,
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Record pointer/keyboard activity. Returns true when visibility changed.
    pub fn record_activity(&mut self, now: Instant) -> bool {
        self.last_activity = now;
        if self.visible {
            false
        } else {
            self.visible = true;
            true
        }
    }

    /// Reconcile visibility with playback state. Returns true when visibility
    /// changed (so the caller can request a repaint).
    pub fn sync(&mut self, status: PlaybackStatus, now: Instant) -> bool {
        if status != PlaybackStatus::Playing {
            // Paused/opening/buffering/seeking/ended/failed/idle always show
            // controls, and keep the idle clock fresh for when playback starts.
            self.last_activity = now;
            if self.visible {
                false
            } else {
                self.visible = true;
                true
            }
        } else if self.visible && now.saturating_duration_since(self.last_activity) >= IDLE_TIMEOUT
        {
            self.visible = false;
            true
        } else {
            false
        }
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
        assert!(!controls.sync(PlaybackStatus::Playing, start + Duration::from_secs(2)));
        assert!(controls.is_visible());
        assert!(controls.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT));
        assert!(!controls.is_visible());
    }

    #[test]
    fn activity_reveals_controls_and_restarts_timer() {
        let start = Instant::now();
        let mut controls = PlayerControlsState::new(start);
        controls.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT);
        assert!(!controls.is_visible());
        let active_at = start + IDLE_TIMEOUT + Duration::from_millis(500);
        assert!(controls.record_activity(active_at));
        assert!(controls.is_visible());
        assert!(!controls.sync(
            PlaybackStatus::Playing,
            active_at + Duration::from_millis(1500)
        ));
        assert!(controls.is_visible());
        assert!(controls.sync(PlaybackStatus::Playing, active_at + IDLE_TIMEOUT));
        assert!(!controls.is_visible());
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
            controls.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT);
            assert!(!controls.is_visible());
            assert!(controls.sync(status, start + IDLE_TIMEOUT));
            assert!(controls.is_visible(), "{status:?} must show controls");
            assert!(
                !controls.sync(status, start + IDLE_TIMEOUT * 4),
                "{status:?} must remain visible"
            );
        }
    }

    #[test]
    fn pausing_keeps_controls_visible_and_resuming_gets_fresh_timeout() {
        let start = Instant::now();
        let mut controls = PlayerControlsState::new(start);
        controls.sync(PlaybackStatus::Playing, start + IDLE_TIMEOUT);
        assert!(!controls.is_visible());
        assert!(controls.sync(PlaybackStatus::Paused, start + IDLE_TIMEOUT));
        assert!(controls.is_visible());
        let paused_at = start + Duration::from_secs(30);
        assert!(!controls.sync(PlaybackStatus::Paused, paused_at));
        assert!(controls.is_visible());
        assert!(!controls.sync(PlaybackStatus::Playing, paused_at + Duration::from_secs(2)));
        assert!(controls.is_visible());
        assert!(controls.sync(PlaybackStatus::Playing, paused_at + IDLE_TIMEOUT));
        assert!(!controls.is_visible());
    }
}
