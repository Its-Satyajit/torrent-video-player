# 07 — Automated GPUI interaction tests

Status: resolved

## Acceptance criteria

- [x] Tests use actual `gpui-ce` test-support APIs (`TestApp`/`TestAppContext`,
      `simulate_click`/`simulate_keystroke`/`draw`, a11y tree/bounds).
- [x] Cover navigation, buttons, text input, focus, settings toggles,
      shortcuts, download transitions (AwaitingSelection→Queued→Paused) and
      player screen controls/seek bar status.
- [x] All tests and clippy/fmt checks pass.

## Comments

Added `gpui-ce` `test-support` dev-dependency and `tests/debug_ui.rs` using
`TestAppContext`/`VisualTestContext`, forced a11y tree, `actions`, `snapshot`
and GPUI key simulation. Five tests cover UI tree/stable IDs/bounds/focus/
parent-child, navigation, text input focus/value, settings toggle state,
Ctrl+Shift+D overlay toggle/exclusion/click-through, ID and coordinate clicks,
torrent metadata resolution → select → Start → Pause → Resume through UI,
local headless-mpv playback → seek bar/status/Play-Pause labels → `space`
shortcut pause → Play click resume. `cargo test` passes 103 tests; clippy
`--all-targets -- -D warnings` is clean; `cargo fmt --check` clean.
