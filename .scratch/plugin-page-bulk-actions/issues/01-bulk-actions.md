# 01 — Plugin page bulk actions and persistent selection

Status: implemented and verified

## Acceptance criteria

- [x] Per-row plugin selection checkboxes and selection bar with
      `Select all results`, `Clear selection`, selected count, and bulk
      `Enable selected` / `Disable selected` / `Remove selected`.
- [x] Search query and filter changes preserve selection; hidden selected
      plugins still count and receive bulk actions.
- [x] `Select all results` adds current displayed results without dropping
      earlier selections; earlier selections can be deselected or cleared.
- [x] Bulk enable/disable/remove coordinator commands with clear status
      messages and confirmation for bulk removal.
- [x] Registry, docs, README and tests updated; row-level reliability
      `Reset score` control remains available.

## Comments

Verified with `coordinator_bulk_plugin_actions_enable_disable_and_remove` in
`tests/search_plugins.rs` and
`plugins_page_bulk_selection_persists_across_search_and_actions_apply_to_all`
in `tests/debug_ui.rs`.
