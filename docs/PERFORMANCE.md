# Performance measurement

Frame-time instrumentation lives in `src/perf.rs` and is off by default.

## Live frame log

```sh
TVP_FRAME_LOG=1 cargo run --release                    # app-side timings only
TVP_FRAME_LOG=1 cargo run --release --features frame-profiler   # + GPUI histograms
TVP_FRAME_LOG=1 cargo run --features frame-profiler    # optimized dev build
TVP_FRAME_LOG=1 TVP_DEBUG_BRIDGE=0 cargo run           # honest interactive dev profile
```

The dev/test profiles build app code with `opt-level = 1` and dependencies
with `opt-level = 2` (`Cargo.toml`), so `cargo run` is usable for judging
interactive frame times and playback without a release build. The debug bridge
still forces the accessibility tree in debug builds; use
`TVP_DEBUG_BRIDGE=0` when measuring interactive frames (or `--release` for the
final numbers).

With `TVP_FRAME_LOG=1` every 5 s one `[perf]` line is printed to stderr and
written to `app.log`. Fields:

- `frames/s`, `interval_ms` p50/p95/max — `AppView::render` calls and the gap
  between them.
- `build_ms` — time spent building the element tree in `AppView::render`.
- `sw_frames/s`, `sw_ms` — software video frames produced per second and the
  time `update_software_frame` spent on the UI thread (mpv swscale + copy +
  alpha pass + `RenderImage` wrap).
- `tick_ms`, `ticks/s`, `tick_notifies/s` — event-tick cost and how often the
  tick asked for a redraw.
- `screen`, `status`, `viewport`, `scale`.

`--features frame-profiler` enables `gpui-ce/profiler` and adds GPUI's own
histograms for the same 5 s window (and cumulative counters):

- `draw_ms` — `Window::draw` (layout, text shaping, paint into the scene).
- `dirty_to_present_ms` — first invalidation through presentation.
- `present_interval_ms` — gap between presented frames while animating.
- `input_latency_ms`, `events_per_frame` — input to presented frame.
- `on_time`, `late`, `missed_refreshes` — frames vs the display refresh budget.
- `phases_ms rl=… pre=… paint=…` — p50/p95 of GPUI's three draw phases
  (`request_layout`, `prepaint`, `paint`) for the frames in this window, read
  from the foreground journal.
- `top_views[…]` — the `AppView`/child-view phases above GPUI's 500 µs floor,
  sorted by total self time with the per-frame maximum and how many frames they
  appeared in. The UI is one root view, so a screen-wide cost shows up as
  `AppView:<phase>`; a phase that spikes without a matching view entry is
  element-level work inside GPUI (layout, text shaping, deferred draws).

`TVP_DEBUG_BRIDGE=0` turns off the debug bridge and its forced accessibility
tree, which adds ~0.5–0.9 ms to draw time in debug builds.

## Deterministic probe

```sh
cargo test --release --test frame_budget -- --ignored --nocapture
```

Times `Window::draw` on the test platform (fonts loaded, a11y off and on) for
static screens with a large synthetic library/search, scrolling, hovering, and
the player chrome. Useful for catching element-volume regressions such as a
non-virtualized list.

## Measured numbers

Frame-drop investigation 2026-12-21: `.scratch/frame-drops-2026-12-20/spec.md`.
Earlier CPU-side hot-path audit: `.scratch/performance-audit-2026-12-20/spec.md`.

Dev-profile optimization (ticket 05, test platform): with app code at
`opt-level = 1` and dependencies at `opt-level = 2`, the dev probe measured
static home p50 2.75 ms / p95 3.82 ms (release 2.36 / 3.10), static library
2.41 / 2.84 ms (release 2.44 / 3.79), and a11y-forced home 2.69 / 4.52 ms
(previously 16.59 ms p50 unoptimized; release 2.51 / 3.68). Downloads with 500
torrents is virtualized: static downloads measured 2.71 / 3.20 ms p95 in dev
and 2.80 / 3.02 ms in release (previously 103.88 / 106.09 ms). The first build
after switching dependency opt-level took ~9 minutes on this machine; later
app-only rebuilds are incremental (debug_ui test binary ~7 s, release app
~95 s). Run live playback checks with `TVP_FRAME_LOG=1 TVP_DEBUG_BRIDGE=0
cargo run` and `--features frame-profiler` for final numbers.
