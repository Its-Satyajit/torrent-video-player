# 02 — Coordinator, persistence, restore, and Torrent Details UI

Status: resolved

## Goal

Make multi-selection work end-to-end through commands, SQLite, restart and UI.

## Implementation

- Add `Command::ToggleFileSelection { torrent_id, file_index }`.
- Coordinator toggle: update selection set, primary file, engine `only_files`,
  status when empty, and persist via SQLite.
- Persist full selection set through `Database::update_torrent_selection` and
  `LibraryManager::update_torrent_status` without overwriting other files.
- Extend `RestoreTarget` with selected files; restore them on metadata
  resolution, retry, and startup; call `manager.select_files`.
- Update start/resume/queue/play/thumbnail/delete paths to use selected set and
  preserve selection when playing a selected file.
- Update Torrent Details UI: toggles, selected/primary badges, per-file Play for
  selected videos, multi-selection summary.
- Update Downloads/Library summaries for multi-selection.
- Add coordinator test for toggle, persistence, restart restore, and start.

## Acceptance criteria

- Toggling multiple files stores flags, primary and engine selection.
- Restart restores multiple selected files and primary.
- Playing a selected file does not clear the other selected files.
- UI compiles and shows toggles/per-file Play.

## Tests

- New coordinator multi-selection persistence/restart test; full suite.

## Comments

Added `Command::ToggleFileSelection`; `SelectFile` remains exclusive. Added
`Database::update_torrent_selection` and routed `LibraryManager` updates through
it so all selected flags persist. `RestoreTarget` now carries selected files,
and startup/retry restore calls `select_files`. Start/resume/queue/play/
thumbnail/delete paths use the selected set; playing a selected file preserves
other selections. Torrent Details shows Select/Deselect toggles, SELECTED and
PRIMARY badges, per-file Play for selected videos, and a multi-file summary;
Downloads and Library show selected counts. Live X11 check toggled two videos
and observed both badges, Deselect buttons and updated progress totals.
