# Replaying a finished video starts from the beginning

Status: resolved
Type: task

## Problem

A stored playback position was resumed unconditionally (any position above
0.5s), including a position at the very end of the media. Watching an episode to
the end and then playing it again dropped straight back at the credits. The new
"Up next" / episode-skip flow made this obvious: replaying a finished episode
flashed to `Ended` instead of playing.

## Fix

`library::manager::resume_position(position, duration) -> Option<f64>`:
`None` when the stored position is the start, or when it is within
`FINISHED_MARGIN_SECS` (3s) of a known duration; `Some(position)` otherwise.
An unknown duration (0) keeps the old behaviour.

Applied at every place a stored position is used:

- `AppCoordinator::continue_history` (torrent and local branches, plus the
  history fallback that plays the downloaded file)
- `AppCoordinator::try_start_playback_restore` (startup restore, both branches)
- `AppEvent::StreamReady` history fallback (the path used when playing a media
  item, an adjacent episode, or "Up next" without an explicit position)

The playback-history row keeps the real end position, so progress stays honest;
only the resume decision changes.

## Verification

- `library::manager::tests::resume_position_skips_the_start_and_finished_media`
- `tests/persistence_and_coordinator.rs::replaying_a_finished_local_video_starts_from_the_beginning`
- `tests/queue_and_playback.rs::replaying_a_finished_torrent_video_starts_from_the_beginning`

Both integration tests fail when the guard is reverted (checked individually).
Full suite green, `cargo fmt --check` and `cargo clippy --tests` clean.
