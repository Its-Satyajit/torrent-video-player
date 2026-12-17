# 02 — Stable hierarchical UI IDs and component registry

Status: resolved

## Acceptance criteria

- [x] Interactive controls and screen roots use documented hierarchical IDs
      (e.g. `home.add_torrent`, `player.seek_bar`, `settings.resume_toggle`).
- [x] Controls expose role, accessible label, value/state and accessibility ID.
- [x] Component metadata registry maps IDs/patterns to type, screen, label and
      shortcut metadata; registry test checks uniqueness.

## Comments

Implemented in `src/ui/component_registry.rs` (static IDs + dynamic patterns,
uniqueness test) and annotated across all screens/sidebar/widgets/TextInput
with roles, labels, values/selection/toggled state, `accessibility_id`, and
`debug_selector`. Verified by `tests/debug_ui.rs` (`home.add_torrent`,
`home.torrent_input`, `nav.library`, `settings.resume_toggle`, `player.seek_bar`,
file rows/select/start/pause/resume, downloads rows) and live X11
`get_ui_tree` (16 components on Home with bounds/focus/parent-child links).
