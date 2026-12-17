# Slice 5/6 completion — last-played date and startup playback restoration

## Goal

Close the remaining gaps against the roadmap's Slice 5 and Slice 6 wording:

- Playback history must show the **last played date** (Slice 5).
- On reopening, the application should restore the last playback (local or
  torrent), wait for the player to open the media, restore the saved position,
  and resume only according to the playback preference (`autoplay_on_open`)
  (Slice 6).
- Surface the peer/IP privacy note and upload speed in summaries (Slice 3/7).

## Scope

- `format_date` helper (UTC `YYYY-MM-DD`) used in Home and Library history rows.
- `AppCoordinator::restore_last_playback_on_start()` called once from
  `AppView::ensure_backend` when no `--open` path was given.
- Torrent playback restoration is deferred until its metadata/handle is ready.
- `autoplay_on_open = false` opens the restored/opened media paused.
- Home active downloads show upload speed; Torrent Details shows the peer IP
  privacy note.

## Out of scope

- Multiple simultaneous playback sessions.
- Auto-restore when `restore_playback_position` is disabled.
