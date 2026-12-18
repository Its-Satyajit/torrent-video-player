# 01 — Drag-and-drop torrent/video input and overlay

Status: resolved

## Goal

Dropping a `.torrent` file or a local video onto the window adds/opens it, with
a drag-and-drop overlay while the drag is over the window.

## Implementation

- Add a pure `classify_dropped_paths(paths)` helper returning torrent
  references, a local video to open, and unsupported paths.
- On the app root: `on_drag_move::<ExternalPaths>` sets `drag_overlay` on
  `AppView`, `on_file_drop_exit` clears it, `on_drop::<ExternalPaths>` clears it
  and executes `AddTorrent` for `.torrent` paths and `OpenLocalFile` for video
  paths, reporting an error for unsupported files.
- Render a `dropped.overlay` element while `drag_overlay` is true, registered
  in the component registry.

## Acceptance criteria

- `.torrent` and video paths are dispatched to the existing commands.
- Unsupported dropped files produce an error notification; a mixed drop
  processes the supported files and reports the rest.
- Overlay appears while dragging and is cleared on drop/exit.

## Tests

- Unit tests for `classify_dropped_paths`; debug/UI test calling the drop
  handler with a fixture `.torrent` resolves it to Torrent Details.

## Comments

Added `classify_dropped_paths`/`DroppedPaths` and `AppView::handle_dropped_paths`
in `src/app.rs`; the app root binds `on_drag_move::<ExternalPaths>`,
`on_file_drop_exit` and `on_drop::<ExternalPaths>`. Overlay element
`dropped.overlay` registered in the component registry. Covered by
`drag_and_drop_overlay_and_torrent_drop_work` in `tests/debug_ui.rs` (real GPUI
`FileDropEvent::Entered`/`Submit` dispatch, overlay shown/cleared, `.torrent`
resolves to Torrent Details, unsupported file shows error banner) and unit
assertions on classification.

Live X11 verification (debug bridge, 2026-12-18): the app launches with the new
root drop listeners; the overlay/drop path is exercised by the automated GPUI
`FileDropEvent` dispatch test rather than an OS drag in this pass.
