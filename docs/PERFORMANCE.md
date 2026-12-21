# Performance measurement

Frame-time instrumentation lives in `src/perf.rs` and is off by default.

## Live frame log

```sh
TVP_FRAME_LOG=1 cargo run --release                    # app-side timings only
TVP_FRAME_LOG=1 cargo run --release --features frame-profiler   # + GPUI histograms
```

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

`TVP_DEBUG_BRIDGE=0` turns off the debug bridge and its forced accessibility
tree, which adds to draw time in debug builds.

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
