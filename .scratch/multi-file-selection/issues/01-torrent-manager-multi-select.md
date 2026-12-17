# 01 — Manager/session multi-file selection

Status: resolved

## Goal

Allow librqbit selection of an arbitrary set of file indices.

## Implementation

- Change `TorrentSession::update_only_files` to accept a slice of indices,
  validate each against metadata, and call librqbit with the full HashSet.
- Keep `TorrentManager::select_file` as a one-index wrapper and add
  `select_files(&self, id, &[usize])`.
- Add `TorrentView::selected_file_indices()` helper with legacy fallback.
- Add integration test downloading two selected videos from a three-file
  torrent and asserting only selected files are present and valid.

## Acceptance criteria

- `only_files()` equals the selected set.
- Both selected files match source bytes; unselected file absent.
- Existing single-selection tests unchanged.

## Tests

- New `tests/torrent_flow.rs` case; full suite.

## Comments

`TorrentSession::update_only_files` now accepts a slice, validates every index
and updates librqbit with the full HashSet. Added `TorrentManager::select_files`
with `select_file` kept as a one-index wrapper, and
`TorrentView::selected_file_indices()`/`has_selected_files()` with legacy
fallback. `multiple_selected_files_download_and_unselected_stay_absent` verifies
two of three files download with exact bytes while the unselected file is
absent and has zero progress.
