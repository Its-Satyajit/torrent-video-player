# 03 — Live X11 verification and docs

Status: resolved

## Goal

Verify the surface geometry and Library grid under X11 and update docs.

## Implementation

- Launch under X11, open Player, inspect embedded child-window geometry and
  screenshot controls; toggle fullscreen and confirm controls are visible above
  the bottom edge while playback continues; return to windowed.
- Seed/launch Library with torrent/local entries and confirm media cards render.
- Update `docs/UI_DESIGN.md` and `docs/roadmap/testing.md` with the new layout
  and remaining gaps.

## Acceptance criteria

- Live evidence confirms controls visible in fullscreen and media cards in
  Library.
- Docs match implementation; full checks pass.

## Comments

Verified under X11 with isolated HOME/XDG: windowed Player child surface
geometry 216,0 884x656 with sidebar and controls visible; `f` fullscreen made
app 1920x1080 with child surface 0,0 1920x976 and bottom controls legible in
OCR (e.g. `-10s`, `+10s`, `Stop`, time, `Leave Fullscreen`); Escape restored
windowed geometry. Library with seeded local history and a saved torrent
rendered wrapping 236 px media cards with badges, `No preview` placeholders,
titles, mono paths, progress and actions.
