# 05 — Make `cargo run` fast enough to judge the UI

Status: open

## Problem

`[profile.dev]` only sets `debug = 0`; dependencies and app code are
unoptimized. Every reported number is ~2–6x worse in a dev build:

- software video frame: 11.6–14.3 ms p50 / 27–33 ms p95 (release 2.1–4.7 /
  5.7–6.5 ms) → playback 20–22 fps instead of 26–28.
- app render build: 0.2–0.7 ms (release 0.03–0.14 ms); GPUI layout/paint and
  text shaping are unoptimized too.
- Debug builds also force the AccessKit tree every frame when the debug bridge
  is on (`with_accessibility_forced` in `src/main.rs`), adding ~0.5–0.9 ms
  draw at 1100x760; in the dev-profile probe the a11y-forced home draw is
  16.6 ms (2.6 ms in release).

See `../spec.md`.

## Fix direction

- Add dependency optimization for dev/test:
  `[profile.dev.package."*"] opt-level = 2` (and decide whether app code gets
  `opt-level = 1` or stays 0 for debuggability); benchmark compile time before
  landing.
- Keep the a11y forcing tied to the bridge (already is) and document that
  `TVP_DEBUG_BRIDGE=0 cargo run` is the honest interactive profile.
- Measure before/after with `TVP_FRAME_LOG=1` + `--features frame-profiler`
  and `tests/frame_budget` in dev.

## Acceptance

- `cargo run` playback holds ≥ 45 fps for a 30 fps clip on this machine (and
  display rate after 01/02).
- Dev `Window::draw` on Home/Library within 2x of release.
- `cargo build` cold compile time increase acceptable (note it in the ticket).
