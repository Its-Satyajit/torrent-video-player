# 01 — Denser plugin rows

Status: resolved

## Acceptance criteria

- [x] Plugin rows use tighter padding, gaps and compact header/reliability
      spacing.
- [x] All existing information and all four actions (Update, Enable/Disable,
      Reset score, Remove) remain visible with the same stable IDs.
- [x] Existing plugin page snapshot test asserts compact row height and that
      every detail/action component is still present.
- [x] `cargo fmt`, `cargo clippy --all-targets -- -D warnings` and debug UI
      tests pass.
