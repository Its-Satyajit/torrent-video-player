# 02 — Bulk select-all-videos in Torrent Details

Status: resolved

## Goal

Select every video file of a torrent in one click, or deselect them all.

## Implementation

- Add `Command::SelectAllVideos { torrent_id }` and
  `Command::DeselectAllVideos { torrent_id }`.
- Factor the coordinator selection application (engine `only_files`, per-file
  `selected`, primary file, status transitions, persistence, queue enforcement)
  out of `toggle_file_selection` and reuse it.
- Add buttons `details.select_all_videos` / `details.deselect_all_videos` to
  the Files card header and register them.

## Acceptance criteria

- Select all videos selects exactly the video files (non-video files stay
  unselected), keeps/sets a valid primary, persists, and restores after restart.
- Deselect all clears the selection, pauses an active download, sets
  `AwaitingSelection`, and persists.
- Buttons are hidden when the torrent has no video files.

## Tests

- Coordinator test: select all videos on a mixed torrent, verify engine
  selection + persistence + restart restore; deselect all resets status.
- Existing multi-selection tests unchanged.

## Comments

Added `Command::SelectAllVideos` / `Command::DeselectAllVideos`, extracted the
coordinator's shared `apply_file_selection` (engine `only_files`, per-file
flags, primary, empty-selection status transition, persistence, queue
enforcement) used by toggle and bulk commands, and added
`details.select_all_videos` / `details.deselect_all_videos` buttons in Torrent
Details. Covered by `select_all_videos_and_deselect_all_persist_and_restore` in
`tests/multi_selection.rs`.

Live X11 verification (debug bridge, 2026-12-18): `details.select_all_videos`
and `details.deselect_all_videos` appear on the Torrent Details Files card when
the torrent has videos (covered by the automated GPUI tests; not exercised
against a live seeded torrent in this pass).
