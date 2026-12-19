# 01 — Episode selector and previous/next episode in the player

Status: resolved
Type: task

## Question

How does the player screen expose the episodes of the series currently playing?

## Answer

See `../spec.md`. Summary of the change:

1. `src/media/model.rs` — `series_playlist(items, current)` returns the series'
   episodes ordered by season then episode; `episode_neighbors` returns the
   item's previous/next; `MediaItem::episode_entry_label()` renders
   `S01E02 · Title` for menu rows.
2. `src/ui/player/mod.rs` — `episode_context()` builds the playlist context from
   the playing torrent id + file index; `PlayerMenu::Episodes` and
   `PlayerAction::{PlayEpisode, PlayAdjacentEpisode}`;
   `AppView::play_adjacent_episode` plays a neighbour or reports the playlist
   edge.
3. `src/ui/player/controls.rs` — `player_episode_button` (dimmed when
   unavailable) placed either side of play/pause, `player.episodes` trigger in
   the right cluster, new tab indices (8, 9, 22).
4. `src/ui/player/menus.rs` — Episodes menu: season section headings, one row
   per episode, current one selected.
5. `src/app.rs` — `NextEpisode` / `PreviousEpisode` actions bound to `n` / `p`.

## Verification

- `cargo test --lib` (158) and `cargo test --test debug_ui` (19) pass;
  `cargo fmt --check` and `cargo clippy --tests` clean.
- The UI test drives a real two-episode seeded torrent: asserts both skip
  buttons and the selector exist, labels reflect availability, the selector
  lists and marks episodes and takes focus, choosing an episode and both
  shortcuts change `player.file_index`.

## Follow-up: auto-advance

- `AppView::up_next` (`UpNext`) + `tick_up_next` arm an 8 s countdown when the
  player reaches `PlaybackStatus::Ended` on a series episode that has a next one.
- `render_up_next` draws the card (`player.up_next`, `.label`, `.countdown`,
  `.play`, `.dismiss`); `PlayerAction::{PlayNextNow, DismissUpNext}`.
- `AppView::set_up_next_delay_for_test` + `tick_player_ui_for_test` make the
  countdown testable without waiting for the real tick.

## Follow-up: end card

- `render_up_next` became `AppView::render_end_card`: shown for every `Ended`
  playback, not only when a next episode exists. It derives the next episode
  from the media items (so it is stable before the countdown is armed) and adds
  a **Replay** button (`PlayerAction::ReplayPlayback`).
- `PlayerAction::PlayNextNow` / `AppView::play_up_next` were removed: the card
  starts the episode directly through `PlayerAction::PlayEpisode`.
- `UpNext` now only carries the countdown target, deadline and dismissal.
- `overlay_label(PlaybackStatus::Ended)` returns `None`; the canvas no longer
  draws a "Playback finished" chip behind the card.
- UI test updated: `player.end_card{,.label,.countdown,.play_next,.replay,.dismiss}`,
  and the last episode now asserts a Finished card with Replay only, plus that
  Replay restarts from the beginning and removes the card.
