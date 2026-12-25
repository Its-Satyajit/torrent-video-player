//! Shared logical layout measurements used by both GPUI panels and the native
//! embedded video surface geometry calculation.

/// Height of the horizontal top navigation bar in logical pixels.
///
/// Legacy measurement: the shell now uses [`SIDEBAR_WIDTH`] and
/// [`CONTEXT_BAR_HEIGHT`]. Kept because the embedded player surface geometry
/// (`playback::render_surface`) still reads it.
pub const TOP_NAV_HEIGHT: f32 = 56.0;

/// Width of the persistent left navigation rail in logical pixels.
pub const SIDEBAR_WIDTH: f32 = 232.0;

/// Width of the collapsed, icon-only navigation rail in logical pixels.
pub const SIDEBAR_COLLAPSED_WIDTH: f32 = 64.0;

/// Height of the workspace context bar that carries the global actions.
pub const CONTEXT_BAR_HEIGHT: f32 = 52.0;

/// Horizontal padding on either side of full-width page content. Every page
/// shares it so the left edge of the content column does not shift when the
/// user switches screens.
pub const CONTENT_PADDING_X: f32 = 32.0;

/// Vertical padding above and below full-width page content.
pub const CONTENT_PADDING_Y: f32 = 28.0;

/// Page padding in the compact (narrow window) layout, applied on both axes.
pub const CONTENT_PADDING_COMPACT: f32 = 16.0;

/// Gap between the sections of a page (spec 22.2: 28–32 px).
pub const SECTION_GAP: f32 = 28.0;

/// Gap between cards in a grid or shelf.
pub const CARD_GAP: f32 = 20.0;

/// Height divided by width for every poster tile (2:3 artwork).
pub const POSTER_RATIO: f32 = 1.5;

/// Height of a standard data row (Discover results). Downloads and History
/// take the same measure once they are redesigned.
pub const ROW_HEIGHT: f32 = 68.0;

/// Gap between the columns of a comparison row.
pub const COLUMN_GAP: f32 = 12.0;

/// Height of a standard control (buttons, inputs, segmented options).
pub const CONTROL_HEIGHT: f32 = 36.0;

/// Poster tile size for a given column width, locked to `POSTER_RATIO`.
pub fn poster_height(width: f32) -> f32 {
    (width * POSTER_RATIO).round()
}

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

/// Number of grid columns that fit `viewport_width` (minus the
/// `CONTENT_PADDING_X` gutters) for items at least `min_item_width` wide with
/// `gap` spacing.
pub fn responsive_columns(
    viewport_width: f32,
    min_item_width: f32,
    gap: f32,
    max_columns: u16,
) -> u16 {
    let available = (viewport_width - CONTENT_PADDING_X * 2.0).max(min_item_width);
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
        assert_eq!(responsive_columns(2400.0, 176.0, 16.0, 8), 8);
        assert_eq!(responsive_columns(320.0, 236.0, 16.0, 6), 1);
    }

    #[test]
    fn responsive_columns_uses_the_shared_content_gutter() {
        // 236 px items with 16 px gaps fit five to a row across the content
        // width once the shared gutters are removed.
        let available = 1400.0 - CONTENT_PADDING_X * 2.0;
        assert_eq!(available, 1400.0 - 32.0 * 2.0);
        assert_eq!(responsive_columns(1400.0, 236.0, 16.0, 8), 5);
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
