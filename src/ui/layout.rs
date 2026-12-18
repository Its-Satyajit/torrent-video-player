//! Shared logical layout measurements used by both GPUI panels and the native
//! embedded video surface geometry calculation.

/// Width of the permanent left sidebar in logical pixels.
pub const SIDEBAR_WIDTH: f32 = 216.0;

/// Height of the notification banner above the screen content.
pub const NOTIFICATION_HEIGHT: f32 = 44.0;

/// Height reserved for the player controls panel below the video surface.
pub const PLAYER_CONTROLS_HEIGHT: f32 = 168.0;

/// Extra height added to the player controls panel while the technical Info
/// panel is open.
pub const PLAYER_INFO_HEIGHT: f32 = 96.0;
