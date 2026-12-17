# 01 — Torrent folder hierarchy in inspection UI

Status: resolved

## Acceptance criteria

- [ ] `flatten_file_tree` groups files under folder rows, preserves order and
      emits each folder once.
- [ ] Unit tests cover nested folders, root-level files, and repeated folder
      prefixes.
- [ ] TorrentDetails renders folders and indented file rows; file selection
      still works by file index.

## Comments

Implemented; flatten helper unit-tested, UI compile-verified. Live GUI not visually checked in this environment.
