# 03: Restore a library item from its stored source

**What to build:** from a library item whose live torrent is gone, one user
action re-adds the stored reference, selects that item's file and starts the
download — with duplicate-torrent reuse intact and download folder handling in
one place. Items without a recoverable source refuse loudly instead of doing
nothing. Nothing is re-added in the background.

**Blocked by:** 02 (persist the source reference on library items).

**Status:** done (2026-12-24)

- [x] A `RestoreMediaSource` user command looks the item up, errors clearly when
      there is no stored reference, and otherwise submits the reference through
      the existing add path.
- [x] The restore remembers the wanted file index and, when the torrent's
      metadata resolves, selects exactly that file and starts the download, then
      notifies once and clears the pending state.
- [x] A restore keeps the item's poster, metadata, subtitles and playback
      position because it goes through the normal registration merge.
- [x] Restoring one episode of a series pack selects only that episode's file.
- [x] Tests: restore after torrent removal, restore after history removal,
      series episode restore, no-source refusal (no torrent added).

## Comments

Tests: `persistence_and_coordinator::restoring_a_library_item_re_adds_its_source_and_downloads_only_that_file`
(real `.torrent` fixture: remove the torrent, click Re-download, the torrent
returns with the stored reference and only the asked-for file selected and
downloading) and `restoring_an_item_without_a_source_reports_it_and_adds_nothing`,
plus `removing_a_history_entry_leaves_the_library_item_restorable`.

Restore goes through `submit_torrent_with`, so duplicate-torrent reuse, download
folder handling and the registration merge are untouched code paths.

Depends on the source record landing first; the add path already reuses a live
torrent with the same infohash, so no duplicate-torrent logic is rewritten.
