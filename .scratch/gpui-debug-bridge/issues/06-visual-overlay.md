# 06 — Ctrl+Shift+D visual debug overlay

Status: resolved

## Acceptance criteria

- [x] Ctrl+Shift+D toggles a debug-only overlay showing window dimensions,
      component bounds, IDs, labels, focus indicator and overflow warnings.
- [x] Overlay does not block clicks/typing and does not appear in the
      accessibility tree or component snapshot.

## Comments

Implemented debug-only `src/ui/debug_overlay.rs`, bound to `ctrl-shift-d` in
debug builds, rendered from `snapshot::ui_snapshot`. Shows window dimensions,
component boxes/IDs/labels/roles/WxH, focused yellow highlight, red overflow
boxes and bottom warning list. Uses `aria_hidden` and non-interactive divs:
verified hidden from `get_ui_tree`/snapshot and clicks underneath still work
(`tests/debug_ui.rs` + live X11 screenshot diff and nav.history click through
overlay).
