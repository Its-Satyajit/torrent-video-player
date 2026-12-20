# 02 — Library entry speed and Play/Pause/Resume/Remove actions

Status: resolved

## Acceptance criteria

- [x] Each torrent library entry shows name, selected filename, progress, status,
      total size and download/upload speed.
- [x] Play, Pause, Resume and Remove (keep files) controls are present and
      wired to existing commands with correct enable conditions.

## Comments

Implemented; UI compile-verified and rendered by the `02-library` screenshot in
`tests/ui_screenshots.rs` (torrent rows with Play / Pause / Resume / Remove).
