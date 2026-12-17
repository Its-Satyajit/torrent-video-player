# 05 — Verify Library responsiveness with a larger list

Status: resolved

## Acceptance criteria

- [x] Seeded large library renders and scrolls without crash or stall.

## Comments

Seeded an isolated v4 database with 100 playback-history entries and 50
torrents (50 selected video files). Launched the packaged binary under X11,
activated the window, clicked the Library tab via XTEST and captured the
result: "Continue watching" rendered the seeded history items and scrolling
reached the seeded "Queued Torrent" entries without a crash or visible stall.
