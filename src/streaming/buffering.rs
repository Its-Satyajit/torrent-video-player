use crate::core::state::PlaybackStatus;

/// Coarse buffering model derived from media-engine state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferingState {
    Idle,
    Loading,
    Buffering,
    Ready,
    Ended,
    Failed,
}

/// Map engine facts into the explicit `PlaybackStatus` state machine.
///
/// Facts come from actual player events (`file-loaded`, `paused-for-cache`,
/// `seeking`, `pause`, `end-file`), never from the fact that a button was clicked.
pub fn derive_playback_status(
    current: PlaybackStatus,
    file_loaded: bool,
    paused_for_cache: bool,
    seeking: bool,
    paused: bool,
    ended: bool,
    failed: bool,
) -> PlaybackStatus {
    if failed {
        return PlaybackStatus::Failed;
    }
    if ended {
        return PlaybackStatus::Ended;
    }
    if !file_loaded {
        return match current {
            PlaybackStatus::Idle
            | PlaybackStatus::Failed
            | PlaybackStatus::Ended
            | PlaybackStatus::Opening
            | PlaybackStatus::Seeking => current,
            _ => PlaybackStatus::Opening,
        };
    }
    if seeking {
        return PlaybackStatus::Seeking;
    }
    if paused_for_cache {
        return PlaybackStatus::Buffering;
    }
    if paused {
        return PlaybackStatus::Paused;
    }
    PlaybackStatus::Playing
}

pub fn buffering_state_for(status: PlaybackStatus) -> BufferingState {
    match status {
        PlaybackStatus::Idle => BufferingState::Idle,
        PlaybackStatus::Opening => BufferingState::Loading,
        PlaybackStatus::Buffering => BufferingState::Buffering,
        PlaybackStatus::Playing | PlaybackStatus::Paused | PlaybackStatus::Seeking => {
            BufferingState::Ready
        }
        PlaybackStatus::Ended => BufferingState::Ended,
        PlaybackStatus::Failed => BufferingState::Failed,
    }
}

pub fn status_label_for_buffering(status: PlaybackStatus) -> &'static str {
    match status {
        PlaybackStatus::Opening => "Loading media...",
        PlaybackStatus::Buffering => "Buffering - waiting for torrent pieces...",
        PlaybackStatus::Seeking => "Seeking...",
        PlaybackStatus::Playing => "Playing",
        PlaybackStatus::Paused => "Paused",
        PlaybackStatus::Ended => "Playback finished",
        PlaybackStatus::Failed => "Playback failed",
        PlaybackStatus::Idle => "No media loaded",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_explicit_states() {
        assert_eq!(
            derive_playback_status(
                PlaybackStatus::Idle,
                false,
                false,
                false,
                false,
                false,
                false
            ),
            PlaybackStatus::Idle
        );
        assert_eq!(
            derive_playback_status(
                PlaybackStatus::Opening,
                true,
                true,
                false,
                false,
                false,
                false
            ),
            PlaybackStatus::Buffering
        );
        assert_eq!(
            derive_playback_status(
                PlaybackStatus::Playing,
                true,
                false,
                true,
                false,
                false,
                false
            ),
            PlaybackStatus::Seeking
        );
        assert_eq!(
            derive_playback_status(
                PlaybackStatus::Seeking,
                true,
                false,
                false,
                false,
                false,
                false
            ),
            PlaybackStatus::Playing
        );
        assert_eq!(
            derive_playback_status(
                PlaybackStatus::Playing,
                true,
                false,
                false,
                true,
                false,
                false
            ),
            PlaybackStatus::Paused
        );
        assert_eq!(
            derive_playback_status(
                PlaybackStatus::Playing,
                true,
                false,
                false,
                false,
                true,
                false
            ),
            PlaybackStatus::Ended
        );
        assert_eq!(
            derive_playback_status(
                PlaybackStatus::Playing,
                true,
                false,
                false,
                false,
                false,
                true
            ),
            PlaybackStatus::Failed
        );
    }
}
