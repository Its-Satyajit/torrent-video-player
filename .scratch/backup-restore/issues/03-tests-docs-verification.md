# Tests, docs and verification

Status: implemented and verified

## Requirement

Backup module tests, a UI test for the Settings group, README and
`docs/BACKUP.md`, and a live backup/restore of the real data directory.

## Acceptance

- Suites green, clippy/fmt clean.
- Live: create a backup from the running app, restore it, verify torrents,
  media items, history and plugins are back.

## Comments

2026-12-19: `docs/BACKUP.md`, README Settings bullet, spec/format table.
Tests: backup unit tests, `library_backup_and_restore_round_trip`,
`restoring_a_foreign_file_is_rejected`,
`settings_data_section_offers_backup_and_restore`. End-to-end check on a copy of
the real data directory: backup → tamper a plugin → restore → plugin bytes and
9 media items identical, notifications
"Backup saved: 0 torrents, 9 media items, 4 plugins." /
"Restored … Restart Torrent Video Player to load the restored library."
Full suite green, clippy/fmt clean. Not driven live through the OS file
dialogs (no automation for them in this environment).
