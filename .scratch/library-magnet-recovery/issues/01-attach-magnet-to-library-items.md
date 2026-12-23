# Attach the source magnet link to Library items so they never become zombies

Status: done (2026-12-24) — spec: ../spec.md; delivered by tickets 02, 03, 04

## Problem

Media items are persisted in the Library independently of the torrent/download
and playback history:

- `MediaItem` (`src/media/model.rs`) stores `info_hash`, `torrent_id` and the
  video asset (`torrent_file_index`), but **no magnet link / source
  reference**.
- The source link only lives on the live torrent (`TorrentView.source_reference`
  in `src/core/state.rs`) and the saved torrent row
  (`SavedTorrent.source_reference` in `src/persistence/torrents.rs`).
- Removing a download (`Command::RemoveTorrent` → `coordinator::remove_torrent`)
  removes the torrent from state and from the saved-torrents table, and removing
  history (`Command::RemoveHistoryEntry`) removes only the history row.
  Neither removes the `MediaItem`.
- `AppView::media_item_playable` (`src/ui/library.rs`) and the Home media/series
  cards (`src/ui/home.rs`) only show **Play** while a live torrent with that
  `info_hash` exists. After the download or history is removed, the item stays
  in Library and Home and offers only **Details** — a dead "zombie" card the
  user cannot act on.

This affects movies, anime and TV episodes/series/season groupings, and the
Home shelves built from the media library.

## Desired behaviour

1. **Persist the source with the library item.** When an item enters the
   media library (from a search result, downloaded/streamed torrent, or
   playback), store the original source reference (magnet link, or the URL /
   `.torrent` path when that is all there is), its `info_hash`, the source
   engine (when known) and the matching file index alongside the `MediaItem`.
   Series/season grouped entries keep the per-episode file index and source so
   any episode can be restored individually.
2. **Always actionable card.** When the live torrent/download or history entry
   is gone, the Library and Home cards for that item must not be dead. Offer a
   clear action such as **Re-download / Play from magnet** that uses the stored
   source:
   - re-add the torrent via the existing `parse_torrent_input` /
     `Command::AddTorrent` path (respecting the existing duplicate-torrent
     reuse behaviour),
   - select the stored file index (or the video files for a series item) and
     start the download,
   - keep the existing Details and Remove-from-library actions.
   No torrent is re-added automatically; only an explicit user action triggers
   network activity.
3. **History removal is safe.** Removing a history entry keeps the library
   item playable/restorable via its stored source; it must not leave a card in
   Home/Library with no working action.
4. **Series / season grouping.** If one episode's torrent/download is removed,
   the remaining episodes still play, and the missing episode can be restored
   individually from its stored magnet without losing progress, metadata,
   poster or subtitle choices.
5. **Backfill and legacy items.** Existing library items without a stored
   source try to inherit it from a still-saved torrent with the same
   `info_hash`; if none is available, show an explicit "Source unavailable"
   state with Details and Remove actions (never an inert card). A schema
   migration must preserve existing library rows, posters, metadata and
   history.
6. **Optional local-file fallback.** If the torrent was removed without
   deleting files and the downloaded video file still exists on disk, the item
   can also be played locally instead of requiring a re-download.

## Acceptance criteria

- Adding a movie/anime/TV episode to the Library stores its magnet/source
  reference and file index; it survives app restart.
- Removing the torrent/download (with and without deleting files) and removing
  the history entry leave the Library/Home item with a working
  play/re-download action that re-adds the stored magnet and selects the right
  file.
- Series/season cards and individual episode cards behave consistently;
  restoring one episode does not disturb others.
- Existing items with no source and no saved torrent show an explicit
  unavailable state instead of a card whose only control is Details.
- No source/reference metadata is shown as raw clickable links or shared with
  search plugins; the copy stays neutral and does not link to plugin
  directories or promote piracy.
- Automated tests cover: source persisted on library add, restore after
  torrent removal, restore after history removal, series episode restore,
  legacy item backfill/unavailable fallback, and migration of existing DBs.
- UI verification at desktop and compact widths for the new action/state on
  Library cards and Home shelves.

## Comments
