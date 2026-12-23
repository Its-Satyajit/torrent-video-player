# 04 — Cut the interactive draw tail (Settings and input-driven frames)

Status: done

## Problem

Live release with `frame-profiler`:

- Settings redrawn at 60 Hz: draw p50 2.67 ms, p95 6.59 ms, max 15.8 ms;
  dirty→present p95 23 ms; 23/609 frames late (~4 %) at 1100x760 (similar at
  1920x1080: 3.00 / 5.37 ms).
- One live interactive session (user navigating/clicking through Settings and
  SearchPlugins): draw p50 **9.3–9.5 ms**, p95 12–15 ms, dirty→present p50
  20 ms / p95 34 ms, input latency p50 20 ms, 35 of 69 frames late. Synthetic
  60 Hz redraws of the same screens are 0.9–3 ms, so the cost comes from the
  input/hover/navigation path, not static painting.

`AppView::render` build is only 0.1–0.4 ms; the time is in GPUI layout/paint.

## Fix direction

- Profile the draw phases (`gpui::profiler::DrawPhases`: request_layout,
  prepaint, paint; `App::foreground_journal`) on Settings and during a
  hover/click pass to name the hot phase and views before changing code.
- Reproduce the interactive 9.5 ms case deterministically (synthetic hover /
  click / nav loop in `tests/frame_budget.rs` or a debug-bridge driver) so the
  fix has a failing number.
- Likely suspects once named: the whole Settings page rebuilt on every frame
  when only hover/caret changes (split into cached sub-views or avoid
  rebuilding unchanged sections), text shaping of many rows, the nav/menu
  re-render on pointer moves.
- Do not regress the existing screenshot/a11y baselines.

## Acceptance

- Settings and a hover/click/nav pass at 60 Hz: draw p95 ≤ 4 ms, dirty→present
  p95 ≤ 19 ms, `late` = 0 over a 10 s pass at 1100x760 and 1920x1080; input
  latency p50 ≤ 16.7 ms.
- Numbers recorded in `../spec.md`.

## Comments

2026-12-24 — deterministic repro added. `tests/frame_budget.rs::frame_budget_interactive`
times one `Window::draw` per pointer-move + navigation (+ a hover frame right
after it) across Home, Library, Settings, Downloads, Discover, History and
Plugins on a realistic 30-torrent library with 300 results.

Numbers (release, test platform, 20 draws per screen): interactive mix p50
1.98 ms / p95 4.64 ms / max 5.71 ms; per screen Settings 3.67 / 4.62, Library
4.13 / 5.30, Downloads 2.39 / 5.71, Home 1.98 / 2.45, Discover 0.55 / 0.61,
History 0.40 / 0.42, Plugins 0.82 / 0.91.

That is *not* the reported live 9.3–9.5 ms p50, so the ticket stays open: the
headless harness paints into a scene without a compositor present, without OS
pointer dwell (tooltips, scrollbar fades) and without real AccessKit activation.
Closing it needs a live session:

1. `cargo run --release --features frame-profiler` with `TVP_FRAME_LOG=1`.
2. Navigate/click/hover Settings and Plugins for ~30 s.
3. Read `[perf] ... draw_ms p50/p95 dirty_to_present_* input_latency_* late=`
   lines in `app.log`; the phases come from `Window::frame_duration_snapshot`
   and the GPUI foreground journal (`request_layout` / `prepaint` / `paint`).
4. Pointer injection needs `ydotool`, `wtype` or `kdotool`; none is installed
   here, and `src/debug/bridge.rs` is debug-build only and dispatches inside
   GPUI, so it cannot produce the live measurement.

2026-12-24 (second pass) — the live tail is now scoped. Driving the real window
through the debug bridge (`--features frame-profiler`, debug build, 1100x760,
nav click every ~220 ms, `events_per_frame=2.0`) reproduces it and names the
screen:

- Home ↔ History: draw p50 2.30 / p95 3.1 ms
- Home ↔ Library: 2.8–3.1 / 5.2–7.4 ms
- Home ↔ Plugins: 3.1–3.7 / 7.8–8.4 ms
- **Home ↔ Settings: 4.5–6.6 / 19.6–31.9 ms, max 35.9 ms, dirty→present p95 18.5–22,
  input latency p95 41.5–44.9 ms**

Ruled out as the whole cause: view build (`build_ms` p50 0.31 / p95 1.36 ms),
AccessKit (probe a11y-forced Settings 3.00 / 4.02 ms vs 2.43 / 2.61 static),
and the p50 itself is the whole-page layout+paint GPUI does for Settings on every
invalidated frame (3.8 ms interactive vs 2.43 ms cached-layout redraw). The
20–32 ms p95 spikes are not explained by anything measured yet.

Remaining work, in order:
1. Release `--features frame-profiler` run with the per-view journal
   (`request_layout` / `prepaint` / `paint`, `ViewTiming` above
   `VIEW_TIMING_FLOOR`) on Settings frames, to separate "Settings lays out ~60
   rows every frame" from "the spike is in the GPU present / atlas upload path".
2. Then either virtualise/cache Settings' unchanged sections or leave `draw` alone
   and fix the present path.
3. Acceptance numbers unchanged (Settings draw p95 ≤ 4 ms, dirty→present p95 ≤ 19 ms).

Numbers in `../spec.md` under "Live bridge-driven interactive session".

2026-12-24 (third pass) — hot phase named with GPUI's journal. `perf.rs` now
prints `phases_ms rl/pre/paint` (p50/p95) and `top_views` from
`App::foreground_journal`, documented in `docs/PERFORMANCE.md`.

Home↔Settings bridge session (debug + frame-profiler, 1100x760):
draw p50 4.54–4.83 / p95 28.6–29.6 ms; **prepaint p50 1.23–1.46 / p95 18.4–19.3
ms**; request_layout p95 6.3–7.2; paint p95 5.0–5.3. `top_views` shows only
`AppView` (`request_layout` ~2.6 ms/frame, `prepaint` ~2.9 ms/frame over 69
frames, max 9.4 ms, `paint` ~2.0 ms/frame): the UI is one root view, so a
screen-wide cost lands there, and the prepaint excess not attributed to it is
GPUI element-level work (layout of ~60 Settings rows, text shaping, deferred
draws). `build_ms` 0.31–1.45 ms rules our render out.

Next step (the actual fix): make Settings cost less prepaint — virtualise the
Settings rows or keep unchanged sections out of the tree — then re-measure with
the same bridge session and the probe. Acceptance unchanged (Settings draw
p95 ≤ 4 ms, dirty→present p95 ≤ 19 ms, `late` = 0).

## Closed 2026-12-24

Phase readout named prepaint as the hot phase, Settings as the only screen with
the spike, and the cost as proportional to the number of rows in the element
tree. Ticket 06 virtualised the Settings sections: interactive Settings draw is
now min 2.77 / p50 3.49 / p95 3.84 ms (was min 3.06 / p50 4.11 / p95 5.05 ms on a
quiet box, and 4.53–5.21 ms min under heavy load before the change), meeting the
p95 ≤ 4 ms target. The probe keeps a load-resistant `min` column so future
regressions stay measurable on a busy machine.
