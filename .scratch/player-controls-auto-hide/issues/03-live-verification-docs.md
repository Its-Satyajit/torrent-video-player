# 03 — Live X11/Wayland verification and docs

Status: resolved

## Goal

Verify auto-hide under X11 and confirm Wayland UI still starts without X11
surface assumptions; document behaviour and remaining Wayland video limitation.

## Implementation

- Live X11 run: playback hides controls after timeout, pointer movement over
  the embedded video reveals them, pause keeps controls visible, resume hides.
- Wayland smoke (`TVP_FORCE_WAYLAND=1`): UI window launches; confirm no X11
  pointer path is required. Note native Wayland video embedding remains future
  Render API work.
- Update `docs/UI_DESIGN.md`, `docs/roadmap/testing.md` and audit notes.

## Acceptance criteria

- X11 behaviour observed in screenshots/OCR and child geometry changes.
- Wayland smoke passes; docs are explicit about the remaining Wayland video
  embedding limitation.

## Comments

Live X11 verification with `/tmp/tvp_gui_long.mp4`: playing hid controls and
expanded the embedded child surface from 216,0 884x656 to 216,0 884x760 (no
control OCR); moving the pointer over the embedded video revealed controls and
restored 656 height; Space pause kept controls visible for 4 s with Paused; Space
resume hid them again after 3 s; moving over the GPUI sidebar also revealed them,
covering the non-child activity path used on Wayland. Forced Wayland launch
(`TVP_FORCE_WAYLAND=1`, WAYLAND_DISPLAY=wayland-1) rendered the Home window and
logged the existing explicit X11/XWayland embedding limitation; no X11 pointer
path executes without an X11 surface. Docs updated.
