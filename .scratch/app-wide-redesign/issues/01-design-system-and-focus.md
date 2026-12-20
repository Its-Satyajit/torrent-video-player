# Design tokens, shared GPUI-CE primitives and global keyboard focus

Status: implemented and verified (2026-12-20)

Verified: `src/ui/theme.rs`, `src/ui/widgets.rs`, `src/ui/focus.rs`; `tests/debug_ui.rs::debug_snapshot_lists_stable_ids_bounds_focus_and_navigation_works` asserts focus and tab stops, `debug_actions_type_focus_toggle_and_overlay` drives real keystrokes.

Align theme tokens with the app-wide palette; add shared components (buttons, icon buttons, tabs, switches, progress, cards, dialogs/popovers, focus rings); make shared widgets focusable/tab stops; add global Tab/Shift+Tab actions and visible focus styles without breaking TextInput.
