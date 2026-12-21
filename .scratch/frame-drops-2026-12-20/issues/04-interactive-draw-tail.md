# 04 — Cut the interactive draw tail (Settings and input-driven frames)

Status: open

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
