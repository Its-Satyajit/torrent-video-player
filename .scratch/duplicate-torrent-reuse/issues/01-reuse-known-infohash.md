# Duplicate torrent reuse: keep the real download folder

Status: resolved
Type: task

## Problem

Adding a torrent whose infohash is already managed by the app did not reuse it:

- `AppCoordinator::submit_torrent_with` (the Add Video box, pasted magnet) went
  straight to the engine. librqbit answers a duplicate infohash with
  `AddTorrentResponse::AlreadyManaged`, i.e. the handle it already has, and that
  handle keeps writing to its original folder. `TorrentSession::add_paused`
  echoed the folder *requested now* into `AddedTorrent.download_dir`, so the view
  and the persisted `torrents.download_directory` moved to a folder the files
  are not in. The magnet handoff path (`complete_handoff`) already had a
  pre-check; the submit path did not.
- The same desync applied to `.torrent` file/URL input, which cannot be
  pre-checked because the infohash is unknown until the metadata is parsed.

## Fix

1. `src/torrent/session.rs` — report `handle.output_folder()` as
   `AddedTorrent.download_dir` (and validate file paths against it) instead of
   echoing the requested folder. Covers every input kind, including restore.
2. `src/coordinator.rs` — `submit_torrent_with` pre-checks a magnet's infohash
   via `reusable_torrent()` and, when the torrent is already resolved, notifies
   "This torrent is already in your downloads" and reuses it (`reuse_torrent`)
   instead of adding it again. Autoplay follows `autoplay_on_open` plus the same
   idle/backend guards as the resolve path.
3. Shared `main_video_index()` + `reuse_torrent()` so `complete_handoff`
   (`src/coordinator/discover.rs`) and the submit path agree on which file is
   the main video.
4. `src/torrent/metadata.rs` — `infohash_from_torrent_bytes()` /
   `torrent_file_infohash()` decode a `.torrent` locally (librqbit
   `torrent_from_bytes`, bounded read) so `submit_torrent_with` also recognises
   a duplicate `TorrentFile` input before the engine is touched. This covers the
   plugin handoff (`SearchHandoffReady`) and prefetched-torrent paths, which
   hand over a downloaded `.torrent`. A URL's infohash is only known after
   fetching, so those adds still rely on the engine's duplicate handling plus
   fix 1.

## Verification

`tests/duplicate_torrent.rs`:

- duplicate magnet into a second folder → one torrent row, folder unchanged,
  one engine handle, notice shown, no stray folder created, one persisted row.
- duplicate `.torrent` file into a second folder → one row, unchanged folder,
  and no second metadata resolve.
- session-level: adding the same torrent bytes twice into two folders → both
  `AddedTorrent`s report the first folder, one engine handle.
- magnet for an unknown infohash → still creates a provisional resolving row.

Each fix was reverted individually and the test failed every time.
