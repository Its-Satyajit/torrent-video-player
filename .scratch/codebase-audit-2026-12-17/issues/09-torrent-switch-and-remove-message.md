# 09 — Flush playback position when switching torrents; fix delete-files message

Status: resolved

## Acceptance criteria

- [x] `play_torrent` saves the previous playback position before switching.
- [x] Removing a playing torrent with delete_files=true reports deletion accurately.

## Comments

## Comments

Resolved: `play_torrent` flushes previous playback position; removal notification distinguishes keeping vs deleting files.
