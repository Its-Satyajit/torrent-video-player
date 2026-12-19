# Player: episode selector and previous/next episode

## Problem

The player screen had no way to move between episodes of a TV show: no previous
or next episode control, no episode list, and no keyboard shortcut. The only
route to the next episode was to leave the player and pick it in the library.

## Spec

- The player recognises when the playing item is part of a series, using the
  same identity the library groups by (`MediaItem::series_key`), and orders
  episodes by season then episode.
- Transport gets `player.previous_episode` / `player.next_episode` either side
  of play/pause. A missing neighbour renders dimmed and inert (label
  "<name> (unavailable)") so the row never reflows as episodes start and end.
- A `player.episodes` menu trigger joins the right-hand cluster, listing every
  episode grouped under a season heading, with the current episode marked
  selected and focus landing on it when the menu opens.
- Keyboard: `n` next episode, `p` previous episode, in the `Player` key context.
  At the ends of the playlist a notice says "This is the last/first episode".
- Episodes can live in different torrents; selecting one goes through the normal
  `Command::PlayTorrent` path, so file selection, queueing and streaming are
  unchanged.
- End card: whenever playback finishes (`Ended`) a card offers what to do next.
  - Series with a following episode: "Up next" card naming the episode, an 8s
    countdown, and **Play now** / **Replay** / **Dismiss**. The countdown starts
    the next episode on its own; Dismiss keeps the finished video on screen.
  - Last episode, or anything that is not a series: "Finished" card with the
    title and **Replay** only, no countdown.
  The card is the only end-of-playback surface: the small "Playback finished"
  label on the canvas is gone, and any state change away from `Ended` clears it.

## Outcome

`series_playlist` / `episode_neighbors` in `src/media/model.rs`;
`episode_context` + `PlayerMenu::Episodes` + `PlayerAction::PlayEpisode` /
`PlayAdjacentEpisode` in `src/ui/player/`; skip buttons and the selector in the
bottom overlay; `n`/`p` bindings in `src/app.rs`.

`UpNext` lives on `AppView` and is driven by `AppView::tick_up_next` from the
app's event-loop tick (100 ms while the player is open); the card itself is
`AppView::render_up_next` in `src/ui/player/chrome.rs`.

Covered by `media::model::tests::series_playlist_orders_across_seasons_and_finds_neighbors`,
`tests/debug_ui.rs::debug_gpui_player_episode_selector_and_skip_buttons`
(controls present, labels, layout order, selector contents and selection,
episode switching, both shortcuts) and
`tests/debug_ui.rs::debug_gpui_player_up_next_counts_down_dismisses_and_advances`
(card content and countdown label, dismiss keeps the finished episode and does
not come back, last episode has no card, and the countdown starts the next
episode without any input). UI tests call `AppView::tick_player_ui_for_test`
because the event-loop tick is not pumped in tests.
