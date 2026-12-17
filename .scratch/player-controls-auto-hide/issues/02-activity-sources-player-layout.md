# 02 — GPUI + X11 activity sources and dynamic player layout

Status: resolved

## Goal

Feed activity into the state machine and collapse/restore player controls and
video bounds without breaking Wayland.

## Implementation

- Add `XQueryPointer` polling to `X11Surface`; expose
  `EmbeddedSurface::poll_pointer_moved` and
  `PlayerController::poll_surface_pointer_moved` (false when no X11 surface).
- Add `AppView` controls state; tick polls X11 pointer only on Player screen,
  feeds activity, syncs playback status and notifies on visibility change.
- Add GPUI `.on_mouse_move` on the app root and reset activity in
  `handle_command` for keyboard playback controls.
- Pass controls visibility into `compute_surface_bounds`; conditionally render
  the controls panel in Player.
- Ensure no X11 path executes for Wayland windows.

## Acceptance criteria

- X11 child pointer movement reveals hidden controls.
- GPUI mouse movement works for non-child areas and Wayland UI.
- Surface bounds expand/shrink with controls visibility.

## Comments

X11Surface now stores bounds and polls `XQueryPointer`, returning true only
for pointer movement inside the child window; `EmbeddedSurface` and
`PlayerController` expose `poll_surface_pointer_moved` (false when no X11
surface exists, so Wayland never calls X11). AppView tick polls only on Player,
feeds activity and syncs playback status; app root `.on_mouse_move` and
`handle_command` also record activity through the shared state machine. Player
render conditionally builds the controls panel and `update_surface_bounds` uses
the controls visibility state.
