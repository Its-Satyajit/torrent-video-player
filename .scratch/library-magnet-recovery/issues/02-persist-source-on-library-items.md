# 02: Persist the source reference on library items

**What to build:** a library item remembers where it came from. Adding a torrent
(magnet, `.torrent` URL or `.torrent` path) stores that reference and the search
plugin that supplied it on every item built from the torrent's inspection, and
the reference survives an app restart. Re-registering the same inspection never
erases a stored reference, and items created before this change inherit one from
any still-restored torrent with the same infohash.

**Blocked by:** None (can start immediately).

**Status:** done (2026-12-24)

- [x] `MediaItem` carries an optional source record (reference plus optional
      engine attribution) that is absent on old payloads and round-trips.
- [x] Registering a torrent's inspection stamps the source on each fresh item
      before the existing merge, so re-inspection keeps it.
- [x] On load, items without a source inherit it from a restored torrent with
      the same infohash and are saved back.
- [x] Legacy payload with no source loads with `None`; no stored poster,
      metadata or history is lost.
- [x] Tests: model round-trip and legacy payload, source survives database
      close/reopen, backfill from a restored torrent.

## Comments

Tests: `media::model::tests::{legacy_media_item_json_without_an_origin_still_loads,
origin_round_trips_and_merge_prefers_a_fresh_one,
empty_reference_is_never_stored_as_an_origin}` and
`persistence_and_coordinator::library_item_source_survives_restart_and_backfills_from_a_restored_torrent`
(source survives close/reopen; legacy row backfills from a restored torrent and
the backfill is written back).

Triage verification (2026-12-24): `MediaItem` has `info_hash`, `torrent_id` and
`video.torrent_file_index` but no source (`src/media/model.rs`); the reference
lives on `TorrentView.source_reference` and `SavedTorrent.source_reference`;
`library.remove_torrent` deletes only the `torrents` row, so the item survives
with no live torrent and `media_item_playable` turns false. Items persist as a
JSON payload, so this needs no SQL migration.
