# 02 — Library media-card grid

Status: resolved

## Goal

Present Library torrents and local files as thumbnail/poster-style media cards.

## Implementation

- Add reusable `media_card` widget in `src/ui/widgets.rs` with thumbnail area,
  placeholder play icon, title, mono subtitle, optional progress, and action
  slot.
- Replace Library torrent rows and local-file rows with responsive wrapping
  grids of media cards.
- Preserve existing button IDs, commands, thumbnails, progress and empty states.

## Acceptance criteria

- Cards use 16:9 thumbnails/placeholders and wrap to available width.
- All existing Library actions remain wired to the same commands.
- Empty states remain clear.

## Tests

- Full suite; live X11 visual verification in ticket 03.

## Comments

Added `media_card` in `src/ui/widgets.rs` (16:9 thumbnail/placeholder, status
badge, title, mono subtitle, optional progress, action slot). Library torrent
and local entries now render as wrapping 236 px cards preserving all existing
button IDs/actions and empty states.
