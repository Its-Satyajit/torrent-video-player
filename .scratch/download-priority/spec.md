# Playback-aware download priority and bandwidth

Status: done (settings, playback mode, next episode, Downloads UI, tests)

## What exists

- `TorrentView.priority` (0–9), persisted, used by `enforce_queue()`: when a slot
  frees up, queued torrents start by priority desc then age. It never affects a
  running torrent's bandwidth — librqbit has one session-wide limiter and no
  per-torrent one.
- `AddTorrentOptions.ratelimits` applies the settings limit per torrent at add
  time. `session.ratelimits.set_download_bps(Option<NonZeroU32>)` changes the
  session-wide limiter live.
- Downloads UI toggles priority between 0 and 1.

## Decision

Two tiers, both honest about the engine:

| App state | Session cap | Active downloads |
|---|---|---|
| Auto off | user's `download_speed_limit_kbps` (as today) | normal queue |
| Auto on, idle | `low_priority_download_limit_kbps` | normal queue |
| Auto on, playing | none (uncapped) | playing torrent + next episode |

- Priority = queue order only: the playing torrent gets 9, the prefetched next
  episode 0. Never presented as a bandwidth control.
- Bandwidth is the session cap plus **pausing** unrelated downloads, so the
  playing torrent and the next episode share whatever the session allows.
- Priory changes are saved and restored: an automatic change never overwrites a
  user's choice permanently.

## Slices

1. Settings: `auto_download_management` (default on) and
   `low_priority_download_limit_kbps` (default 500), persisted, applied live.
2. Playback mode: enter on play, leave on stop/navigate away; pause unrelated
   downloading torrents, remember them, resume only those on leave (never a
   manual pause); restore caps and priorities; ignore repeated transitions for
   the same torrent+file.
3. Next episode: from `state.media_items` grouped by series, prefetch only the
   immediately following episode (same torrent → select its file; other torrent
   → queue/unpause it), promote to 9 when the playing file completes, never
   prefetch a completed or already-active episode.
4. Downloads UI: priority 0–9 control, an "auto" marker while playback mode owns
   the torrent.
5. Tests: settings persistence, cap transitions, pause/resume bookkeeping,
   prefetch/promotion, edge cases from the request.

## Edge cases covered

Completed playing video (no cap change needed, still prefetch), queued playing
video (started and promoted), missing next episode (nothing prefetched),
manual pause during playback (not resumed on leave), auto disabled while playing
(cap and pauses restored immediately), rapid play/stop/switch (transitions keyed
by torrent+file, leave is idempotent).
