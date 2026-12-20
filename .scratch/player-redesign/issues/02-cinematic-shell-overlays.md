# Player shell, video canvas, top and bottom overlays

Status: implemented and verified (2026-12-20)

Verified: `src/ui/player/chrome.rs`; `tests/debug_ui.rs` player controls test, screenshots `06`–`07`.

Build the full-window cinematic player shell with aspect-preserving video
canvas, top overlay (Back, title/episode, More) and bottom overlay (seek bar,
time, transport, volume, subtitles, audio, speed, settings, fullscreen) using
gpui-icons and project-owned gpuicn-style GPUI-CE components.
