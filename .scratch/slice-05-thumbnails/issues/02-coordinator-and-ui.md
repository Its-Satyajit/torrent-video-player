# 02 — Coordinator triggers and UI thumbnails

Status: resolved

## Acceptance criteria

- [ ] Opening a local file spawns thumbnail generation off-thread and sends
      `ThumbnailReady`.
- [ ] Completed torrent selected file spawns thumbnail generation once.
- [ ] Downloads and Library rows render the thumbnail when the file exists.
- [ ] No blocking of playback/download paths; failures leave UI unchanged.
- [ ] Coordinator test verifies local thumbnail arrives asynchronously.

## Comments

Implemented; covered by tests/thumbnails.rs and unit tests; verified with full `cargo test`.
