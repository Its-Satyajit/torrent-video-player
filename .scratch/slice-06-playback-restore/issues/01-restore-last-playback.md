# 01 — Automatic startup playback restoration

Status: resolved

## Acceptance criteria

- [ ] `restore_last_playback_on_start` opens the most recent history entry at
      its saved position when `restore_playback_position` is enabled.
- [ ] Disabled preference does nothing.
- [ ] Torrent entries wait for metadata/handle readiness and then restore.
- [ ] `autoplay_on_open = false` leaves restored media paused at the saved
      position; `true` plays.
- [ ] `--open` CLI path takes precedence over startup restoration.
- [ ] Integration tests for local restart and torrent restart restore.

## Comments

Implemented and covered by unit/integration tests; verified with full `cargo test`.
