# 05 — Keep completed torrent videos playable from History after removal/failed restore

Status: resolved

## Problem

History keeps torrent entries after torrent removal, and completed torrents whose
source fails to re-resolve on startup become Failed with no handle. Continue
always calls `play_torrent`, which requires live torrent state and a handle.

## Acceptance criteria

- [x] Torrent playback history stores the resolved file path (schema migration v4).
- [x] Continue uses torrent streaming when the torrent is available; otherwise it
      opens the stored local file at the saved position when it exists.
- [x] Removed torrent with kept files remains playable from Continue watching.
- [x] Local files list does not duplicate torrent fallback entries.
- [x] Migration test covers v3→v4 and existing history survives.

## Comments

## Comments

Resolved: migration v4 adds `playback_history.fallback_path`; torrent history saves resolved path; Continue falls back to local playback for removed/failed-restored torrents and startup restore; Local files filters torrent entries. Added `history_fallback_plays_removed_torrent_file` and migration coverage.
