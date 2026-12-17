# Slice 5 — Library and multiple downloads

**Depends on:** [Slice 3](slice-03-download-manager.md) · **Next:** [Slice 6 — Persistence and recovery →](slice-06-persistence.md)

**Implementation status:** Implemented — library, history, queue priority and thumbnails; coverage in `tests/queue_and_playback.rs`, `tests/thumbnails.rs`, `tests/persistence_and_coordinator.rs`; history shows last-played dates. Specs: `.scratch/slice-05-queue-priority/`, `.scratch/slice-05-thumbnails/`, `.scratch/slice-ui-completeness/`. Audit P1 fix landed: Continue watching falls back to the stored downloaded file for removed/failed-restored torrents; larger-list verification completed (100 history + 50 torrents) (see [audit report](../audits/2026-12-17-codebase-audit.md)).

**User story**

As a user, I can manage multiple torrents and easily return to previously played videos.

Now that the full torrent-to-player journey works, expand the application into a usable daily desktop application.

## Features

### 1. Home screen

Display:

- Add torrent field.
- Active downloads.
- Recently played videos.
- Completed downloads.
- Quick access to the library.

### 2. Download library

Each entry displays:

- Torrent name.
- Selected filename.
- Progress.
- Speed.
- Status.
- Play action.
- Pause/resume action.
- Remove action.

### 3. Playback history

Display:

- Video name.
- Last played date.
- Previous playback position.
- Continue watching action.

### 4. Multiple downloads

Support several active torrent downloads.

Add:

- Maximum concurrent download setting.
- Download queue.
- Download speed limit.
- Upload speed limit.
- Priority for selected downloads.

Keep playback limited to one active video for the first release.

### 5. Thumbnails

Treat thumbnails as optional work within this slice.

Generate them using a controlled media-engine screenshot operation after the necessary file data is available.

Do not make thumbnail generation a dependency of video playback.

## Acceptance criteria

- [x] Multiple torrents can be added.
- [x] Downloads are displayed in a single library.
- [x] Each download has independent controls.
- [x] A video can be opened from the library.
- [x] Recently played videos are visible.
- [x] A second download does not interfere with existing playback.
- [x] Removing a torrent does not accidentally remove unrelated files.
- [x] The UI remains responsive with a larger list.

**Deliverable:** A practical download and video library application.

---

[← Roadmap index](../../ROADMAP.md) · [← Slice 4 — Stream an incomplete torrent video](slice-04-torrent-streaming.md) · [Slice 6 — Persistence and recovery →](slice-06-persistence.md)
