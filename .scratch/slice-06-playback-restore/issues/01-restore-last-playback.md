# 01 — Automatic startup playback restoration

Status: resolved

## Acceptance criteria

- [x] `restore_last_playback_on_start` opens the most recent history entry at
      its saved position when `restore_playback_position` is enabled.
- [x] Disabled preference does nothing.
- [x] Torrent entries wait for metadata/handle readiness and then restore.
- [x] `autoplay_on_open = false` leaves restored media paused at the saved
      position; `true` plays.
- [x] `--open` CLI path takes precedence over startup restoration.
- [x] Integration tests for local restart and torrent restart restore.

## Comments

Implemented and covered by unit/integration tests; verified with full `cargo test`.
