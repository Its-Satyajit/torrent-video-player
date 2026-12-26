# Playback-aware download priority and bandwidth

## What the engine can do

librqbit has **one session-wide rate limiter** (`Limits::set_download_bps`) and
**no per-torrent bandwidth control**. Priority in this app is therefore only a
queue-order number: when a download slot frees up, queued torrents start in
descending priority order (then oldest first), limited by
`max_concurrent_downloads`. Changing a running torrent's priority does not give
it more bandwidth.

Everything below is built from what the engine actually supports: the session
cap plus pausing and resuming torrents.

## Behaviour

| App state | Session cap | Active downloads |
|---|---|---|
| Automatic management off | `Download speed limit` (as before) | normal queue |
| On, nothing playing | `Low-priority download limit` | normal queue |
| On, a video playing | none (uncapped) | the video + the next episode |
| The watched episode finishes | none | the next episode is promoted to priority 9 |
| Leaving the player | `Low-priority download limit` | normal queue resumes |

- Playing a video sets its torrent to queue priority **9** and removes the
  session cap.
- The immediately following episode is selected and queued at priority **0**, so
  it downloads in the background. Only one episode is ever prefetched: a season
  pack selects just the next file, a separate torrent is queued, and an episode
  that is already complete is skipped.
- Unrelated downloads that were running are paused. Leaving the player resumes
  exactly those, subject to the concurrency limit; a torrent the user paused, or
  resumed, meanwhile is left as the user left it.
- The user's own priority is remembered before an automatic change and put back
  when playback mode ends, unless the user changed it during playback - their
  newer choice wins. Downloads shows a `playback` chip on torrents the
  automatic manager is driving.
- Switching episodes, exiting the player, or toggling the setting mid-playback
  all re-derive the same state, so no conflicting pause/resume commands are sent.

## Settings

Settings → Network:

- **Playback download priority** (on by default) - the master switch. Turning it
  off restores the user's own limit and stops all automatic priority and
  pause/resume changes immediately.
- **Low-priority download limit (KB/s)** - the cap applied while nothing plays;
  empty means unlimited.

Both are stored in the settings table and survive restarts.

## Known limitation

The video being watched and the prefetched episode share the session bandwidth:
with no per-torrent limiter, "low priority" for the background episode means
queue order and file selection, not a speed cap of its own.
