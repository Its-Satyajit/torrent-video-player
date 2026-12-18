//! Shared logical layout measurements used by both GPUI panels and the native
//! embedded video surface geometry calculation.

/// Height of the horizontal top navigation bar in logical pixels.
pub const TOP_NAV_HEIGHT: f32 = 56.0;

/// Maximum width of centered content screens below the top navigation bar.
pub const MAX_CONTENT_WIDTH: f32 = 1400.0;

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

/// Number of grid columns that fit `viewport_width` (capped at
/// `MAX_CONTENT_WIDTH` minus 64 px content padding) for items at least
/// `min_item_width` wide with `gap` spacing.
pub fn responsive_columns(
    viewport_width: f32,
    min_item_width: f32,
    gap: f32,
    max_columns: u16,
) -> u16 {
    let available = (viewport_width.min(MAX_CONTENT_WIDTH) - 64.0).max(min_item_width);
    let columns = ((available + gap) / (min_item_width + gap)).floor() as u16;
    columns.clamp(1, max_columns.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responsive_columns_fits_available_width() {
        assert_eq!(responsive_columns(1400.0, 236.0, 16.0, 6), 5);
        assert_eq!(responsive_columns(1100.0, 236.0, 16.0, 6), 4);
        assert_eq!(responsive_columns(800.0, 236.0, 16.0, 6), 2);
        assert_eq!(responsive_columns(2400.0, 176.0, 16.0, 8), 7);
        assert_eq!(responsive_columns(320.0, 236.0, 16.0, 6), 1);
    }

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
