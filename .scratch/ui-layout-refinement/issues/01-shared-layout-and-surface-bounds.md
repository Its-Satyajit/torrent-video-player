# 01 — Shared layout constants and exact embedded surface bounds

Status: resolved

## Goal

Make the X11 child video surface match the GPUI layout in every Player state.

## Implementation

- Add `src/ui/layout.rs` with sidebar width, notification height, and player
  controls height constants; use them in shell, notification and player panels.
- Add `SurfaceBounds` and `compute_surface_bounds(...)` to
  `playback/render_surface.rs`.
- Update `AppView::update_surface_bounds` to use the helper with current sidebar
  visibility, notification state, fullscreen state and scale factor.
- Add unit tests for windowed, fullscreen, notification, scaled and tiny
  viewport cases.

## Acceptance criteria

- Windowed surface excludes sidebar width and player controls.
- Fullscreen surface fills width but leaves the controls panel uncovered.
- Shared constants prevent layout drift.

## Tests

- Unit tests for `compute_surface_bounds`; full suite.

## Comments

Added `src/ui/layout.rs` (`SIDEBAR_WIDTH = 216`, `NOTIFICATION_HEIGHT = 44`,
`PLAYER_CONTROLS_HEIGHT = 104`) used by shell, notification, player controls and
`compute_surface_bounds` in `playback/render_surface.rs`. Unit tests cover
windowed (x=216, 884x656 at 1100x760), fullscreen (1920x976 at 1920x1080,
leaving controls visible), notification offset, 1.25 scale, and tiny viewport.
Live X11 geometry confirmed child window 216,0 884x656 windowed and 0,0
1920x976 fullscreen; fullscreen OCR now shows controls.
