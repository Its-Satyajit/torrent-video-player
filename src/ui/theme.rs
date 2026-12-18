//! Design tokens for the GPUI shell.
//!
//! The palette follows the product design direction: dark charcoal foundation,
//! soft indigo accent, and readable primary/secondary text. Contrast ratios are
//! verified in unit tests below.

use gpui::App;
use std::borrow::Cow;

pub const BG: u32 = 0x101319;
pub const SIDEBAR: u32 = 0x171C25;
pub const SURFACE: u32 = 0x1D2430;
pub const ELEVATED: u32 = 0x293343;
pub const ACCENT: u32 = 0x8998FF;
pub const ACCENT_HOVER: u32 = 0xA3AEFF;
pub const ACCENT_ACTIVE: u32 = 0x7484E8;
pub const TEXT: u32 = 0xE7EBF3;
pub const TEXT_MUTED: u32 = 0xA0A8B7;
pub const BORDER: u32 = 0x2A3342;
pub const SELECTED_BG: u32 = 0x24304A;
pub const SUCCESS_BG: u32 = 0x1F3D33;
pub const SUCCESS: u32 = 0x6EE7B7;
pub const DANGER_BG: u32 = 0x5B1F24;
pub const DANGER_HOVER: u32 = 0x743038;
pub const DANGER_TEXT: u32 = 0xFCA5A5;
pub const WARNING_BG: u32 = 0x4A3A16;
pub const WARNING: u32 = 0xFCD34D;
pub const OVERLAY: u32 = 0x0B0E14;
pub const INK: u32 = 0x0B0E14;

/// Corner radius scale (logical pixels).
pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 10.0;
pub const RADIUS_LG: f32 = 14.0;
pub const RADIUS_XL: f32 = 18.0;

pub const FONT_UI: &str = "Inter";
pub const FONT_MONO: &str = "IBM Plex Mono";

/// Register the locally bundled UI and monospace fonts with GPUI.
///
/// Returns false when the text system rejects a font; the app still runs with
/// platform fallback fonts in that case.
pub fn load_fonts(cx: &App) -> bool {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-Medium.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/Inter-SemiBold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/IBMPlexMono-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/IBMPlexMono-Medium.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/IBMPlexMono-SemiBold.ttf").as_slice()),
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
        for background in [BG, SIDEBAR, SURFACE] {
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
    }
}
