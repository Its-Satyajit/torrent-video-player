# Frame drops — investigation (2026-12-21)

Status: tickets 01, 02, 03 and 05 implemented (2026-12-21); 04 open.

The reported symptom ("frame drops everywhere: navigation, scrolling, hovering;
noticeably worse while a video plays") has **two separate causes**:

1. **Playback is capped at ~27 fps in release and ~20 fps in `cargo run`** by
   the 33 ms polling tick plus CPU software-frame work on the UI thread — and
   every tick forces a full-window redraw. 60 fps video shows under half its
   frames, 30 fps video drops ~10%, and every tick stalls the UI thread by
   2–6 ms (release) or 12–30 ms (debug).
2. **Outside playback the app is event-driven and cheap per frame** (0.6–3 ms
   draw), except: the **Downloads screen renders every torrent row** (104 ms a
   frame at 500 torrents), **Settings has a slow tail** (draw p95 6.6 ms,
   dirty→present p95 23 ms, ~4–12 % late frames at 60 Hz), and a live
   interactive session showed **9.5 ms p50 draws while navigating/clicking
   through screens** that synthetic redraws do not reproduce.

## Method

- Instrumentation kept in the tree for future runs:
  - `src/perf.rs`, enabled with `TVP_FRAME_LOG=1`: every 5 s logs render build
    time, render interval, software-frame time, tick/tick-notify rate, screen
    and playback status to stderr and `app.log`.
  - Cargo feature `frame-profiler` (`gpui-ce/profiler`): adds GPUI's own
    histograms — `draw` (layout+paint into the scene), `dirty_to_present`,
    `present_interval`, `input_latency`, `on_time`/`late`/`missed_refreshes`,
    window viewport and scale.
    Run: `cargo run --release --features frame-profiler` with `TVP_FRAME_LOG=1`.
  - `tests/frame_budget.rs` (`#[ignore]`): deterministic `Window::draw` timings
    on the test platform with fonts loaded, 240-torrent / 500-torrent library,
    300 search results; static, scroll and hover frames; with/without a11y
    forced. Run: `cargo test --release --test frame_budget -- --ignored --nocapture`.
- Machine: 12 cores, KDE Plasma Wayland (native Wayland backend), scale 1.0,
  window 1100x760 (also 1920x1080), release + `frame-profiler`; debug binary
  (`cargo run`) for the debug comparison. Test data: real library copy
  (3 torrents, 30 media items, 15 history entries); synthetic fixtures for
  playback (ffmpeg testsrc2 1080p30, 1080p60, 720p30) and the probe.
- Numbers below are per 5 s window (live) or 20 draws (probe).

## Measurements

### Playback (live, release unless noted)

| Clip | frames/s | interval p50 / p95 | sw frame p50 / p95 | build p50 | draw p50 / p95 |
|---|---|---|---|---|---|
| 1080p30 | 26.4–27.5 | 35.4–37.3 / 39.4 ms | 2.1–3.9 / 5.7–6.5 ms | 0.03–0.14 ms | 0.4–0.9 / 0.8–1.3 ms |
| 720p30 | 28.6–28.7 | 34.7 / 36.7 ms | 1.4 / 3.1–3.4 ms | 0.03 ms | 0.41 / 0.8 ms |
| 1080p60 | 26.4–27.6 | 35.4–38.1 / 39.0–40.1 ms | 2.3–4.7 / 5.4–6.5 ms | 0.03–0.14 ms | — |
| 1080p30, debug (`cargo run`) | 20.1–20.8 | 44.5–48.1 / 60.9–67.1 ms | 11.6–14.3 / 27.0–32.6 ms | 0.23–0.62 ms | — |
| 1080p30, debug, bridge off | 21.4–22.0 | 44.7–45.7 / 51.3–65.5 ms | 11.3–12.1 / 17.3–31.2 ms | 0.59–0.66 ms | — |

- `tick_notifies` equals `ticks`: every tick during playback produces a new
  software frame and a full-window redraw (`cx.notify()`).
- The tick awaits `timer(33 ms)` and then runs the work in the same loop, so
  the period is **33 ms + work** (release 35–38 ms → 27 fps; debug 45–48 ms →
  21 fps). A 60 fps clip is displayed at ~27 fps (≈ 44 % of frames shown), a
  30 fps clip at ~27 fps (~10 % dropped).
- Present is `PresentMode::Fifo`, `desired_maximum_frame_latency: 2`; the 33 ms
  cadence is not vsync-aligned, so frame spacing jitters 35–40 ms → judder.
- The player UI itself is cheap (draw 0.4–0.9 ms). The cost is the software
  video frame on the UI thread: mpv swscale to ≤960 px into a fresh 2 MB
  `Vec<u8>` (`960×540×4`), then an alpha loop over 518 k pixels, then a
  `RenderImage` upload — unoptimized in dev builds (12–30 ms).
- Bridge/a11y-forced is not the playback cause (bridge off: same numbers).
- No idle redraw loop: idle ticks 9.9/s with `tick_notifies` 0–0.2/s; outside
  playback the app redraws only on events.
- `save_playback_position` every 2 s (sqlite write on the UI thread) is inside
  `tick_ms`; tick max during playback was 6.5 ms including a 5.8 ms sw frame,
  so it is not a primary cause.

### Non-playback UI (live release, forced 60 Hz redraw)

| Screen (1100x760) | draw p50 / p95 / max | dirty→present p95 | late frames |
|---|---|---|---|
| home | 0.98 / 2.79 / 5.6 ms | 17.7 ms | 0/300 |
| library | 1.30 / 3.61 / 6.0 ms | 19.0 ms | 0/299 |
| downloads (3 torrents) | 0.63 / 1.71 / 2.9 ms | 17.1 ms | 7/300 |
| search_plugins | 0.88 / 2.64 / 5.0 ms | 17.5 ms | 0/300 |
| settings | 2.67 / 6.59 / 15.8 ms | 23.0 ms | 23/609 (~4 %) |

At 1920x1080: settings 3.00 / 5.37 ms, home 0.91 / 2.11 ms, library 1.40 /
4.68 ms; late frames 1–2/300.

Live interactive session (user clicking through nav/settings): draw p50
9.3–9.5 ms, p95 12–15 ms, dirty→present p50 20 ms / p95 34 ms, input latency
p50 20 ms / p95 34 ms, frames `events_per_frame` 1.9, 35 of 69 frames late.
Not reproduced by synthetic redraw of the same screens, so it is specific to
input-driven redraws (hover invalidation / navigation), not static painting.

### Deterministic probe (`tests/frame_budget.rs`, release, test platform)

| Case | draw p50 / p95 |
|---|---|
| static home / search / library / settings / history / player | 1.92 / 0.54 / 2.13 / 2.07 / 0.37 / 0.42 ms (p95 ≤ 3.7) |
| static downloads, **500 torrents** | **103.88 / 106.09 ms** |
| scroll library (500 rows) | 3.83 / 4.10 ms |
| hover moves library | 3.86 / 4.37 ms |
| hover moves settings / home | 2.07 / 1.89 ms |
| a11y forced: home / library | 2.60 / 2.49 ms (+0.5–0.9 ms) |
| same probe in dev profile, a11y forced: home / search / library | 16.59 / 4.84 / 18.68 ms |

Downloads renders every active and completed torrent as a row
(`src/ui/downloads.rs`, `.children(rows.into_iter().map(...))` in both
sections) — no virtualization — at ~0.2 ms per row. 30 rows ≈ 6 ms; 500 rows ≈
100 ms.

## Root causes and tickets

- [x] `issues/01-playback-frame-pacing.md` (resolved) — 33 ms polling tick + work-in-loop
  caps playback at ~27/21 fps; render video frames event-driven (mpv update
  callback wakes the UI) and paced to vsync.
- [x] `issues/02-cheaper-software-frames.md` (resolved) — per-frame 2 MB allocation, alpha
  pass and row copy in the software frame path; 2–6 ms release, 12–30 ms debug.
- [x] `issues/03-virtualize-downloads.md` — Downloads renders every torrent;
  104 ms/frame at 500 rows.
- [ ] `issues/04-interactive-draw-tail.md` — Settings p95 6.6 ms draw / 23 ms
  dirty→present and 9.5 ms interactive draws; profile GPUI draw phases and cut
  the layout/paint tail.
- [x] `issues/05-dev-profile-speed.md` — `cargo run` is ~5x slower on every
  frame because deps and hot loops are unoptimized; add `opt-level` for dev
  dependencies.

## Acceptance (for the fixes)

- Playback of 30 fps and 60 fps clips presents at display rate (≥ 55 fps on a
  60 Hz output) with no frame dropped by the app's own cadence; `sw_frames/s`
  tracks source fps and frame intervals are vsync-aligned (p95 − p50 ≤ 2 ms).
- UI frames stay under ~8 ms p95 draw while scrolling/hovering with 300
  Discover results / 500 library rows, and Downloads with 500 torrents renders
  only visible rows (~2 ms, not 100 ms).
- Interactive passes (nav, scroll, hover) at 60 Hz show `late` ≈ 0 on Home,
  Library, Downloads, Settings, Discover; input latency p50 ≤ 16.7 ms.
- Numbers re-recorded in this spec with the same instrumentation.

## Results after tickets 01 + 02 (2026-12-21)

Playback frames are now driven by mpv's update callback and event thread
through a coalescing `WakeSignal` (`src/playback/wake.rs`) woken on the
foreground task in `AppView::new`, instead of the 33 ms polling tick. The tick
is a plain 10 Hz task again (16 ms only while the controls fade). The software
frame path uses a 64-byte aligned mpv output, the common 960-wide target writes
`bgr0` straight into the `RenderImage` buffer and sets alpha with one 64-bit OR
pass, and only non-64-aligned widths use the padded scratch buffer + row pack.

| Clip (release) | frames/s | interval p50 / p95 | sw frame p50 / p95 | draw p50 | late frames |
|---|---|---|---|---|---|
| 1080p60 | 59.8–60.0 | 16.7 / 17.2 ms | 2.0–2.1 / 3.1–4.2 ms | 0.6 ms | 0–1 / 300 |
| 1080p30 | 30.0 | 33.3–33.4 / 34.9–35.4 ms | 2.0–2.1 / 3.9–4.3 ms | 0.6 ms | 0 / 150 |
| 720p30 | 30.0 | 33.3 / 35.9–36.1 ms | 1.9–2.0 / 3.9 ms | 1.2–1.4 ms | 0 / 150 |

Before: 26–27 fps for every clip (1080p60 lost ~44 % of frames), sw frame p50
2.1–4.7 / p95 5.7–6.5 ms, tick forced a redraw 27×/s.

| Clip (debug, `TVP_DEBUG_BRIDGE=0`) | frames/s | interval p50 / p95 | sw frame p50 / p95 | draw p50 | late |
|---|---|---|---|---|---|
| 1080p30 | 30.0 | 33.4 / 35.1 ms | 4.5 / 5.7–6.6 ms | 5.8 ms | 0 / 150 |
| 1080p60 | 55.2–55.4 | 16.8 / 28.9 ms | 3.8–3.9 / 5.1–5.3 ms | 4.6 ms | 1–7 / 300 |

Before (debug): 20–22 fps, sw frame p50 11.6–14.3 / p95 27–33 ms. Remaining
debug 60 fps gap is the unoptimized GPUI draw (4.6 ms) — ticket 05.

Also verified live: idle tick 10/s with `tick_notifies` 0, paused playback
produces no further redraws, stopping playback returns to an idle Home with no
periodic frames, and no software-renderer warnings appear in `app.log`.
Release sw p95 is 3–4 ms on a machine with load average 3–5 (isolated bench:
2.2–2.4 ms p95, 1.6 ms p50), slightly above the 2.5 ms target guessed in the
ticket.

Tests added: `playback::wake` unit tests (coalescing, cross-thread wake, no
lost wake), `software_surface` unit tests (packing, opaque alpha),
`tests/software_render.rs` (signal wake on new frame and on `request_redraw`;
opaque BGRA for aligned and odd widths — this also caught that mpv leaves
letterbox bars' alpha untouched/zero and that the direct path must set alpha
after rendering).
