//! Semantic color tokens for the GPUI shell.
//!
//! Colours are role-based (background, surface, text, border, action, focus,
//! status) and resolve at runtime from the platform light/dark appearance.
//! Both palettes are verified for WCAG AA contrast in the unit tests below.

use gpui::{App, WindowAppearance};
use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};

static DARK_MODE: AtomicBool = AtomicBool::new(true);

/// Whether the active palette is the dark one.
pub fn is_dark() -> bool {
    DARK_MODE.load(Ordering::Relaxed)
}

/// Select the light or dark palette.
pub fn set_dark(dark: bool) {
    DARK_MODE.store(dark, Ordering::Relaxed);
}

/// Follow the platform window appearance (light/dark and vibrant variants).
pub fn follow_appearance(appearance: WindowAppearance) {
    set_dark(matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    ));
}

/// One complete semantic palette. Light and dark are authored separately.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: u32,
    pub elevated: u32,
    pub surface: u32,
    pub surface_elevated: u32,
    pub surface_hover: u32,
    pub accent: u32,
    pub accent_hover: u32,
    pub accent_active: u32,
    pub accent_soft: u32,
    pub focus: u32,
    pub text: u32,
    pub text_muted: u32,
    pub border: u32,
    pub subtle_border: u32,
    pub selected_bg: u32,
    pub accent_tint: u32,
    pub ink: u32,
    pub success_bg: u32,
    pub success: u32,
    pub danger_bg: u32,
    pub danger_hover: u32,
    pub danger_text: u32,
    pub warning_bg: u32,
    pub warning: u32,
    pub overlay: u32,
    pub link: u32,
    pub placeholder_highlight: u32,
    pub placeholder_base: u32,
    pub player_bg: u32,
    pub player_elevated: u32,
    pub player_surface: u32,
    pub player_text: u32,
    pub player_text_muted: u32,
    pub player_accent: u32,
    pub player_progress_track: u32,
    pub player_progress_fill: u32,
    pub player_progress_buffered: u32,
    pub player_focus: u32,
    pub player_border: u32,
    pub player_hover: u32,
    pub player_selected: u32,
    // Glassmorphism surface tokens (spec §5.3): translucent fills + modal scrim.
    pub glass: u32,
    pub glass_strong: u32,
    pub scrim: u32,
    pub info: u32,
}

impl Palette {
    /// Ocean-inspired light palette: white canvas, slate surfaces, blue action.
    pub const fn light() -> Self {
        Self {
            bg: 0xF3F5F9,
            elevated: 0xEAEFF6,
            surface: 0xFFFFFF,
            surface_elevated: 0xFFFFFF,
            surface_hover: 0xE4EAF3,
            accent: 0x171B22,
            accent_hover: 0x2A2F38,
            accent_active: 0x0E1116,
            accent_soft: 0x2A2F38,
            focus: 0x171B22,
            text: 0x182235,
            text_muted: 0x48566D,
            border: 0x788699,
            subtle_border: 0xE4E9F0FF,
            selected_bg: 0xE7EAEF,
            accent_tint: 0x171B2226,
            ink: 0xFFFFFF,
            success_bg: 0xDCFCE7,
            success: 0x16764F,
            danger_bg: 0xFEE2E2,
            danger_hover: 0xFECACA,
            danger_text: 0xB42332,
            warning_bg: 0xFEF3C7,
            warning: 0x96600B,
            overlay: 0xFBFCFE,
            link: 0x171B22,
            placeholder_highlight: 0xE9EDFF,
            placeholder_base: 0xE4E9F0,
            // The cinematic player overlays arbitrary video, so its chrome
            // keeps a dark media palette in both app appearances.
            player_bg: 0x080E1A,
            player_elevated: 0x0F1A2E,
            player_surface: 0x16213A,
            player_text: 0xF1F5F9,
            player_text_muted: 0xA3B1C6,
            player_accent: 0xF2F4F8,
            player_progress_track: 0x5A6270,
            player_progress_fill: 0xF2F4F8,
            player_progress_buffered: 0x4A5261,
            player_focus: 0xF2F4F8,
            player_border: 0xF1F5F91F,
            player_hover: 0xFFFFFF1A,
            player_selected: 0xF2F4F826,
            glass: 0xFFFFFF99,
            glass_strong: 0xFFFFFFB3,
            scrim: 0x121B2A61,
            info: 0x3B4757,
        }
    }

    /// Monochrome dark palette: near-black canvas, translucent dark surfaces
    /// and a white accent used for primary actions.
    pub const fn dark() -> Self {
        Self {
            bg: 0x0B0E13,
            elevated: 0x101419,
            surface: 0x151A21,
            surface_elevated: 0x1C222B,
            surface_hover: 0x252C37,
            accent: 0xF2F4F8,
            accent_hover: 0xE4E8EF,
            accent_active: 0xD3D8E1,
            accent_soft: 0xE6E9EF,
            focus: 0xF2F4F8,
            text: 0xF5F7FA,
            text_muted: 0xB8BEC9,
            border: 0x6E7787,
            subtle_border: 0x232A34FF,
            selected_bg: 0x222933,
            accent_tint: 0xF2F4F826,
            ink: 0x0B0E13,
            success_bg: 0x123326,
            success: 0x65D6A0,
            danger_bg: 0x3A1A21,
            danger_hover: 0x4D222C,
            danger_text: 0xFF7D86,
            warning_bg: 0x3A2E16,
            warning: 0xF1BD70,
            overlay: 0x1A2029,
            link: 0xE4E8EF,
            placeholder_highlight: 0x1E242D,
            placeholder_base: 0x11151B,
            player_bg: 0x080E1A,
            player_elevated: 0x0F1A2E,
            player_surface: 0x16213A,
            player_text: 0xF1F5F9,
            player_text_muted: 0xA3B1C6,
            player_accent: 0xF2F4F8,
            player_progress_track: 0x5A6270,
            player_progress_fill: 0xF2F4F8,
            player_progress_buffered: 0x4A5261,
            player_focus: 0xF2F4F8,
            player_border: 0xF1F5F91F,
            player_hover: 0xFFFFFF1A,
            player_selected: 0xF2F4F826,
            glass: 0x10141A80,
            glass_strong: 0x0D1116AD,
            scrim: 0x00000094,
            info: 0xA8B4C4,
        }
    }

    pub const fn is_light(&self) -> bool {
        self.surface == 0xFFFFFF
    }
}

const LIGHT: Palette = Palette::light();
const DARK: Palette = Palette::dark();

/// The active palette snapshot.
pub fn palette() -> &'static Palette {
    if is_dark() { &DARK } else { &LIGHT }
}

/// Pack an opaque `0xRRGGBB` color with an alpha byte into `0xRRGGBBAA`.
pub const fn with_alpha(rgb: u32, alpha: u8) -> u32 {
    ((rgb & 0x00FF_FFFF) << 8) | alpha as u32
}

// Semantic role accessors. Callers use these instead of literal color values.
pub fn bg() -> u32 {
    palette().bg
}
pub fn elevated() -> u32 {
    palette().elevated
}
pub fn surface() -> u32 {
    palette().surface
}
pub fn surface_elevated() -> u32 {
    palette().surface_elevated
}
pub fn surface_hover() -> u32 {
    palette().surface_hover
}
pub fn accent() -> u32 {
    palette().accent
}
pub fn accent_hover() -> u32 {
    palette().accent_hover
}
pub fn accent_active() -> u32 {
    palette().accent_active
}
pub fn accent_soft() -> u32 {
    palette().accent_soft
}
pub fn focus() -> u32 {
    palette().focus
}
pub fn text() -> u32 {
    palette().text
}
pub fn text_muted() -> u32 {
    palette().text_muted
}
pub fn border() -> u32 {
    palette().border
}
pub fn subtle_border() -> u32 {
    palette().subtle_border
}
pub fn selected_bg() -> u32 {
    palette().selected_bg
}
pub fn accent_tint() -> u32 {
    palette().accent_tint
}
pub fn ink() -> u32 {
    palette().ink
}
pub fn success_bg() -> u32 {
    palette().success_bg
}
pub fn success() -> u32 {
    palette().success
}
pub fn danger_bg() -> u32 {
    palette().danger_bg
}
pub fn danger_hover() -> u32 {
    palette().danger_hover
}
pub fn danger_text() -> u32 {
    palette().danger_text
}
pub fn warning_bg() -> u32 {
    palette().warning_bg
}
pub fn warning() -> u32 {
    palette().warning
}
pub fn overlay() -> u32 {
    palette().overlay
}
pub fn link() -> u32 {
    palette().link
}
pub fn placeholder_highlight() -> u32 {
    palette().placeholder_highlight
}
pub fn placeholder_base() -> u32 {
    palette().placeholder_base
}

pub fn player_bg() -> u32 {
    palette().player_bg
}
pub fn player_elevated() -> u32 {
    palette().player_elevated
}
pub fn player_surface() -> u32 {
    palette().player_surface
}
pub fn player_text() -> u32 {
    palette().player_text
}
pub fn player_text_muted() -> u32 {
    palette().player_text_muted
}
pub fn player_accent() -> u32 {
    palette().player_accent
}
pub fn player_progress_track() -> u32 {
    palette().player_progress_track
}
pub fn player_progress_fill() -> u32 {
    palette().player_progress_fill
}
pub fn player_progress_buffered() -> u32 {
    palette().player_progress_buffered
}
pub fn player_focus() -> u32 {
    palette().player_focus
}
pub fn player_border() -> u32 {
    palette().player_border
}
pub fn player_hover() -> u32 {
    palette().player_hover
}
pub fn player_selected() -> u32 {
    palette().player_selected
}

// Alpha variants for tints, borders and scrims derived from semantic roles.
pub fn accent_alpha(alpha: u8) -> u32 {
    with_alpha(accent(), alpha)
}
pub fn text_alpha(alpha: u8) -> u32 {
    with_alpha(text(), alpha)
}
pub fn danger_alpha(alpha: u8) -> u32 {
    with_alpha(danger_text(), alpha)
}
pub fn warning_alpha(alpha: u8) -> u32 {
    with_alpha(warning(), alpha)
}
pub fn player_alpha(alpha: u8) -> u32 {
    with_alpha(player_text(), alpha)
}

/// Text/icons drawn on top of the player's accent fill.
pub const PLAYER_INK: u32 = 0x0B1220;
pub const PLAYER_ACCENT_HOVER: u32 = 0x7CB8FB;
pub const PLAYER_ACCENT_ACTIVE: u32 = 0x3B82F6;

/// Overlays that sit directly on top of video or artwork stay dark in both
/// appearances so their light text remains legible over arbitrary imagery.
pub const MEDIA_SCRIM_RGB: u32 = 0x0B1220;
pub const MEDIA_TEXT: u32 = 0xF1F5F9;
pub const MEDIA_TEXT_MUTED: u32 = 0xCBD5E1;
pub const MEDIA_ACCENT: u32 = 0x93C5FD;
pub const MEDIA_SUCCESS: u32 = 0x6EE7B7;
pub const MEDIA_WARNING: u32 = 0xFCD34D;
pub const MEDIA_DANGER: u32 = 0xFCA5A5;

pub const fn media_scrim(alpha: u8) -> u32 {
    with_alpha(MEDIA_SCRIM_RGB, alpha)
}
pub const fn media_alpha(alpha: u8) -> u32 {
    with_alpha(MEDIA_TEXT, alpha)
}

// Corner radius scale (logical pixels).
// Glassmorphism surface accessors (spec §5.3/§7.1). Translucent by design:
// callers must keep a solid fallback underneath in both themes.
pub fn glass() -> u32 {
    palette().glass
}
pub fn glass_strong() -> u32 {
    palette().glass_strong
}

/// Translucent fill for interactive controls (buttons, segmented controls,
/// chips) so they share the glass material of the shell instead of sitting as
/// opaque blocks on top of it.
/// Neutral ambient wash colour behind the glass surfaces.
pub fn ambient_wash() -> u32 {
    if is_dark() { 0x8C97A83D } else { 0xFFFFFFB3 }
}

pub fn control_glass() -> u32 {
    if is_dark() {
        // Light slate tint at ~50% over the dark canvas.
        0x2B3B5280
    } else {
        // White at ~55% over the light canvas.
        0xFFFFFF8C
    }
}

/// Slightly stronger control fill for pressed/selected controls.
pub fn control_glass_strong() -> u32 {
    if is_dark() {
        0x35496AB3
    } else {
        // Accent-tinted at ~80% so the selected segment reads as glass, not white.
        0xE1E7FFCC
    }
}
pub fn scrim() -> u32 {
    palette().scrim
}
pub fn info() -> u32 {
    palette().info
}

// Spacing scale (spec §6.1), logical pixels.
pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_6: f32 = 24.0;
pub const SPACE_8: f32 = 32.0;
pub const SPACE_12: f32 = 48.0;

// Typography scale (spec §6.5), logical pixels.
pub const TYPE_DISPLAY: f32 = 32.0;
pub const TYPE_PAGE_TITLE: f32 = 28.0;
pub const TYPE_SECTION_TITLE: f32 = 20.0;
pub const TYPE_SUBSECTION_TITLE: f32 = 16.0;
pub const TYPE_CARD_TITLE: f32 = 15.0;
pub const TYPE_BODY: f32 = 14.0;
pub const TYPE_BODY_SMALL: f32 = 13.0;
pub const TYPE_LABEL: f32 = 12.0;
pub const TYPE_CAPTION: f32 = 11.0;

// Motion timing (spec §10.4), milliseconds.
pub const MOTION_FAST_MS: u64 = 140;
pub const MOTION_BASE_MS: u64 = 180;

pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 10.0;
pub const RADIUS_LG: f32 = 14.0;
pub const RADIUS_XL: f32 = 18.0;
pub const RADIUS_XS: f32 = 4.0;

pub const FONT_UI: &str = "Encode Sans";
pub const FONT_MONO: &str = "Geist Mono";

/// OpenType `tnum` feature: numerals keep a constant advance width so sizes,
/// speeds and percentages do not shift the layout as they update.
pub fn tabular_numbers() -> gpui::FontFeatures {
    gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".to_string(), 1)]))
}

/// Register the locally bundled UI and monospace fonts with GPUI.
///
/// Returns false when the text system rejects a font; the app still runs with
/// platform fallback fonts in that case.
pub fn load_fonts(cx: &App) -> bool {
    let fonts: Vec<Cow<'static, [u8]>> = vec![
        Cow::Borrowed(include_bytes!("../../assets/fonts/EncodeSans-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/EncodeSans-Medium.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../../assets/fonts/EncodeSans-SemiBold.ttf").as_slice()),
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
    fn both_palettes_meet_wcag_aa_contrast() {
        for palette in [Palette::light(), Palette::dark()] {
            let mode = if palette.is_light() { "light" } else { "dark" };
            for background in [
                palette.bg,
                palette.elevated,
                palette.surface,
                palette.surface_elevated,
            ] {
                assert!(
                    contrast(palette.text, background) >= 7.0,
                    "{mode}: primary text on {background:#x} should exceed AAA"
                );
                assert!(
                    contrast(palette.text_muted, background) >= 4.5,
                    "{mode}: secondary text on {background:#x} should meet AA"
                );
                assert!(
                    contrast(palette.accent, background) >= 4.5,
                    "{mode}: accent text on {background:#x} should meet AA"
                );
                assert!(
                    contrast(palette.border, background) >= 3.0,
                    "{mode}: control border on {background:#x} should meet 3:1"
                );
                assert!(
                    contrast(palette.focus, background) >= 3.0,
                    "{mode}: focus ring on {background:#x} should meet 3:1"
                );
            }
            assert!(
                contrast(palette.ink, palette.accent) >= 4.5,
                "{mode}: text on primary action should meet AA"
            );
            assert!(
                contrast(palette.text, palette.selected_bg) >= 4.5,
                "{mode}: selected text should meet AA"
            );
            assert!(
                contrast(palette.accent_soft, palette.selected_bg) >= 3.0,
                "{mode}: selected accent icon should meet 3:1"
            );
            assert!(
                contrast(palette.success, palette.success_bg) >= 4.5,
                "{mode}: success message should meet AA"
            );
            assert!(
                contrast(palette.danger_text, palette.danger_bg) >= 4.5,
                "{mode}: danger message should meet AA"
            );
            assert!(
                contrast(palette.warning, palette.warning_bg) >= 4.5,
                "{mode}: warning message should meet AA"
            );
            for background in [
                palette.player_bg,
                palette.player_elevated,
                palette.player_surface,
            ] {
                assert!(
                    contrast(palette.player_text, background) >= 7.0,
                    "{mode}: player primary text on {background:#x} should exceed AAA"
                );
                assert!(
                    contrast(palette.player_text_muted, background) >= 4.5,
                    "{mode}: player secondary text on {background:#x} should meet AA"
                );
            }
            assert!(
                contrast(palette.player_progress_fill, palette.player_bg) >= 4.5,
                "{mode}: player progress fill should be visible on the canvas"
            );
            assert!(
                contrast(palette.ink, palette.accent_hover) >= 4.5,
                "{mode}: text on hovered primary action should meet AA"
            );
            assert!(
                contrast(palette.ink, palette.accent_active) >= 4.5,
                "{mode}: text on pressed primary action should meet AA"
            );
            for background in [
                palette.bg,
                palette.elevated,
                palette.surface,
                palette.surface_elevated,
            ] {
                assert!(
                    contrast(palette.success, background) >= 4.5,
                    "{mode}: success text on {background:#x} should meet AA"
                );
                assert!(
                    contrast(palette.danger_text, background) >= 4.5,
                    "{mode}: danger text on {background:#x} should meet AA"
                );
                assert!(
                    contrast(palette.warning, background) >= 4.5,
                    "{mode}: warning text on {background:#x} should meet AA"
                );
            }
        }
    }

    /// Blends an `0xRRGGBBAA` tint over an opaque `0xRRGGBB` surface, the way the
    /// renderer composites a chip fill over a panel.
    fn over(tint: u32, surface: u32) -> u32 {
        // The tint is `0xRRGGBBAA`, the surface `0xRRGGBB`.
        let alpha = (tint & 0xFF) as f64 / 255.0;
        let mix = |tint_shift: u32, surface_shift: u32| {
            let fg = ((tint >> tint_shift) & 0xFF) as f64;
            let bg = ((surface >> surface_shift) & 0xFF) as f64;
            (fg * alpha + bg * (1.0 - alpha)).round() as u32
        };
        (mix(24, 16) << 16) | (mix(16, 8) << 8) | mix(8, 0)
    }

    /// Every status chip the app paints (Discover inspection states, Downloads
    /// torrent states, plugin states) is text on a tinted fill; each pair must
    /// still meet AA once the tint is composited.
    #[test]
    fn status_chip_text_stays_readable_on_its_tint() {
        for palette in [Palette::light(), Palette::dark()] {
            let mode = if palette.is_light() { "light" } else { "dark" };
            for surface in [palette.surface, palette.surface_elevated] {
                let checks = [
                    (
                        "accent on accent tint",
                        palette.accent_soft,
                        palette.accent_tint,
                    ),
                    (
                        "info on info tint",
                        palette.info,
                        with_alpha(palette.info, 0x26),
                    ),
                    (
                        "success on success fill",
                        palette.success,
                        with_alpha(palette.success_bg, 0xFF),
                    ),
                    (
                        "danger on danger fill",
                        palette.danger_text,
                        with_alpha(palette.danger_bg, 0xFF),
                    ),
                    (
                        "warning on warning fill",
                        palette.warning,
                        with_alpha(palette.warning_bg, 0xFF),
                    ),
                    (
                        "muted on elevated",
                        palette.text_muted,
                        with_alpha(palette.elevated, 0xFF),
                    ),
                ];
                for (name, fg, tint) in checks {
                    let background = over(tint, surface);
                    assert!(
                        contrast(fg, background) >= 4.5,
                        "{mode}: {name} on {background:#x} should meet AA"
                    );
                }
            }
        }
    }

    /// The player is an immersive surface: its chrome stays dark over video in
    /// both app themes (spec §5.7, §8.10), so no player or media-overlay token
    /// may vary with the app theme.
    #[test]
    fn player_surface_tokens_do_not_follow_the_app_theme() {
        let (light, dark) = (Palette::light(), Palette::dark());
        assert_eq!(light.player_bg, dark.player_bg, "player canvas");
        assert_eq!(light.player_elevated, dark.player_elevated, "player menu");
        assert_eq!(light.player_surface, dark.player_surface, "player surface");
        assert_eq!(light.player_text, dark.player_text);
        assert_eq!(light.player_text_muted, dark.player_text_muted);
        assert_eq!(light.player_accent, dark.player_accent);
        assert_eq!(light.player_progress_track, dark.player_progress_track);
        assert_eq!(light.player_progress_fill, dark.player_progress_fill);
        assert_eq!(
            light.player_progress_buffered,
            dark.player_progress_buffered
        );
        assert_eq!(light.player_focus, dark.player_focus);
        assert_eq!(light.player_border, dark.player_border);
        assert_eq!(light.player_hover, dark.player_hover);
        assert_eq!(light.player_selected, dark.player_selected);
    }

    #[test]
    fn media_overlay_tokens_stay_legible() {
        assert!(contrast(MEDIA_TEXT, MEDIA_SCRIM_RGB) >= 7.0);
        assert!(contrast(MEDIA_TEXT_MUTED, MEDIA_SCRIM_RGB) >= 4.5);
        assert!(contrast(MEDIA_ACCENT, MEDIA_SCRIM_RGB) >= 4.5);
        assert!(contrast(MEDIA_SUCCESS, MEDIA_SCRIM_RGB) >= 4.5);
        assert!(contrast(MEDIA_WARNING, MEDIA_SCRIM_RGB) >= 4.5);
        assert!(contrast(MEDIA_DANGER, MEDIA_SCRIM_RGB) >= 4.5);
        assert!(contrast(PLAYER_INK, Palette::dark().player_accent) >= 4.5);
    }
}
