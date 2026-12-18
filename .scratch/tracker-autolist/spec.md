# Auto-append public trackers to added torrents

Status: implemented and verified (2026-12-18)

## Goal

Every torrent added to the app (magnet, `.torrent` file, torrent URL, restored
torrent, and Discover metadata inspection) automatically gets the public
trackers from `ngosang/trackerslist` `trackers_best_ip.txt`, fetched from three
mirrors of the same file, without replacing existing trackers or breaking adds
when offline.

## Behaviour

- Mirror URLs are raced in parallel; first valid non-empty list wins.
- Trackers are parsed (udp/http/https only, blank/comment lines ignored),
  capped at 200, deduplicated and appended: `tr=` params for magnets,
  `AddTorrentOptions.trackers` for `.torrent` bytes/URLs.
- Existing magnet/file trackers are preserved; duplicates skipped.
- List cached in memory and at `torrent-state/trackers_best_ip.txt`; offline
  fallback uses disk cache, else empty list without failing the add.
- Disabled tracker sessions (local tests) never fetch or append.
- Fetch failure is retried only after 5 minutes if no list is cached.

## Verification

- Unit tests in `src/torrent/trackers.rs`: parsing/filtering, magnet append and
  idempotence, mirror failover + cache fallback, offline empty fallback.
- Live app relaunch: cache file created and restored torrent resolves with the
  list; fmt/clippy/tests clean.
