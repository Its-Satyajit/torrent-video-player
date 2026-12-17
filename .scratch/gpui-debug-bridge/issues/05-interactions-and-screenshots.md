# 05 — UI interactions and real window screenshots

Status: resolved

## Acceptance criteria

- [x] `click` works by stable element ID (preferred) or coordinates using GPUI
      accessibility/input dispatch; `type_text` and `press_key` use GPUI input
      dispatch and log redacted interactions.
- [x] Interaction commands reject unknown IDs, invalid keys/oversized text and
      return structured results; a follow-up snapshot observes the effect.
- [x] `get_screenshot` captures the actual app window on X11, saves a PNG under
      the debug output directory, returns dimensions/screen/optional UI snapshot,
      and reports unsupported clearly on Wayland-native windows.

## Comments

Implemented `src/debug/actions.rs` and `src/debug/screenshot.rs`.

- `click` by stable ID uses AccessKit Click; coordinate click dispatches GPUI
  pointer events; `type_text` focuses optional ID then dispatches characters;
  `press_key` parses GPUI keystroke syntax; interactions log redacted `[action]`
  entries under `ui-N` cid and refresh the frame before responding.
- Live X11 verified settings navigation/toggle, magnet typing redaction,
  invalid local path error, coordinate dismiss click, Ctrl+Shift+D via
  `press_key`, and follow-up snapshots. Screenshot produced real 1100x760 PNG
  (`112,998`/`124,096` bytes; pixel sample matched dark UI palette); overlay
  screenshot differed (`175,016` bytes). Wayland-native returns structured
  `unsupported`.
