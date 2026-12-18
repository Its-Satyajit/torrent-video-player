# Backup archive module

Status: implemented and verified

## Requirement

`src/backup.rs`: build, inspect and extract `.tvpbackup` archives.
`Database::snapshot_to` provides the consistent database copy.

## Acceptance

- `create_backup` writes every included entry and the manifest; `inspect_backup`
  reads the manifest without extracting; `restore_backup` validates before
  touching the data directory and writes the pre-restore snapshot.
- Unit tests: round trip, excluded directories, foreign zip, truncated file,
  newer schema version.

## Comments

2026-12-19: `src/backup.rs` with `create_backup`, `inspect_backup`,
`restore_backup`, `suggested_file_name` and `Database::snapshot_to` (`VACUUM
INTO`). Zip crate `9.10` with only the `deflate` feature. Five unit tests:
round trip (database/plugins/artwork/torrent state, manifest equality),
plugins replaced not merged, foreign + truncated archives rejected without
touching the data dir, newer schema rejected, timestamped names.
Live on the real profile: 4 plugins, 9 media items, 2 artwork files, 662 KB.
`search/torrents` turned out to be a 12 MB hand-off fetch cache, so it is
excluded — the archive stays small and the plugin refetches on demand.
