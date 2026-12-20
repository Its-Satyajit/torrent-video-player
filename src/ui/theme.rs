//! Design tokens for the GPUI shell.
//!
//! The palette follows the product design direction: dark charcoal foundation,
//! soft indigo accent, and readable primary/secondary text. Contrast ratios are
//! verified in unit tests below.

use gpui::App;
use std::borrow::Cow;

// Application-wide streaming palette shared by the shell, pages and Discover.
pub const BG: u32 = 0x0B0B0F;
pub const ELEVATED: u32 = 0x111116;
pub const SURFACE: u32 = 0x18181F;
pub const SURFACE_ELEVATED: u32 = 0x202029;
pub const SURFACE_HOVER: u32 = 0x262632;
pub const ACCENT: u32 = 0x8B5CF6;
pub const ACCENT_HOVER: u32 = 0x9D74F8;
pub const ACCENT_ACTIVE: u32 = 0x7C4DE8;
pub const ACCENT_SOFT: u32 = 0xA78BFA;
pub const FOCUS: u32 = 0xA78BFA;
pub const TEXT: u32 = 0xF5F5F7;
pub const TEXT_MUTED: u32 = 0x92929F;
pub const BORDER: u32 = 0x26262F;
/// Subtle 8% white border: `rgba(255,255,255,0.08)`.
pub const SUBTLE_BORDER: u32 = 0xFFFFFF14;
pub const SELECTED_BG: u32 = 0x241C3A;
pub const ACCENT_TINT: u32 = 0x8B5CF626;
pub const SUCCESS_BG: u32 = 0x143326;
pub const SUCCESS: u32 = 0x6EE7B7;
pub const DANGER_BG: u32 = 0x3A1A21;
pub const DANGER_HOVER: u32 = 0x4D222C;
pub const DANGER_TEXT: u32 = 0xFCA5A5;
pub const WARNING_BG: u32 = 0x3A2E16;
pub const WARNING: u32 = 0xFCD34D;
pub const OVERLAY: u32 = 0x08080C;
pub const INK: u32 = 0x0B0B0F;

/// Corner radius scale (logical pixels).
// Cinematic player tokens (mirrors gpuicn's shadcn/Nova surface hierarchy in
// the project's GPUI-CE theme; see docs/adr/0007-player-overlays-and-gpuicn.md).
pub const PLAYER_BG: u32 = 0x08080C;
pub const PLAYER_ELEVATED: u32 = 0x111116;
pub const PLAYER_SURFACE: u32 = 0x191920;
pub const PLAYER_TEXT: u32 = 0xF5F5F7;
pub const PLAYER_TEXT_MUTED: u32 = 0x92929F;
pub const PLAYER_ACCENT: u32 = 0x8B5CF6;
pub const PLAYER_PROGRESS_TRACK: u32 = 0x44444E;
pub const PLAYER_PROGRESS_FILL: u32 = 0xA78BFA;
/// Downloaded-but-not-yet-played span inside the seek bar (YouTube-style).
pub const PLAYER_PROGRESS_BUFFERED: u32 = 0x6A617F;
pub const PLAYER_FOCUS: u32 = 0xA78BFA;
pub const PLAYER_BORDER: u32 = 0xFFFFFF14;
pub const PLAYER_HOVER: u32 = 0xFFFFFF1A;
pub const PLAYER_SELECTED: u32 = 0x8B5CF626;

/// Corner radius scale (logical pixels).
pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 10.0;
pub const RADIUS_LG: f32 = 14.0;
pub const RADIUS_XL: f32 = 18.0;

pub const FONT_UI: &str = "Geist";
pub const FONT_MONO: &str = "Geist Mono";

/// Register the locally bundled UI and monospace fonts with GPUI.
///
/// Returns false when the text system rejects a font; the app still runs with
/// platform fallback fonts in that case.
pub fn load_fonts(cx: &App) -> bool {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/Geist-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Geist-Medium.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Geist-SemiBold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/GeistMono-Regular.ttf").as_slice()),
    ];
    match cx.text_system().add_fonts(fonts) {
        Ok(()) => true,
        Err(error) => {
            crate::logging::log("ui", format!("failed to load application fonts: {error:#}"));
            tracing::warn!("failed to load application fonts: {error:#}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(hex: u32) -> f64 {
        let channel = |shift: u32| {
            let value = ((hex >> shift) & 0xFF) as f64 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (lighter, darker) = {
            let (la, lb) = (luminance(a), luminance(b));
            if la >= lb { (la, lb) } else { (lb, la) }
        };
        (lighter + 0.05) / (darker + 0.05)
    }

    #[test]
    fn palette_meets_wcag_aa_contrast() {
        for background in [BG, ELEVATED, SURFACE, SURFACE_ELEVATED] {
            assert!(
                contrast(TEXT, background) >= 7.0,
                "primary text on {background:#x} should exceed AAA"
            );
            assert!(
                contrast(TEXT_MUTED, background) >= 4.5,
                "secondary text on {background:#x} should meet AA"
            );
        }
        assert!(
            contrast(INK, ACCENT) >= 4.5,
            "dark ink on accent button should meet AA"
        );
        assert!(
            contrast(TEXT, DANGER_BG) >= 4.5,
            "danger button text should meet AA"
        );
        for background in [PLAYER_BG, PLAYER_ELEVATED, PLAYER_SURFACE] {
            assert!(
                contrast(PLAYER_TEXT, background) >= 7.0,
                "player primary text on {background:#x} should exceed AAA"
            );
            assert!(
                contrast(PLAYER_TEXT_MUTED, background) >= 4.5,
                "player secondary text on {background:#x} should meet AA"
            );
        }
        assert!(
            contrast(PLAYER_PROGRESS_FILL, PLAYER_BG) >= 4.5,
            "player progress fill should be visible on the canvas"
        );
    }
}
