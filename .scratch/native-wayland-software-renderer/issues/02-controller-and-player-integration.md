# 02 — Wayland backend selection, player painting and frame scheduling

Status: resolved

## Goal

Use the software renderer automatically for native Wayland windows and paint
its frames in the GPUI player, without changing X11 behaviour.

## Implementation

- `PlayerController::ensure_backend` detects `RawWindowHandle::Wayland` before
  creating `EmbeddedSurface`; starts mpv with `vo=libmpv`, `hwdec=no`,
  `video-timing-offset=0` and creates `SoftwareRenderSurface`.
- Keep `software_frame`, `software_target_size`, stale-frame cleanup and
  `update_software_frame`; clear stale frame on open/stop.
- `AppView::update_surface_bounds` passes physical surface bounds to
  `set_software_surface_size`; tick renders pending frames, drops superseded
  `RenderImage`s via `cx.drop_image`, and switches to ~33 ms ticks while
  software playback is active.
- Player video area paints `img(frame).object_fit(Contain)` when a software
  frame exists.

## Acceptance criteria

- [x] X11 path remains native `wid` + `gpu-context=x11egl`.
- [x] Wayland never calls `EmbeddedSurface::create` / X11 child code.
- [x] Frame resizing requests a redraw; superseded images are dropped.
- [x] `cargo fmt --check`, `cargo check --all-targets`, clippy clean.

## Comments

Implemented across `src/playback/controller.rs`, `src/app.rs` and
`src/ui/player.rs`; no new warnings. Existing X11 path untouched except shared
layout/player render conditional.
