# 02 — Stop preallocating/truncating unselected torrent files before validation

Status: resolved

## Problem

`add_paused` passes `overwrite: true` without selection, so librqbit opens
every torrent file and calls `set_len` for all entries before the app selects a
video or validates paths. Existing colliding files can be resized; unselected
entries are created/preallocated; validation errors leave the added handle in
the session.

## Acceptance criteria

- [x] Adding a torrent creates no files/directories and does not modify existing
      files in the download directory.
- [x] Only the selected file is opened/created when download or playback starts.
- [x] Path/symlink validation failures leave no torrent in the manager/session.
- [x] Selecting a different file after initial add still downloads and plays.
- [x] Existing download/streaming/failure tests pass.

## Comments

## Comments

Resolved: added `src/torrent/storage.rs` lazy filesystem storage, add with empty `only_files`, writable-directory probe, validation cleanup deletes handle. Tests: `metadata_inspection_file_selection_and_download` (no files before selection, unselected file absent after download), `adding_torrent_preserves_existing_unselected_files`, `invalid_torrent_path_fails_without_creating_files_or_leaking_handle`.
