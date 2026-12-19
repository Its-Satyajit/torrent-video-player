# Transport row at the end of playback

Status: resolved
Type: task

## Problem

Once playback finished there were three overlapping ways to move on: the
transport play button (labelled "Replay"), the ±10s seek steps (nothing left to
seek), and the series skip buttons — on top of the new end card. The card also
sat in the same corner as the player menus, so opening a menu stacked two panels
and the countdown could change the episode behind an open panel.

## Fix

- At `PlaybackStatus::Ended` the transport drops `player.back_10` /
  `player.forward_10`; previous / replay / next remain, so there is exactly one
  primary action plus the series navigation.
- The play button is labelled "Replay from the beginning" instead of "Replay".
- The end card is not rendered while a player menu or the diagnostics panel is
  open, and `AppView::tick_up_next` freezes the countdown (`deadline = now +
  remaining`) during that time, resuming where it left off when the panel closes.

## Verification

`tests/debug_ui.rs::debug_gpui_player_up_next_counts_down_dismisses_and_advances`:

- opening the More menu hides the card, and waiting past the countdown does not
  change the episode
- `escape` closes the menu and the card returns
- at the end, `player.back_10` / `player.forward_10` are absent, the play button
  label is "Replay from the beginning", and the last episode's skip button reads
  "Next episode (unavailable)"
