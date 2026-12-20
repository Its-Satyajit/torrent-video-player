# 02 — Coordinator triggers and UI thumbnails

Status: resolved

## Acceptance criteria

- [x] Opening a local file spawns thumbnail generation off-thread and sends
      `ThumbnailReady`.
- [x] Completed torrent selected file spawns thumbnail generation once.
- [x] Downloads and Library rows render the thumbnail when the file exists.
- [x] No blocking of playback/download paths; failures leave UI unchanged.
- [x] Coordinator test verifies local thumbnail arrives asynchronously.

## Comments

Implemented; covered by tests/thumbnails.rs and unit tests; verified with full `cargo test`.
