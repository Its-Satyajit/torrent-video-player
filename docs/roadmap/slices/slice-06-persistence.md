# Slice 6 — Persistence and recovery

**Depends on:** [Slice 3](slice-03-download-manager.md), [Slice 5](slice-05-library.md) · **Next:** [Slice 7 — Reliability, security and distribution →](slice-07-release.md)

**Implementation status:** Implemented — `src/persistence/`, `src/library/`; coverage in `tests/persistence_and_coordinator.rs`, `tests/torrent_flow.rs`, `tests/queue_and_playback.rs` (restart recovery incl. last playback for local/torrent, autoplay preference, migrations). Audit P1 fixes landed: resume-on-start preference, shutdown-on-close, completed-download history fallback (schema v4) (see [audit report](../audits/2026-12-17-codebase-audit.md)).

**User story**

As a user, I can close the application, reopen it, and continue where I left off.

This slice makes the application dependable.

## 1. SQLite persistence

Suggested tables:

### torrents

```text
id
info_hash
source_reference
torrent_name
download_directory
status
added_at
updated_at
```

### torrent_files

```text
id
torrent_id
file_index
relative_path
file_size
selected
is_video
```

### playback_history

```text
id
torrent_id
file_index
position
duration
last_played_at
```

### settings

```text
key
value
updated_at
```

Use migrations from the beginning.

## 2. Download restoration

On startup:

1. Initialize database.
2. Load saved torrents.
3. Recreate the torrent session.
4. Restore available torrent state.
5. Reconcile saved metadata with actual files.
6. Restore the download queue.
7. Resume according to user settings.

Do not assume that SQLite alone can restore BitTorrent peer and piece state.

Use librqbit's actual resume capabilities where available and verify how partial files are recovered.

## 3. Playback restoration

Save:

- Selected torrent.
- Selected file.
- Playback position.
- Last playback timestamp.

On reopening:

1. Open the video.
2. Wait for player readiness.
3. Restore position.
4. Resume only according to the application's playback preference.

Do not issue a seek before the player has opened the media successfully.

## 4. Shutdown handling

Implement orderly shutdown:

- Stop playback.
- Cancel outstanding stream reads.
- Persist playback position.
- Stop or preserve torrents according to configuration.
- Flush database writes.
- Release native resources.

## Acceptance criteria

- [x] Library survives restart.
- [x] Incomplete downloads can recover.
- [x] Completed downloads remain accessible.
- [x] Playback positions restore correctly.
- [x] Missing files are handled.
- [x] Database failures do not crash the application.
- [x] Abrupt termination does not corrupt application metadata.
- [x] Shutdown does not leave uncontrolled background workers running.

**Deliverable:** A restart-safe application.

---

[← Roadmap index](../../ROADMAP.md) · [← Slice 5 — Library and multiple downloads](slice-05-library.md) · [Slice 7 — Reliability, security and distribution →](slice-07-release.md)
