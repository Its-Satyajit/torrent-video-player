# 01 — Torrent folder hierarchy in inspection UI

Status: open — helper done, UI not wired (audited 2026-12-20)

## Acceptance criteria

- [x] `flatten_file_tree` groups files under folder rows, preserves order and
      emits each folder once.
- [x] Unit tests cover nested folders, root-level files, and repeated folder
      prefixes (`src/torrent/files.rs::builds_hierarchy_entries`).
- [ ] TorrentDetails renders folders and indented file rows; file selection
      still works by file index.

## Comments

2026-12-20 audit: the earlier "resolved" status was wrong. `flatten_file_tree`
and `FileTreeRow` exist and are unit-tested, but nothing outside
`src/torrent/files.rs` calls them, so they are dead outside their own tests.
`src/ui/torrent_details.rs` still loops `video_files` / `other_files` flat and
`render_file_row` prints the whole `relative_path` as one label, so a
`Show/Season 1/ep1.mkv` torrent shows bare filenames.

Planned in `.scratch/next-session/plan.md` item 1:

- folder rows with a collapse toggle and per-folder select all/none, files
  indented, Video / Other split kept;
- stable ids (`torrent.file.<index>`, `torrent.folder.<path>`) so the snapshot
  and `debug_ui` tests can see rows;
- a two-season fixture in `tests/debug_ui.rs` and in
  `tests/ui_screenshots.rs` (re-seed the baseline).
