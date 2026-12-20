# 01 — Torrent folder hierarchy in inspection UI

Status: implemented and verified (2026-12-20)

## Acceptance criteria

- [x] `flatten_file_tree` groups files under folder rows, preserves order and
      emits each folder once.
- [x] Unit tests cover nested folders, root-level files, and repeated folder
      prefixes (`src/torrent/files.rs::flattens_folder_hierarchy_in_order`).
- [x] TorrentDetails renders folders and indented file rows; file selection
      still works by file index.

## Comments

2026-12-20 audit: the earlier "resolved" status was wrong. `flatten_file_tree`
and `FileTreeRow` existed and were unit-tested, but nothing outside
`src/torrent/files.rs` called them, so they were dead outside their own tests.
`src/ui/torrent_details.rs` still looped `video_files` / `other_files` flat and
`render_file_row` printed the whole `relative_path` as one label, so a
`Show/Season 1/ep1.mkv` torrent showed bare filenames.

2026-12-20 resolved:

- `FileTreeRow` now carries `path` (full folder path) and folder rows carry the
  summed descendant size; `folder_contains` matches subtree membership.
- `TorrentDetails` renders `flatten_file_tree` rows per section (Video / Other,
  each grouped independently): folder rows with a chevron collapse toggle, the
  file count and size, and a Select all / Deselect button; files are indented
  one step per depth level (`TREE_INDENT`) and show their bare name while the
  accessible label keeps the full relative path.
- New `Command::SetFileSelection { file_indices, selected }` backs the folder
  toggle (`Coordinator::set_file_selection`), so selecting a folder selects
  exactly the files beneath it and keeps the primary file valid.
- Stable ids: `details.folder.<section>.<path>.row|toggle|select`, with the
  existing `details.file.<index>.row|select|play` unchanged. Registered in
  `src/ui/component_registry.rs`.
- Tests: `tests/debug_ui.rs::debug_torrent_details_group_files_into_folders`
  drives a real two-season torrent through the debug bridge — folder rows,
  measured indentation, collapse/expand, per-folder select all/none, and Other
  section grouping. `tests/ui_screenshots.rs` seeds a folder-laid-out show and
  the `04-torrent-details` baseline was re-seeded.
