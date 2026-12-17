# Multi-file selection — specification

## Problem

The product requires browsing a torrent's files and selecting one or more video
files to download, while playback operates on a chosen video. The current app
supports only a single selected file: `SelectFile` replaces the engine
`only_files` set, the DB update path overwrites all other `torrent_files.selected`
flags, startup restore keeps only one file, and the Torrent Details UI has one
exclusive Select action.

## Goal

Support selecting multiple files per torrent (for download), with one primary
file for the top-level Play action and per-file Play on selected videos.
Selection survives restart, downloads only selected files, and preserves all
existing single-file behaviour and command semantics.

## Design

- Keep `TorrentView.selected_file: Option<usize>` as the primary/playback file.
- Use existing `TorrentFileEntry.selected` flags for the multi-selection set and
  existing `torrent_files.selected` column (no schema migration needed).
- Add `TorrentView::selected_file_indices()` as the canonical selected set with
  legacy fallback to `selected_file`.
- Add `Command::ToggleFileSelection`; keep `Command::SelectFile` as exclusive
  selection for backwards compatibility.
- Engine selection writes all selected indices via `update_only_files`.
- Persist all selected flags through a new DB update path; restore all selected
  files on startup/retry.
- UI uses per-file Select/Deselect toggles and per-selected-video Play.

## Out of scope

- Multiple simultaneous playback streams.
- Per-file download priorities or partial-file selection.
- Schema migration (existing `torrent_files.selected` is sufficient).

## Acceptance criteria

- Selecting multiple files downloads exactly those files, leaves unselected
  files absent, and completes when all selected files finish.
- Toggling selection updates `only_files`, primary file, and SQLite flags.
- Restart restores all selected files and the primary file, and resumes
  according to settings.
- Torrent Details shows multi-select toggles, primary/selected badges, per-file
  Play for selected videos, and multi-file summary.
- Existing tests pass; new manager + coordinator persistence tests added.
