# Frame drops across the app (and worse during playback)

Reported: 2026-12-20, by the user. Investigated 2026-12-21 — results, numbers
and tickets in `spec.md` (`issues/01`–`05`).

## Symptom

- Frame drops ("lag", stutter) everywhere in the UI: navigation, scrolling,
  hovering.
- Noticeably worse while a video plays in the player.

## What we already know

- Per-frame *derivation* cost was cut earlier today (see
  `.scratch/performance-audit-2026-12-20/spec.md`): Discover summary, episode
  context and the grouped media library are cached behind fingerprints, Library
  rows are cached, Discover renders a `uniform_list` of card rows, the Library a
  lazily built row list, and `SearchState` is no longer cloned per frame. So the
  remaining cost is unlikely to be one obvious hot function — it is probably
  volume (elements/layout/text shaping) or the redraw/present loop.
- The event tick (`src/app.rs`, the loop around line 333) notifies **every
  100 ms** normally and **every 33 ms** while the player is in
  `Opening | Buffering | Playing | Seeking` **and** the player uses the software
  renderer. Every tick re-renders the whole `AppView` tree.
- `AppView::render` runs `process_events`, thumbnail polling, stats polling
  (400 ms), surface bounds updates and then builds the entire UI.
- The player draws through a native video surface (`src/playback/render_surface.rs`)
  over/under the GPUI surface, so compositing between mpv and the wgpu swapchain
  is in play during playback.

## Hypotheses, cheapest to test first

1. **Redraw cadence, not render cost.** 33 ms ticks while playing mean ~30 full
   re-renders a second even when nothing changed. Fix: only notify when state
   actually changed (the tick already has `changed` flags), and drop the fast
   cadence to the position-sync rate it really needs.
2. **Full-tree re-render for small changes.** Player position/progress updates
   notify the whole view; consider a sub-view (player chrome) or throttling
   position redraws to 4–10 Hz.
3. **Present/compose path during playback.** Check whether the app renders
   through the software renderer while mpv owns a GL surface (the code has a
   `has_software_renderer()` branch); mixed software/wgpu/mpv compositing is a
   classic stutter source. Look at present mode / vsync and whether the video
   surface forces a full-window recomposite each frame.
4. **Element volume.** Library/Discover/Hero/Docs pages build many small nodes
   (text shaping dominates). Measure node counts per screen; the a11y tree
   (`set_a11y_forced(true)` in tests, and the debug bridge when enabled) makes
   this dramatically more expensive — confirm it is off in normal use.
5. **Images.** Posters/stills are decoded per frame if the image cache misses;
   check the decoded-image cache keys and whether thumbnails are re-read from
   disk. Player thumbnails/hover previews may be worst.
6. **Timers fighting each other.** Thumbnail polling, stats polling, position
   save, subtitle sync, event tick, and mpv property polling each wake the app;
   count the wakeups per second during playback.

## Measurement plan

1. Instrument frame time: log a rolling p50/p95 of `AppView::render` duration and
   of the whole frame (start of render → after present) under
   `TVP_FRAME_LOG=1`, grouped by screen and by playback status.
2. Count wakeups/s and `cx.notify()` calls/s per source (add a counter to the
   notify helper) to confirm hypothesis 1.
3. Count elements and text runs per screen (debug snapshot already exposes
   component counts — extend it with a total).
4. `perf record`/`samply` a 30 s session in each state: idle Home, scrolling
   Discover with 300 results, Library with 500 entries, playback of a torrent
   stream vs. a local file. Compare software vs. hardware renderer paths.
5. Re-run with the a11y tree forced off vs. on to bound that cost.

## Acceptance

- Idle Home and static screens: no dropped frames with the app focused.
- Scrolling Discover/Library: frame time under ~8 ms p95 at 300 results /
  500 entries.
- Playback: video plays smoothly, UI stays responsive (controls visible,
  seeking responsive) with the same numbers as without playback.
- Numbers recorded in `.scratch/performance-audit-*/spec.md` next to the earlier
  measurements so the next change is debuggable.

## Notes for tomorrow

- Start with hypothesis 1: it is small, safe, and would explain "the whole app
  drops frames, worse while playing" — 33 ms full-app re-renders during playback.
- Screenshot/debug tooling on hand: `tests/debug_ui.rs` (real layout +
  a11y tree), `tests/ui_screenshots.rs` (10 shots), `TVP_FRAME_LOG` style probes
  were used before and deleted afterwards — recreate as needed.
- Remember the repo's gates: `cargo fmt --check`, `cargo clippy --tests`,
  `cargo test --locked`, screenshots. CI stays parked.
