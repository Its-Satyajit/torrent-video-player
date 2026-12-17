# 01 — Platform-neutral controls visibility state machine

Status: resolved

## Goal

Centralise auto-hide timing and pause-visible rules with deterministic tests.

## Implementation

- Add `src/ui/player_controls.rs` with `PlayerControlsState`, 3 s idle timeout,
  `record_activity(now)` and `sync(status, now)`.
- `sync`: non-Playing statuses force visible and reset idle clock; Playing hides
  after timeout.
- Add unit tests for hide, reveal, paused/buffering/ended/Failed visibility,
  fresh timeout after pause, and idle state.

## Acceptance criteria

- Unit tests pass; no display-server dependency.

## Comments

Added `src/ui/player_controls.rs` with 3 s `IDLE_TIMEOUT`,
`record_activity(now)` and `sync(status, now)`. Four deterministic unit tests
cover hide after timeout, reveal/reset, all non-Playing statuses always visible,
and pause/resume giving a fresh timeout.
