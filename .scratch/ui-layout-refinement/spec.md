# UI layout refinement — specification

## Problem

After the sidebar shell refresh, the native libmpv child surface bounds were
still calculated from the removed top toolbar and ignored the sidebar and the
new controls layout. In fullscreen the child surface covered the whole window,
hiding GPUI player controls. The Library also still rendered torrents and local
files as rows rather than the requested poster/thumbnail grid.

## Goal

Fix the embedded surface geometry so the video area exactly matches the GPUI
layout in windowed and fullscreen Player, and turn the Library into a responsive
media-card grid with reusable card presentation, preserving all existing
actions and commands.

## Out of scope

- Player control auto-hide (native child window receives pointer events over
  the video area; requires a dedicated input-forwarding design).
- Playback, torrent, streaming, or persistence behaviour changes.
- New dependencies or additional screens.

## Acceptance criteria

- A pure `compute_surface_bounds` helper computes physical surface rectangles
  from viewport, scale, sidebar visibility, notification visibility and player
  controls height; unit tests cover windowed, fullscreen, notification, scaled
  and tiny-window cases.
- Layout constants are shared between the sidebar, notification, player
  controls, and surface bounds calculation.
- Windowed Player video sits to the right of the sidebar and above the player
  controls; fullscreen Player video fills the width above the visible controls.
- Library torrents and local files render as responsive thumbnail/media cards
  with existing Details/Play/Pause/Resume/Remove and local Play actions.
- Existing tests pass; live X11 verification confirms windowed/fullscreen
  player controls remain visible and the Library grid renders.
