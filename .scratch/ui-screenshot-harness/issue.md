# Offscreen UI screenshots

## Problem

`tests/debug_ui.rs` drives the real accessibility tree, so it catches missing,
overlapping and clipped components — but it never sees a pixel. Spacing,
colour, contrast and icon legibility were only ever checked by hand, and there
was no `Xvfb` on the machine, so `src/debug/screenshot.rs` (which reads a live
X11 window with `x11rb`) could not run either.

## Solution

GPUI's test-support ships a headless WGPU renderer. `tests/ui_screenshots.rs`
opens the real `AppView` in a `HeadlessAppContext` built with
`gpui_ce_platform::current_headless_renderer()`, drives it like the other UI
tests (navigate, install the fixture plugin, seed inspections, play a fixture
episode, open the Episodes menu, run to the end), and calls
`capture_screenshot`, which returns the rendered window as an `RgbaImage`
(2× scale on this display). Files land in `target/ui-screens/`.

Screens covered:

| File | Screen |
| --- | --- |
| `01-home` | Home |
| `02-library` | Library with seeded torrents |
| `03-downloads` | Downloads with the `Added from …` chip |
| `04-torrent-details` | Torrent details with `Added from …` |
| `05-discover-duplicates` | Discover with two results sharing a content key |
| `06-player-episodes` | Player transport with episode buttons |
| `07-player-episodes-menu` | Episodes menu open |
| `08-player-end-card` | End card (`Up next`, countdown, Play now / Replay / Dismiss) |

## Notes

- Tests are `#[ignore]`d: they write files and the player ones need `ffmpeg`.
- `Harness` declares `root` before `cx` so the entity is dropped before the
  context that owns it; otherwise gpui reports a leaked handle at shutdown.
- `gpui_ce_platform` is enabled with `test-support` in `[dev-dependencies]`
  only, so release builds keep the real platform.

## Result

Reviewed every screen. The source chip, the duplicate badge, the episode
buttons, the season-grouped Episodes menu and the end card all land where the
layout intends, with no overlap, clipping or illegible text. Nothing needed a
pixel-level fix.
