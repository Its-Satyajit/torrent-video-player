# Player Back returns to origin and keeps the stream

Status: Done

Findings: F25. Plan: `../spec.md` section 5.

## Acceptance
- Back returns to the screen the player was opened from, pauses playback, keeps
  the stream loaded and saved position, and leaves playback-download mode.
- `player.return_bar` appears on non-player screens while a stream is loaded
  and returns to the player.
- Stop playback (More menu / `s`) still stops, clears and goes Home.

## Comments

Implemented: `Command::LeavePlayer`, `player_return_screen` recorded on entering Player, Back pauses/keeps the loaded stream and returns to origin, `player.return_bar` chip on non-player screens, re-entry restores playback-download mode; `StopPlayback` unchanged (stop + Home). Verified: `debug_ui::player_back_returns_to_origin_pauses_and_keeps_stream` (includes 600px chip bounds).
