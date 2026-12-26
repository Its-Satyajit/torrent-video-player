# ADR 0002 — Video rendering: native surface embedding

Status: accepted

## Context

libmpv can render through its Render API into an application OpenGL context, or
render into a native child window (`wid` on X11). Sharing GPU resources between
libmpv's renderer and GPUI-CE's renderer is not established by the documented
APIs alone.

## Decision

Render video by attaching mpv to the GPUI window's native handle (`wid` on
X11), positioned by the UI layout. Prefer X11 on Linux when `DISPLAY` is set;
fall back to Wayland/platform default, with `SWARMIO_FORCE_WAYLAND=1` override. The
UI renders chrome/controls around the native surface; the surface is hidden
when not on the Player screen.

## Consequences

- No GPU context sharing required; works with the installed mpv build.
- X11 is the reliable path; Wayland embedding depends on platform support.
- The Render API in-process path stays open as a future upgrade if surface
  embedding causes issues.

## Amendment 2026-12-17 — native Wayland verified unsupported

Live verification of `SWARMIO_FORCE_WAYLAND=1` on KDE Plasma Wayland confirmed that
libmpv's `--wid` is an X11/Win32 option: passing a `wl_surface` pointer leaves
the embedded video area black while playback advances. At that point the app
rejected native Wayland video embedding with an explicit backend error and
continued to prefer X11/XWayland whenever `DISPLAY` is set. Proper Wayland
rendering requires the libmpv Render API path noted above.

## Amendment 2026-12-17 — native Wayland software rendering

Native Wayland is now supported through libmpv's software render API
(`MPV_RENDER_API_TYPE_SW`), without changing the X11 native `wid` path:

- When the GPUI window handle is `RawWindowHandle::Wayland`,
  `PlayerController::ensure_backend` starts mpv with `vo=libmpv`, `hwdec=no`,
  `force-window=no` and `video-timing-offset=0`, then creates a
  `SoftwareRenderSurface`.
- `SoftwareRenderSurface` renders `bgr0` frames into an aligned CPU buffer
  (64-byte stride, 8-byte aligned storage) and converts them to BGRA with
  opaque alpha for a GPUI `RenderImage`; an mpv update callback marks new frames
  pending and the player tick (about 33 ms while playing) repaints them. The
  target frame is capped at 960 px on the longest side to bound CPU cost;
  superseded images are dropped from the GPUI atlas.
- The X11 path remains preferred whenever `DISPLAY` is set and still embeds
  via `wid` + `gpu-context=x11egl`. Display-server detection happens before any
  X11 child-window call.

Consequences: native Wayland playback is CPU-rendered (not GPU context
sharing) and capped at 960 px; X11 keeps hardware-accelerated mpv output. A
GPU-accelerated libmpv Render API path for Wayland remains an optional future
upgrade. Controls auto-hide remains display-server agnostic.
