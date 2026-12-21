# 05 — Make `cargo run` fast enough to judge the UI

Status: done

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

## Comments

Added `[profile.dev] opt-level = 1` for app code and `[profile.dev.package."*"] opt-level = 2` for dependencies (debug = 0 kept; test inherits optimized profile). Documented the optimized dev build and the honest interactive profile (`TVP_DEBUG_BRIDGE=0 cargo run`) in README, `docs/DEBUG_BRIDGE.md` and `docs/PERFORMANCE.md`. Deterministic dev probe after the change: static home p50/p95 2.75/3.82 ms vs release 2.36/3.10; static library 2.41/2.84 vs 2.44/3.79; a11y-forced home 2.69/4.52 vs 2.51/3.68 (within 2x of release; previously dev a11y-forced home was 16.59 ms p50). Initial dependency opt-level rebuild took ~9 minutes on this machine (checked with `cargo check --locked --tests`); incremental rebuilds stay fast (~7 s for the debug_ui test binary, ~95 s for a release app rebuild). Live `cargo run` playback FPS was not re-captured in this headless session; run `TVP_FRAME_LOG=1 TVP_DEBUG_BRIDGE=0 cargo run` for the live check.
