# Show the download destination in Add Video

Recommended next step from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md): the audit's
"Features that are difficult to discover" notes that where downloads are saved
is only shown in Settings, never at add time.

## Problem

A user pasting a magnet or opening a `.torrent` in Add Video does not know
where the download will be written unless they first visit Settings →
Downloads. The torrent details header shows the directory later, but not before
adding.

## Design

- Add a muted destination line in the Add Video dialog beneath the torrent
  input row: `Torrent downloads go to <download_dir>` with a folder icon and
  label role (`add_video.download_dir`).
- It reads the live `settings.download_dir`, so it follows changes made in
  Settings without storing a second copy.
- The existing local-first intro/actions, `Or add a torrent` section, input,
  Paste, Add, validation, and drag-and-drop hint stay unchanged.

## Files

- `src/app.rs` — destination label in `render_add_video_dialog`.
- `src/ui/component_registry.rs` — register `add_video.download_dir`.
- `tests/debug_ui.rs` — assert the label shows the configured download folder.
- `docs/UI_DESIGN.md`, `docs/UX_FIRST_TIME_AUDIT.md`.

## Acceptance criteria

1. Opening Add Video shows `add_video.download_dir` reading
   `Torrent downloads go to <configured download directory>`.
2. The label uses the current Settings download folder.
3. Existing Add Video dialog tests and layout at 600 px keep passing.
4. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass.
