# Slice 5 completion — download queue priority and multi-download tests

## Goal

Finish the remaining Slice 5 ("Library and multiple downloads") gap: per-download
priority in the queue, persisted across restarts, with integration tests that
prove queue ordering and that a second download does not interfere with active
playback.

## User journey

1. User has `max_concurrent_downloads = 1`, starts download A, queues B and C.
2. User marks C as high priority. When a slot opens, C starts before B.
3. User restarts the app; C is still high priority.
4. While A's video is playing, user adds and downloads a second torrent; playback
   continues unaffected.

## Scope

- `TorrentView.priority` (i64, default 0, clamped 0..=9).
- `Command::SetTorrentPriority { torrent_id, priority }`.
- SQLite migration v3: `torrents.priority INTEGER NOT NULL DEFAULT 0`.
- Queue order: priority desc, then `added_at` asc, then id asc.
- Downloads UI: high-priority badge and Prioritize/Normal button.
- Integration tests for queue order, persistence, and playback independence.
- Zero compiler warnings.

## Out of scope

- Multiple active playback streams (roadmap keeps playback single).
- Thumbnails.
