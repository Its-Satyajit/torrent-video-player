# Subtitle, audio, speed, settings and diagnostics menus

Status: implemented and verified (2026-12-20)

Verified: `src/ui/player/menus.rs`, `src/ui/player_controls.rs`; `tests/debug_ui.rs` speed menu and diagnostics assertions.

Replace chip rows with menus/popovers: Subtitles (tracks, external assets,
delay/size), Audio (tracks with language/codec when reported), Speed,
Settings (speed, subtitle configuration, audio selection, video information)
and More (settings, diagnostics, stop playback). Add optional Diagnostics
panel and keep technical values out of the ordinary chrome.
