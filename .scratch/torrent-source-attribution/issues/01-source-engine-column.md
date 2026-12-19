# Record which search plugin a torrent came from

Status: resolved
Type: task

## Problem

A torrent handed over by a search plugin was stored with only the link it was
added from (`torrents.source_reference`), so nothing in the app could say where
it came from, and the same magnet pasted by hand looked identical.

## Fix

- Migration **v8**: `ALTER TABLE torrents ADD COLUMN source_engine TEXT;`
  (NULL for rows that predate it and for hand-added torrents).
- `SavedTorrent.source_engine` and `TorrentView.source_engine`.
  `save_torrent` writes it and the upsert keeps a known value:
  `source_engine = COALESCE(excluded.source_engine, torrents.source_engine)`, so
  a later source-less save (restore, retry) does not erase the attribution.
- Plumbing: `AppCoordinator::submit_torrent_from_engine(reference, dir,
  autoplay, engine_name)` feeds `submit_torrent_with_source`, the engine name is
  carried in `PendingRequest` so the resolved view keeps it, and the restore and
  retry paths copy it from the saved row. `complete_handoff` (magnet and
  prefetched-torrent branches) and `AppEvent::SearchHandoffReady` pass the
  plugin's display name; the manual Add Video flow passes nothing.
- UI: `details.source` ("Added from <plugin>") on the torrent details header, and
  `downloads.torrent.<hash>.source` as a chip next to the status chip. The debug
  snapshot now exposes `source_engine` per torrent.

## Verification

- `database_migrations_settings_torrents_and_history`: schema version 8, the
  engine round-trips through `LibraryManager::save_torrent`, and a second save
  with `None` keeps it.
- `upgrading_v2_database_to_latest_preserves_rows`: v2 rows upgrade with
  `source_engine == None`.
- `search_handoff::magnet_search_result_plays_through_the_existing_pipeline`:
  a result from the fixture plugin lands in downloads with
  `source_engine == "Handoff Test Engine"`.
- `debug_ui::debug_gpui_source_plugin_is_shown_for_search_torrents`: the chip and
  the details line both read "Added from Demo Engine".
