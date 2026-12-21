# 01 — Event-driven, vsync-paced video frame presentation

Status: open

## Problem

The event tick (`src/app.rs`, `tick_task`) awaits `timer(33 ms)` and then runs
the work in the same loop, so during playback the period is 33 ms + work:
26.4–28.7 fps in release, 20–22 fps in debug, regardless of whether the clip is
30 or 60 fps. Every tick also calls `cx.notify()` after producing a software
frame, forcing a full-window redraw, and the 33 ms cadence is not aligned to
vsync (Fifo, latency 2), so spacing jitters 35–40 ms (judder).

Measured: 1080p60 plays at 26–27 frames/s (~44 % of frames shown); 1080p30 at
27/s; interval p95 39–40 ms. See `../spec.md`.

## Fix direction

- Let mpv's render update callback (`SoftwareRenderSurface::new` sets
  `on_update`) wake the UI instead of polling at 33 ms: e.g. send on a channel
  that a GPUI foreground task awaits, or request an animation frame from the
  callback, and only request a draw when a new video frame exists or UI state
  changed. Do not busy-poll when paused/buffering with no new frame.
- Pace presentation to vsync: render the frame inside the draw/next-frame
  callback rather than in a free-running timer, and take the video frame time
  from the start of the wait, not after the work (`await(tick_end)` style).
- Keep `update_software_frame` off the 100 ms tick; call it in the same
  foreground task that handles the wake, and drop the 33 ms branch of the tick
  interval.
- Do not notify when no new frame was produced and no UI state changed.

## Acceptance

- 30 fps and 60 fps clips on a 60 Hz output: `sw_frames/s` ≈ source fps (≥ 55
  for 60 fps content), `interval_ms` p50 16.7 ± 1 ms, p95 − p50 ≤ 2 ms.
- Paused or buffering with no new mpv frame: no periodic redraws
  (`tick_notifies` ≈ 0, `frames/s` ≈ 0).
- Release and debug playback both hold display rate (debug after 02/05).
- Numbers recorded in `../spec.md`.
