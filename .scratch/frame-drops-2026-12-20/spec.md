# Frame drops — investigation (2026-12-21)

Status: done (2026-12-24) — all tickets closed; 04 closed by 06 (Settings virtualisation).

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

## Deterministic interactive probe (2026-12-24)

Ticket 04 first asked for a failing number: "reproduce the interactive 9.5 ms
case deterministically ... so the fix has a failing number". The probe now has
one — `tests/frame_budget.rs::frame_budget_interactive` (ignored by default;
`cargo test --release --test frame_budget -- --ignored --nocapture
--test-threads=1`) — which alternates a pointer move with a navigation (and a
hover frame straight after it, the way a moving pointer produces it) across
Home, Library, Settings, Downloads, Discover, History and Plugins, on a
realistic 30-torrent library and 300 Discover results, timing each
`Window::draw`.

Run single-threaded (`--test-threads=1`): with the default parallel test
threads the numbers inflate by 1.5–2x and swing run to run. Two consecutive
runs:

| Case | draw p50 / p95 / max |
|---|---|
| interactive home | 1.99 / 3.65 / 3.65 ms — 1.82 / 2.15 / 2.15 ms |
| interactive library | 4.27 / 5.79 / 5.79 ms — 4.07 / 4.84 / 4.84 ms |
| interactive settings | 3.74 / 5.52 / 5.52 ms — 3.83 / 4.87 / 4.87 ms |
| interactive downloads | 2.40 / 2.90 / 2.90 ms — 2.33 / 2.85 / 2.85 ms |
| interactive search | 0.53 / 0.58 / 0.58 ms — 0.55 / 0.61 / 0.61 ms |
| interactive history | 0.40 / 0.42 / 0.42 ms — 0.41 / 0.43 / 0.43 ms |
| interactive search_plugins | 0.80 / 0.86 / 0.86 ms — 0.83 / 1.00 / 1.00 ms |
| **interactive nav+hover mix** | **1.99 / 4.73 / 5.79 ms — 1.82 / 4.29 / 4.87 ms** |

Static cases on the same build: home 1.92 / 2.14, library (500 torrents) 4.17 /
4.71, settings 2.43 / 2.61, downloads 2.49 / 2.64, history 0.35 / 0.36, scroll
library 4.96 / 5.97, hover settings 2.45 / 3.15, hover home 1.67 / 1.96.

Two things the numbers do say: an invalidated (interactive) Settings frame
costs ~1.3–1.4 ms more than a cached-layout redraw of the same screen (3.8 vs
2.45 ms p50), which is the view re-render GPUI does when a frame is dirty, and
Library is the heaviest screen in both cases (~4.1 ms) because it lays out and
paints its rows.

**Result: the interactive path does not reproduce the live 9.5 ms p50** (mix
p50 1.8–2.0 ms), so the headless harness is not where the live tail lives.

Capturing it therefore needs a live release run with real pointer input on the
desktop session — `cargo run --release --features frame-profiler` with
`TVP_FRAME_LOG=1` while navigating/hovering Settings and Plugins for ~30 s, then
reading `[perf] ... draw_ms p50/p95 dirty_to_present input_latency late` lines
in `app.log`. That needs a pointer-injection tool (`ydotool`, `wtype`, or
`kdotool`); none is installed on this machine, and the debug bridge cannot
inject OS input (it is debug-only and drives GPUI dispatch directly).

So ticket 04 stays open. Its deterministic half is done and now has numbers;
the remaining work is a live profiling session on the user's session with
`frame-profiler` and the phase histograms GPUI records
(`request_layout` / `prepaint` / `paint`, from `Window::frame_duration_snapshot`
and the foreground journal).

## Live bridge-driven interactive session (2026-12-24)

The headless probe cannot present to a compositor, so the live tail was captured
by driving the real window through the debug bridge (debug build with
`--features frame-profiler`, opt-level 1 app / 2 deps, 1100x760, scale 1.0,
`TVP_FRAME_LOG=1`, `TVP_DEBUG_BRIDGE=1`, data dir redirected to a temp
`XDG_DATA_HOME`). The driver opened the compact menu and clicked a nav
destination every ~220 ms, matching the live `events_per_frame=2.0` of the
original session, then read the `[perf]` windows.

Idle Home baseline in the same run: draw p50 1.27 ms.

Per transition (5 s windows, p50 / p95 / max draw; `d2p` = dirty→present):

| Transition | draw p50 / p95 / max | d2p p95 | input latency p50 / p95 |
|---|---|---|---|
| Home ↔ History | 2.30 / 3.06 / 4.96 ms | 4.5–5.9 | 4.4 / 6.4 ms |
| Home ↔ Library | 2.84–3.08 / 5.21–7.35 / 8.40 ms | 6.6–9.4 | 5.7–6.3 / 10.6–11.3 ms |
| Home ↔ Plugins | 3.05–3.65 / 7.81–8.38 / 18.01 ms | 8.0–8.5 | 6.6–7.1 / 15.8–16.4 ms |
| **Home ↔ Settings** | **4.52–6.62 / 19.55–31.85 / 35.91 ms** | **18.5–22.0** | **8.1–11.4 / 41.5–44.9 ms** |

So the interactive tail the original session saw *is* reproducible, and it is
**Settings**: every other destination stays at 3–4 ms p95, while a frame that
lands on or leaves Settings costs 2–3x the p50 and spikes to 20–32 ms p95 with
input latency p95 ~44 ms. `late=0` throughout in this run (debug build, no
presentation pressure).

What is ruled out as the whole cause:

- View build is cheap: `build_ms` p50 0.31 / p95 1.36 ms in the same windows, so
  `AppView::render` is not the spike.
- AccessKit is not the spike: the probe's a11y-forced Settings pass is 3.00 /
  4.02 ms versus 2.43 / 2.61 ms static — about +0.6 ms p50 / +1.4 ms p95.
- GPUI layout+paint of the Settings page is ~4 ms p50 in both the probe (3.8 ms
  interactive) and here, so the p50 gap is the whole-page rebuild, and the p95
  spikes (20–32 ms) are still unexplained by anything measured so far.

Next step for ticket 04: read GPUI's per-view draw phases for Settings frames in
a **release** `--features frame-profiler` run (`Window::frame_duration_snapshot`
plus the foreground journal: `request_layout` / `prepaint` / `paint`, and the
per-view `ViewTiming` entries above `VIEW_TIMING_FLOOR`) to decide between two
candidates the numbers cannot yet separate: (a) Settings lays out and paints all
~60 rows every frame — fix by virtualising or caching unchanged sections, or
(b) the spikes are outside `draw` — text/glyph atlas uploads or scene upload in
the GPU present path for Settings' large scene.

## Hot phase named for Settings (2026-12-24)

`perf.rs` now reads GPUI's foreground journal and appends the draw-phase split
and the slowest views to the 5 s `[perf]` line
(`phases_ms rl=… pre=… paint=…`, `top_views[…]`, documented in
`docs/PERFORMANCE.md`). Same bridge-driven Home↔Settings session as above:

| Metric (5 s windows) | value |
|---|---|
| draw_ms | p50 4.54–4.83, p95 28.6–29.6, max 30.6–39.2 ms |
| `phases_ms rl` (request_layout) | p50 1.42–1.72, p95 6.3–7.2 ms |
| `phases_ms pre` (**prepaint**) | p50 1.23–1.46, **p95 18.4–19.3 ms** |
| `phases_ms paint` | p50 1.14–1.31, p95 5.0–5.3 ms |
| `top_views` | `AppView:request_layout` ~2.6 ms/frame (94 frames), `AppView:prepaint` ~2.9 ms/frame (69 frames, max 5.6–9.4 ms), `AppView:paint` ~2.0 ms/frame (94 frames) |

**The hot phase is prepaint** — layout plus prepainting of the Settings element
tree — and it is the only phase whose p95 tracks the draw p95 (18.4–19.3 ms
against a draw p95 of 28.6–29.6 ms; layout p95 is 6–7 ms and paint p95 5 ms).
The only view above GPUI's 500 µs floor is `AppView` itself, because the UI is a
single root view: a screen-wide cost lands in `AppView`, and the part of prepaint
not attributed to it is element-level work inside GPUI (layout of the ~60
Settings rows, text shaping, deferred draws). `build_ms` stays at 0.31–1.45 ms,
so our own element-tree build is not the cost.

Fix direction, now evidenced rather than guessed: cut the amount of Settings
work prepaint has to do per frame — render only the rows in view (virtualise the
Settings list) or keep unchanged sections out of the tree — instead of touching
`AppView::render`. Acceptance unchanged: Settings draw p95 ≤ 4 ms.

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
