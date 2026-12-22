# Resolving screen copy and visible Cancel action (P2 item 17)

Implementation spec for P2 item 17 from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md).

## Problems

- The resolving card promises "playback starts as soon as the video is ready",
  which is only true for single-video torrents; multi-video torrents stop at
  the selection screen.
- Cancelling a torrent stuck resolving is hidden behind expanded Technical
  details → Remove (keep files) → confirm dialog.

## Design

### Accurate copy

- Resolving card note (`details.resolving_note`, role Status) reads:
  "Metadata resolution can take a little while. You can keep browsing and come
  back — a single-video torrent starts automatically when it is ready, while a
  multi-video torrent asks you to choose which videos to download."
- The card is grouped under `details.resolving` (role Group, aria label
  "Looking up the torrent").

### Visible Cancel action

- Add `details.cancel_resolve` ("Cancel", X icon, tooltip "Stop looking up
  this torrent and remove it") inside the resolving card.
- Clicking it runs the existing `Command::RemoveTorrent { delete_files: false }`
  (which already cancels a pending resolution in the coordinator, clears the
  selection and notifies "Torrent resolution cancelled") and navigates to
  Downloads. No confirmation dialog is needed because nothing has been
  downloaded yet.
- Technical details keep their existing Remove buttons for resolved torrents.

## Files

- `src/ui/torrent_details.rs` — resolving card ids, new copy, Cancel button.
- `src/ui/component_registry.rs` — `details.resolving`,
  `details.resolving_note`, `details.cancel_resolve`.
- `tests/debug_ui.rs` — resolving-state test: copy, Cancel visibility, cancel
  returns to Downloads and removes the pending torrent.
- `docs/UI_DESIGN.md`, audit implementation status.

## Acceptance criteria

1. While a torrent is `ResolvingMetadata`, `details.resolving` and
   `details.resolving_note` are rendered; the note explains both single-video
   auto-start and multi-video selection and no longer promises playback starts
   as soon as the video is ready.
2. `details.cancel_resolve` is visible without expanding Technical details;
   clicking it cancels the pending resolve, returns to Downloads, removes the
   provisional torrent and leaves no selection.
3. Existing torrent details tests (wayfinding, selection, remove/delete,
   technical details) keep passing.
4. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass.
