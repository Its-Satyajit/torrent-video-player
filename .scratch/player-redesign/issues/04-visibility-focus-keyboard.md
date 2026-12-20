# Intelligent visibility, focus and keyboard accessibility

Status: implemented and verified (2026-12-20)

Verified: `src/ui/player_controls.rs` auto-hide state machine; `tests/debug_ui.rs` keystroke assertions.

Extend auto-hide state with focus-within, menu-open, pointer-hover and reduced
motion handling plus gentle fade; implement player keyboard actions (Space,
arrows, M, F, C, Escape, Tab/Shift+Tab, Enter/Space activation), focus
restoration for menus, visible focus styles, and never hide controls while
focus is inside them.
