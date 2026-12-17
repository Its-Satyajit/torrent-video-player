# Slice 3 — Download and manage a selected video

**Depends on:** [Slice 2](slice-02-torrent-inspection.md) · **Next:** [Slice 4 — Stream an incomplete torrent video →](slice-04-torrent-streaming.md)

**Implementation status:** Implemented — `src/coordinator.rs`, `src/ui/downloads.rs`; coverage in `tests/torrent_flow.rs`, `tests/queue_and_playback.rs`. Audit P1 fixes landed: lazy selected-file storage, validation before filesystem side effects, Failed-torrent Resume; remaining test gap tracked in audit ticket 10 (see [audit report](../audits/2026-12-17-codebase-audit.md)).

**User story**

As a user, I can select a video from a torrent and download it while seeing its progress.

This slice converts the torrent inspection screen into a functional download manager.

## Features

### 1. Download configuration

Allow the user to:

- Choose a download directory.
- Confirm the selected video.
- Start downloading.

Initially, only the selected video file should be downloaded.

Avoid automatically downloading large unrelated files.

Use librqbit's file-selection capabilities rather than implementing a separate selection system.

### 2. Download lifecycle

Implement:

- Start.
- Pause.
- Resume.
- Remove from session.
- Retry failed downloads.

Keep deletion separate from removal.

Removing a torrent must not silently delete downloaded content.

### 3. Download progress

Display:

| Metric | UI |
|---|---|
| Downloaded bytes | 120 MB / 1 GB |
| Progress | Progress bar |
| Download speed | Current transfer speed |
| Upload speed | Current transfer speed |
| Peers | Connected peers |
| Status | Downloading / Paused / Completed |
| Errors | Actionable message |

Use actual engine statistics.

### 4. File verification

Use the torrent engine's piece verification.

A file should not be marked complete merely because its apparent file length matches the expected length.

### 5. UI behaviour

The download screen should reflect backend events.

Do not update the interface independently from the actual engine state.

Throttle UI refreshes so frequent torrent events do not cause unnecessary rendering.

## Acceptance criteria

- [ ] Selected video downloads.
- [ ] Download directory is respected.
- [ ] Progress is accurate.
- [ ] Download and upload rates are displayed.
- [ ] Pause and resume work.
- [ ] Download errors are visible.
- [ ] Removing a torrent preserves data unless deletion is explicitly requested.
- [ ] Completion is based on actual engine completion.
- [ ] UI remains responsive.

**Deliverable:** A functioning torrent download manager inside the application.

**Tests:** Local seeder, file-selection fixture, pause/resume, corrupted piece, and disconnected peer.

---

[← Roadmap index](../../ROADMAP.md) · [← Slice 2 — Add torrent and inspect contents](slice-02-torrent-inspection.md) · [Slice 4 — Stream an incomplete torrent video →](slice-04-torrent-streaming.md)
