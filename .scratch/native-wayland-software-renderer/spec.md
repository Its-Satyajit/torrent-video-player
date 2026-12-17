# Native Wayland software video rendering — specification

## Problem

libmpv's `wid` option embeds video into an X11/Win32 drawable only. On native
Wayland the GPUI window exposes a `wl_surface`, so the X11 child-surface path
cannot be used; previously the player reported an explicit backend error and
could not show video when `TVP_FORCE_WAYLAND=1` (or on a Wayland-only session).

## Goal

Play local and torrent video on native Wayland without X11/XWayland while
keeping the existing X11 native `wid` path as the preferred Linux route when
`DISPLAY` is set:

- On Wayland, create mpv with `vo=libmpv`, `hwdec=no`,
  `video-timing-offset=0` and a software render context
  (`MPV_RENDER_API_TYPE_SW`).
- Render BGRA frames through mpv's software renderer into an aligned CPU buffer
  and wrap them in GPUI `RenderImage`s painted in the player video area.
- Drive frame updates from mpv's update callback and the player tick, with a
  frame-size cap (960 px longest side) to keep CPU rendering bounded.
- Keep controls auto-hide display-server agnostic (GPUI mouse/key events on
  Wayland; X11 child pointer polling remains X11-only).

## Out of scope

- GPU-accelerated Wayland rendering / OpenGL Render API embedding.
- Pointer-driven controls reveal live verification under native Wayland (the
  shared GPUI mouse-move listener is unchanged; X11 polling is skipped).
- Windows/macOS rendering backends.

## Acceptance criteria

- [x] `SoftwareRenderSurface` wraps the mpv software render context, converts
  `bgr0` output to BGRA with opaque alpha, and has a deterministic size helper.
- [x] `SoftwareRenderSurface::new(&Mpv)` creates the render context; update
  callback marks frames pending; drop frees the render context before mpv core.
- [x] Wayland window detection selects the software backend; X11 path remains
  unchanged (`wid` embedding + `gpu-context=x11egl`).
- [x] Player renders the latest `RenderImage` and drops superseded images from
  the GPUI atlas; tick runs at ~33 ms while software playback is active.
- [x] Automated test renders a real video frame through the software renderer
  and verifies dimensions, alpha and non-flat BGRA pixels.
- [x] Live forced-Wayland check (`TVP_FORCE_WAYLAND=1`, KDE Plasma Wayland):
  local MP4 opens with no backend error, animated frames paint in the GPUI
  window, and controls auto-hide after 3 s of playback.
- [x] Docs/ADR/roadmap/evidence/licence audit updated honestly (including
  unverified Wayland audio/pointer-reveal manual checks).
