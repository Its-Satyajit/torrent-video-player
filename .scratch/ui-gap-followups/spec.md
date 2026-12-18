# UI gap follow-ups — specification

## Problem

`docs/UI_DESIGN.md` (Known gaps) and the remaining backlog in
`docs/roadmap/audits/2026-12-17-master-prompt-reconciliation.md` list the UI
work left after the shell refresh and layout refinement: drag-and-drop
torrent/video input, bulk select-all-videos, Library filters/sorting, and
grouped Settings sections. Each one is a small, self-contained user journey
that does not touch download, streaming, playback or persistence behaviour.

## Goal

Close the four remaining UI gaps that do not need new external dependencies or
engine changes:

1. Drag a `.torrent` or local video file onto the window to add/open it, with a
   visible drag-and-drop overlay while dragging.
2. Select or deselect every video file of a torrent in one click from Torrent
   Details.
3. Filter the Library by All / Torrents / Local and sort by name, recently
   added or size.
4. Present Settings in grouped General / Downloads / Network / Playback / About
   sections.

## Out of scope

- Modal dialog system, toast stack, dropdown component, unified focus-visible
  ring (tracked separately in `docs/UI_DESIGN.md`).
- Downloads density options, History clear/remove actions, Player torrent vs
  buffer indicators.
- GPU-accelerated Wayland Render API, Windows/macOS packaging, WebTorrent
  production support.

## Design

- Drag-and-drop uses GPUI's external file drop path (`ExternalPaths` value on
  `on_drop` on the app root). Dropped paths are classified by extension:
  `.torrent` adds a torrent by path, video extensions open the local file,
  anything else reports a user-facing error. An overlay element appears while a
  drag of `ExternalPaths` is over the window.
- Bulk select-all-videos adds `Command::SelectAllVideos` /
  `Command::DeselectAllVideos`, sharing the coordinator selection path with
  `ToggleFileSelection` so engine `only_files`, primary file, status and SQLite
  persistence stay in one place.
- Library filter/sort is view state in `AppView` (`library_filter`,
  `library_sort`) applied by a pure helper so it is unit-testable without GPUI.
- Grouped Settings splits the existing single card into labelled sections
  without changing which settings exist or how they save.

## Acceptance criteria

- Dropping a `.torrent` path adds it (same as typing the path); dropping a
  video path opens it locally; unsupported files show an error notification;
  the overlay is visible during a drag and cleared on drop or drag exit.
- Torrent Details has "Select all videos" and "Deselect all" actions that update
  selection, engine `only_files`, and persist across restart.
- Library renders All/Torrents/Local filters and Name/Recent/Size sort options,
  defaulting to the current behaviour (All, Recent).
- Settings renders grouped sections with the existing controls, IDs and save
  behaviour unchanged.
- New tests cover classification, bulk selection, library filter/sort and the
  UI actions; existing suite, `cargo fmt --check` and `cargo clippy --all-targets`
  stay clean; docs updated.
