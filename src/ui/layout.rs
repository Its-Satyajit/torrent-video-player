//! Shared logical layout measurements used by both GPUI panels and the native
//! embedded video surface geometry calculation.

/// Width of the permanent left sidebar in logical pixels.
pub const SIDEBAR_WIDTH: f32 = 216.0;

/// Height of the notification banner above the screen content.
pub const NOTIFICATION_HEIGHT: f32 = 44.0;

/// Base height of the player controls panel below the video surface (status
/// row, seek bar and transport row, including padding and gaps).
pub const PLAYER_CONTROLS_HEIGHT: f32 = 116.0;

/// Extra height for the audio/subtitle track chip row (gap + single-line chips).
pub const PLAYER_TRACKS_ROW_HEIGHT: f32 = 41.0;

/// Extra height for the external subtitle file chip row.
pub const PLAYER_FILES_ROW_HEIGHT: f32 = 41.0;

/// Extra height for the subtitle delay/size row.
pub const PLAYER_TIMING_ROW_HEIGHT: f32 = 44.0;

/// Extra height added to the player controls panel while the technical Info
/// panel is open.
pub const PLAYER_INFO_HEIGHT: f32 = 196.0;

/// Which optional rows the player controls panel currently renders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerPanelRows {
    pub tracks: bool,
    pub files: bool,
    pub timing: bool,
    pub info: bool,
}

/// Total logical height of the player controls panel for the given optional
/// rows. Shared by the GPUI panel and the native video-surface geometry so the
/// embedded video window never overlaps the controls (or leaves a gap).
pub fn player_panel_height(rows: PlayerPanelRows) -> f32 {
    PLAYER_CONTROLS_HEIGHT
        + if rows.tracks {
            PLAYER_TRACKS_ROW_HEIGHT
        } else {
            0.0
        }
        + if rows.files {
            PLAYER_FILES_ROW_HEIGHT
        } else {
            0.0
        }
        + if rows.timing {
            PLAYER_TIMING_ROW_HEIGHT
        } else {
            0.0
        }
        + if rows.info { PLAYER_INFO_HEIGHT } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_panel_height_adds_optional_rows() {
        assert_eq!(player_panel_height(PlayerPanelRows::default()), 116.0);
        let with_rows = PlayerPanelRows {
            tracks: true,
            files: true,
            timing: true,
            info: true,
        };
        assert_eq!(
            player_panel_height(with_rows),
            116.0 + 41.0 + 41.0 + 44.0 + 196.0
        );
    }
}
