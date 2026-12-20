# 01 — Priority field and SQLite migration v3

Status: resolved

## Acceptance criteria

- [x] Migration v3 adds `priority INTEGER NOT NULL DEFAULT 0` to `torrents`.
- [x] `SavedTorrent.priority` loaded and saved.
- [x] `Database::set_torrent_priority` updates priority + `updated_at`.
- [x] Migration test asserts the current schema version and the priority round-trip (the
      assertion has since moved to v8 as later migrations landed).

## Comments

Implemented and covered by tests; verified with full `cargo test` and warning-free build.
