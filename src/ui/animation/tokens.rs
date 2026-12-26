//! Central motion tokens. Keep durations and easing choices consistent here.

use std::time::Duration;

pub const MICRO: Duration = Duration::from_millis(120);
pub const HOVER: Duration = Duration::from_millis(140);
pub const FAST: Duration = Duration::from_millis(180);
pub const NORMAL: Duration = Duration::from_millis(240);
pub const PANEL: Duration = Duration::from_millis(300);
pub const SCREEN: Duration = Duration::from_millis(340);
pub const ENTRANCE: Duration = Duration::from_millis(420);

pub const SPINNER_PERIOD: Duration = Duration::from_millis(900);
pub const SKELETON_PERIOD: Duration = Duration::from_millis(1400);

pub const DIALOG_OFFSET: f32 = 10.0;
pub const MENU_OFFSET: f32 = 6.0;
pub const SCREEN_OFFSET: f32 = 5.0;

pub fn ease_out() -> impl Fn(f32) -> f32 {
    gpui::ease_out_quint()
}

pub fn ease_in_out() -> impl Fn(f32) -> f32 {
    |delta| gpui::ease_in_out(delta)
}

pub fn linear() -> impl Fn(f32) -> f32 {
    |delta| gpui::linear(delta)
}

pub fn pulse(min: f32, max: f32) -> impl Fn(f32) -> f32 {
    gpui::pulsating_between(min, max)
}

pub fn lerp(start: f32, end: f32, delta: f32) -> f32 {
    start + (end - start) * delta.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motion_durations_are_ordered() {
        assert!(MICRO < HOVER);
        assert!(HOVER < FAST);
        assert!(FAST < NORMAL);
        assert!(NORMAL < PANEL);
        assert!(PANEL < SCREEN);
        assert!(SCREEN < ENTRANCE);
        assert!(SPINNER_PERIOD < SKELETON_PERIOD);
    }

    #[test]
    fn easings_keep_their_endpoints() {
        let out = ease_out();
        let in_out = ease_in_out();
        let linear = linear();
        assert_eq!(out(0.0), 0.0);
        assert_eq!(out(1.0), 1.0);
        assert_eq!(in_out(0.0), 0.0);
        assert_eq!(in_out(1.0), 1.0);
        assert_eq!(linear(0.25), 0.25);
        assert_eq!(linear(0.75), 0.75);
    }
}
