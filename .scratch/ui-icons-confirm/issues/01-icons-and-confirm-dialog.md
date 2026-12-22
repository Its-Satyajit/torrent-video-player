# 01 — Icon primitives and destructive confirmation dialog

Status: resolved

## Acceptance criteria

- [x] Icon-bearing button helpers and icon-only button with tooltip in widgets.
- [x] Top-nav and player icon buttons expose tooltips.
- [x] Icons added to primary/operational actions without crowding passive ones.
- [x] Generic destructive confirmation dialog rendered above other dialogs.
- [x] Escape and Cancel dismiss with default focus on Cancel (or the typed-input
      field for permanent actions).
- [x] Typed confirmation for delete-files and restore-backup.
- [x] All destructive call sites migrated; component registry and docs updated.
- [x] UI tests cover cancel/no-op, click confirmation and typed acknowledgement.

## Comments

Implemented `DestructiveAction` + `confirm.*` modal in `src/app.rs`,
`*_with_icon`/`icon_only_button`/`tooltip_text` in `src/ui/widgets.rs`, and
migrated every destructive action in details, library, downloads, history,
media details, plugins and settings. `tests/debug_ui.rs` now verifies cancel,
confirmation labels, Escape dismissal and the typed `DELETE` guard.
