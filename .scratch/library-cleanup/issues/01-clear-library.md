# Add one-click Clear Home and Library in Settings

Status: Done

Spec: `../spec.md`.

## Scope

- New `Command::ClearLibrary` and coordinator `clear_library` implementation.
- Persistence helpers `Database::clear_media_items` / `clear_torrents`.
- New `DestructiveAction::ClearLibrary` confirmation copy/counts.
- Settings → Backup & Restore row and `settings.clear_library` registry entry.
- UI + persistence regression tests and docs.

## Comments

- Added Settings row plus search keywords, confirmation modal, coordinator
  clear, persistence cleanup, registry entry, UI test
  `settings_clear_library_clears_home_and_library_and_keeps_files` and
  persistence test
  `clear_library_command_removes_persisted_media_history_and_torrents_but_keeps_files`.
- Verified targeted UI/persistence tests.
