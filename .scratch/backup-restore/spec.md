# Library and plugin backup / restore

Status: implemented and verified (2026-12-20)

Verified: `src/backup.rs`, `src/persistence/`; `tests/persistence_and_coordinator.rs::library_backup_and_restore_round_trip` and `tests/debug_ui.rs::settings_data_section_offers_backup_and_restore`; `docs/PACKAGING.md`.

## Goal

The user can save the whole app state that cannot be re-downloaded into one
portable file and restore it on the same or another machine: library metadata,
playback history, media items, inspections, settings, installed search plugins,
saved plugin torrents, posters and torrent resume state.

Downloaded video files are deliberately excluded — they can be downloaded
again, and including them would turn a 3 MB backup into hundreds of GB.

## Format

`.tvpbackup` = zip archive with a JSON manifest:

| Entry | Contents |
|---|---|
| `manifest.json` | `format` (1), `app`, `app_version`, `schema_version`, `created_at`, `download_dir`, `counts`, `plugins[]`, `entries[]` |
| `library.sqlite3` | consistent snapshot of the database (`VACUUM INTO`, no WAL/SHM) |
| `plugins/<engine>.py` | installed Nova plugins, verbatim |
| `artwork/<file>` | downloaded posters and artwork |
| `torrent-state/<file>` | `session.json`, tracker cache, `.torrent` and `.bitv` resume data |

Never included: `thumbnails/`, `search/work/`, `search/torrents/` (hand-off
fetch cache), `search/plugin-home/`, `debug/`, `app.log`, `*.sqlite3-wal`,
`*.sqlite3-shm`, the download directory.

## Behaviour

- **Back up** (Settings → Data → “Back up library…”): save dialog, writes one
  `.tvpbackup` file, reports size and what it contains. The database snapshot is
  taken through `VACUUM INTO` so a running app produces a consistent file.
- **Restore**: open dialog, validate the manifest (`app`, `format`, schema
  version not newer than this build), then:
  1. write a safety copy `pre-restore-<timestamp>.tvpbackup` next to the chosen
     file;
  2. extract into a staging directory inside the data dir;
  3. replace `library.sqlite3` (+ remove WAL/SHM), `search/engines/*.py`,
     `artwork/`, `search/torrents/`, `torrent-state/`;
  4. restart the app so every subsystem reloads the restored state.
- A corrupt, foreign or newer-schema file is rejected before anything is
  touched.
- Restoring replaces rather than merges; plugins come back exactly as backed up,
  including disabled ones.

## Security

Plugins are executable Python, so a backup is trusted code. The Settings
section says this plainly; the user chooses the file themselves, and no plugin
runs until a search or capability check after the restart.

## Acceptance

- Round trip on a temp data directory reproduces database rows, plugin files,
  artwork and torrent state byte for byte.
- Excluded directories never appear in the archive.
- A foreign zip, a truncated archive and a newer schema version are rejected
  with a clear message and leave the data directory untouched.
- Settings → Data shows both actions with the counts of the last operation.
