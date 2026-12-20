# Premium cinematic video player redesign

Status: implemented and verified (2026-12-20)

Verified: `src/ui/player.rs`, `src/ui/player/`, `src/ui/player_controls.rs`; `tests/debug_ui.rs::debug_gpui_player_controls_shortcut_and_seek_bar`, `tests/local_playback.rs`, screenshots `06`–`08` in `tests/ui_screenshots.rs`.

## Goal

Replace the debugging-panel player with a premium, cinematic, accessible video
player where the video dominates the window and controls are progressive
overlays: a restrained top overlay (Back, title/episode, More) and a bottom
playback overlay (seek, time, transport, volume, subtitles, audio, speed,
settings, fullscreen). Advanced controls live in compact menus/popovers.

## Compatibility audit (before implementation)

- `Cargo.toml` uses `gpui-ce = "0.3.0"`, `gpui_ce_platform = "0.3.0"`, and
  `gpui-icons = "=0.11.0"` (Cargo.lock pins both 0.3.0/0.11.0).
- `gpuicn` CLI 0.15.3 is installed; `gpuicn.toml` pins registry v0.15.3. Its
  generated components target `gpui-kit = "=1.0.0"` (features `gpui-pre`,
  `x11`, `component`), which re-exports the upstream `gpui` crate 0.3.0.
  This project's runtime is the `gpui-ce` package (also lib name `gpui`, but a
  different crate). The two `gpui` crates cannot exchange `App`, `Window`,
  `IntoElement`, `Rgba`, etc., so installing gpuicn component source would not
  compile without migrating the entire application off GPUI-CE. The migration
  is explicitly out of bounds here (preserve GPUI-CE and dependency pins).
- `gpui-icons` exposes data-only `LucideIcon::from_name` / `asset_path` /
  `svg_bytes`; `src/assets.rs` already serves these into GPUI-CE and all
  icons in this redesign use it.
- Decision: keep GPUI-CE, use gpui-icons for every icon, mirror gpuicn's
  shadcn/Nova token structure and component patterns in project-owned
  GPUI-CE components (`src/ui/player/`), and document the incompatibility in
  `docs/adr/0007-player-overlays-and-gpuicn.md`.
- Player surface finding: on X11 libmpv renders into a native child window
  above the GPUI window, so GPUI overlays cannot be painted over video. The
  existing software renderer (`vo=libmpv` + `mpv_render_context`, used on
  Wayland) renders frames into a GPUI image and supports overlays on both
  backends; the player redesign uses that path by default.

## Requirements

1. Video canvas fills the player window (no permanent global top nav on the
   Player screen), respects aspect ratio, and uses a nearly black background.
2. Top overlay: Back icon button, title, episode/year/quality info when
   available, More options menu; restrained gradient.
3. Bottom overlay: interactive seek slider, current/total time, rewind 10s,
   prominent play/pause (Replay at end), forward 10s, mute, volume slider,
   subtitles, audio track, playback speed, settings, fullscreen. No permanent
   rows of buttons/chips or debug values.
4. Menus: Subtitles (Off, existing embedded/external tracks, torrent subtitle
   files, delay/size customization), Audio (existing tracks with language,
   name, codec when reported), Speed, Settings (speed, subtitle adjustments,
   audio tracks, video information), More (Settings, Diagnostics, Stop
   playback). No invented tracks or metadata.
5. Optional Diagnostics panel holds technical state/torrent/media details;
   regular player chrome shows no absolute paths, internal variables or raw
   diagnostic text.
6. Intelligent visibility: pointer movement and keyboard activity reveal
   overlays; they fade out while playing after idle. Never hide while focus is
   inside controls, a menu is open, or the pointer is over controls. Respect
   reduced motion. Focus never disappears when controls hide.
7. Keyboard/accessibility: Space play/pause, Left/Right seek, Up/Down volume,
   M mute, F fullscreen, C toggle subtitles, Escape close menu/diagnostics or
   leave fullscreen, Tab/Shift+Tab traversal, Enter/Space activate focused
   control, visible focus rings, accessible labels on every icon button,
   keyboard-operable menus with focus restoration, no traps.
8. Preserve the playback engine, decoder integration, seeking, state, volume,
   subtitles/sync, audio selection, fullscreen, speed, local/torrent playback,
   persistence and commits.

## Out of scope

- No playback engine rewrite, no backend feature invention (e.g. unaudited
  picture-in-picture), no framework migration off GPUI-CE.
