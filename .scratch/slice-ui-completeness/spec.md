# Roadmap UI completeness — folder hierarchy and library actions

## Goal

Close the remaining acceptance-criteria gaps in the existing screens:

1. **Slice 2** — Torrent inspection must display the file and folder hierarchy,
   not a flat list of relative paths.
2. **Slice 5** — Each library torrent entry must show speed and status and
   provide Play, Pause/Resume and Remove actions.

## Scope

- Pure `flatten_file_tree` helper in `torrent/files.rs` with unit tests.
- TorrentDetails UI renders indented folder and file rows.
- Library UI renders speed, status and pause/resume/remove controls wired to the
  existing coordinator commands.
- No backend/state changes.

## Out of scope

- Collapsible tree nodes.
- Multi-select file download.
