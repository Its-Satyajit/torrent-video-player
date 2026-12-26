# ADR 0006 - Window on native Wayland first, fall back to X11

Status: accepted (implemented 2026-12-18)

Date: 2026-12-18

## Context

The app previously preferred X11 whenever `DISPLAY` was set, because libmpv can
embed its video output into an X11 child window through the `wid` option. Most
current Linux desktops are native Wayland sessions with XWayland running
alongside, so `DISPLAY` is set even when the session is Wayland. The startup
policy therefore put almost every modern user on the compatibility path
(XWayland), while native Wayland was only used when no X server was present.

Two rendering paths already exist in `src/playback`:

- **X11:** `EmbeddedSurface` creates a child X11 window and libmpv renders into
  it (`vo=gpu`, `gpu-context=x11egl`). Hardware accelerated, but the video is
  drawn by a separate native window, so GPUI cannot paint anything over it.
- **Native Wayland:** libmpv renders frames through its software render API
  (`MPV_RENDER_API_TYPE_SW`) into a buffer that GPUI uploads as a
  `RenderImage`. CPU bound, capped at 960 px on the long side
  (`MAX_SOFTWARE_FRAME_DIMENSION`), but the video becomes ordinary GPUI content,
  so overlays (buffering, finished, error) can be drawn on top of it.

## Decision

Native Wayland is the default whenever the session offers it, with X11 as the
fallback. `gpui_ce_platform::linux(WindowingModes::WAYLAND | X11)` is used, and
gpui's `select_backend` checks `WAYLAND_DISPLAY` before `DISPLAY`.

Escape hatches, in `src/main.rs::windowing_preference`:

| Setting | Result |
|---|---|
| (unset) | Wayland first, X11 fallback |
| `SWARMIO_WINDOWING=wayland` / `SWARMIO_FORCE_WAYLAND=1` | Wayland only |
| `SWARMIO_WINDOWING=x11` / `SWARMIO_FORCE_X11=1` | X11 only (needed for X11-only video embedding, and for window-capture tooling) |

## Consequences

- Wayland sessions get the native path; X11 sessions and XWayland-only setups
  keep working without configuration.
- Video on Wayland costs more CPU. The software frame copy was simplified to a
  per-row block copy plus an alpha pass instead of a per-pixel conversion loop,
  and the frame size cap keeps the buffer at roughly 0.5–2 MB per frame.
- Player state overlays are only drawn on the Wayland (software) path. On X11
  the mpv child window covers the video area, so the same information stays in
  the control panel, which is always visible for non-playing states.
- The debug bridge's window screenshot uses `XGetImage`, so it only works on
  X11-style windows and, in some compositors, not at all. Verification of the
  Wayland path uses state snapshots, logs and window screenshots taken by the
  desktop's screenshot tool instead.
