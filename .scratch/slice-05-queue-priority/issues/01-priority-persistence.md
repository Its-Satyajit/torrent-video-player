# 01 — Priority field and SQLite migration v3

Status: resolved

## Acceptance criteria

- [ ] Migration v3 adds `priority INTEGER NOT NULL DEFAULT 0` to `torrents`.
- [ ] `SavedTorrent.priority` loaded and saved.
- [ ] `Database::set_torrent_priority` updates priority + `updated_at`.
- [ ] Migration test asserts schema version 3 and priority round-trip.

## Comments

Implemented and covered by tests; verified with full `cargo test` and warning-free build.
