# Make opening a local video first-class (F17)

Implementation spec for the last open audit finding, F17, from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md).

## Problems

- The Add Video dialog's copy leads with magnet links, `.torrent` paths and
  URLs, and `Open video file...` is a secondary button below the torrent input.
- The Home empty state explains torrents first.
- Once the library has content, no screen outside the Add Video dialog offers
  to open a local video file, so the feature is easy to miss for a user who
  just wants to play a file from their disk.

## Design

### Add Video dialog leads with local video

- Intro copy (`add_video.intro`, role Group) reads:
  "Open a local video from this computer, or add a torrent to stream while it
  downloads."
- The local actions row moves above the torrent input:
  - `add_video.open_video_file` is a primary button labelled
    `Open local video...` (FolderOpen icon) and opens the system file picker.
  - `add_video.open_torrent_file` remains the secondary `Open .torrent file...`
    button in the same row.
- A small label `Or add a torrent` separates the local actions from the magnet
  link / `.torrent` path / URL input, Paste and Add row.
- Inline validation, Paste, Enter-to-add, Escape-to-close, drag-and-drop hint
  and input focus on open are unchanged.

### Local video stays available from Home

- The Home empty state copy leads with opening a local video from the
  computer, and its button reads `Open local video...`.
- When Home has content, the header right side shows an
  `Open local video...` button (`home.open_video_file`, FolderOpen icon) that
  calls the same file picker, so local playback never requires opening
  "Add Video" or remembering drag-and-drop.
- The file picker prompt and its error copy name a local video file.

## Files

- `src/app.rs` — dialog restructure, copy, prompt text.
- `src/ui/home.rs` — empty-state copy/label and header action.
- `src/ui/component_registry.rs` — `add_video.intro`, `home.open_video_file`,
  updated descriptions.
- `tests/debug_ui.rs` — local-first dialog order/copy, Home persistent action.
- `docs/UI_DESIGN.md`, `docs/DEBUG_BRIDGE.md`, audit implementation status.

## Acceptance criteria

1. Opening Add Video shows `add_video.intro` with local-video-first copy, and
   `add_video.open_video_file` (`Open local video...`) is a primary button
   placed above `add_video.input`; `add_video.open_torrent_file`, Paste and Add
   remain available.
2. The Home empty state offers `Open local video...` and leads with local file
   copy instead of magnets.
3. When Home has content, `home.open_video_file` (`Open local video...`) is
   visible in the header and triggers the local file picker.
4. Existing Add Video validation and Home/Library UI tests keep passing.
5. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass.
