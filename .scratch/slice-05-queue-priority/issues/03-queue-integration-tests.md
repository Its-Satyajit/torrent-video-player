# 03 — Queue priority and playback independence tests

Status: resolved

## Acceptance criteria

- [ ] Test: with max_concurrent = 1, high-priority queued torrent starts before
      earlier normal-priority queued torrent when a slot opens.
- [ ] Test: priority survives restart via SQLite.
- [ ] Test: adding and downloading a second torrent does not stop or reset an
      already-playing video.

## Comments

Implemented and covered by tests; verified with full `cargo test` and warning-free build.
