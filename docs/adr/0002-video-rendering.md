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
fall back to Wayland/platform default, with `TVP_FORCE_WAYLAND=1` override. The
UI renders chrome/controls around the native surface; the surface is hidden
when not on the Player screen.

## Consequences

- No GPU context sharing required; works with the installed mpv build.
- X11 is the reliable path; Wayland embedding depends on platform support.
- The Render API in-process path stays open as a future upgrade if surface
  embedding causes issues.
