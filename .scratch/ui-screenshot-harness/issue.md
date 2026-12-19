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

## Regression gate

Every shot is diffed against a stored baseline. Differing pixels are counted
with a per-channel tolerance of 8/255 (anti-aliasing noise); more than 0.2% of
the window changed fails the run with the changed share and the bounding box,
and writes a magenta mask to `target/ui-screens/diff/<name>.png`.

- First run seeds `target/ui-screens/baseline/`.
- `TVP_UPDATE_SCREENSHOTS=1` accepts the current pixels as the new baseline.
- `TVP_UI_BASELINE_DIR=<dir>` relocates the baselines out of `target/`.

The baseline defaults to `target/` on purpose: font rasterisation and MSAA
differ between drivers, so a baseline committed for one machine fails on
another. Seed it where the review happens.

The comparison is unit-tested (`pixel_diff_detects_changes_and_ignores_noise`,
runs in the normal suite) and was verified end to end by changing `theme::ACCENT`
from `0x8B5CF6` to `0xE05CF6`: three runs, 0.67% of pixels changed, area
`x 40..2352 y 21..1020`, mask highlighting exactly the logo, `Add Video` and
`Resume`. Rendering is otherwise deterministic — repeated runs differ by 0.000%.

## Result

Reviewed every screen. The source chip, the duplicate badge, the episode
buttons, the season-grouped Episodes menu and the end card all land where the
layout intends, with no overlap, clipping or illegible text. Nothing needed a
pixel-level fix.
