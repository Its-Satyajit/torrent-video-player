# 02 — Priority command, queue ordering and downloads UI

Status: resolved

## Acceptance criteria

- [x] `Command::SetTorrentPriority` updates state, persists, and re-runs queue.
- [x] `enforce_queue` picks queued torrents by priority desc, added_at asc.
- [x] Priority restored on startup from SQLite.
- [x] Downloads screen shows priority badge and Prioritize/Normal action.

## Comments

Implemented and covered by tests; verified with full `cargo test` and warning-free build.
