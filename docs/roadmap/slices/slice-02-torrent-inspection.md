# Slice 2 — Add torrent and inspect contents

**Depends on:** [Slice 0](slice-00-feasibility.md) · **Next:** [Slice 3 — Download and manage a selected video →](slice-03-download-manager.md)

**Implementation status:** Implemented — `src/torrent/metadata.rs`, `src/torrent/files.rs`, `src/ui/torrent_details.rs`; coverage in `tests/torrent_flow.rs`. Spec: `.scratch/slice-ui-completeness/`. The details screen renders the folder tree (`flatten_file_tree`) with collapse toggles and per-folder select all/none, covered by `tests/debug_ui.rs::debug_torrent_details_group_files_into_folders` and the `04-torrent-details` screenshot.

**User story**

As a user, I can paste a torrent link, inspect its contents, and choose a video to download.

This slice introduces the torrent engine and connects it to an actual GPUI interface.

## Features

### 1. Torrent input

Support:

- Magnet URI.
- Local `.torrent` file.
- HTTP(S) `.torrent` URL.

Validate the input.

Reject malformed URLs, unsupported schemes, and malformed torrent files.

Place reasonable size limits on downloaded torrent metadata.

### 2. Metadata resolution

Use librqbit.

Workflow:

```text
User submits torrent
        |
        v
Validate input
        |
        v
Add torrent to session
        |
        v
Resolve metadata
        |
        v
Get file listing
        |
        v
Display torrent contents
```

Magnet metadata resolution must have an explicit loading and timeout state.

### 3. Torrent inspection UI

Display:

- Torrent name.
- Info hash.
- Total size.
- File and folder hierarchy.
- Individual file sizes.
- Video candidates.

Video extensions may be used for candidate identification, but the media engine must determine actual compatibility.

Allow the user to select a video file.

### 4. State handling

```rust
enum TorrentStatus {
    ResolvingMetadata,
    AwaitingSelection,
    Queued,
    Downloading,
    Paused,
    Completed,
    Failed,
}
```

The torrent's metadata-resolution state should not be confused with its downloading state.

## Acceptance criteria

- [x] Magnet links are accepted.
- [x] Local torrent files are accepted.
- [x] Remote torrent URLs are accepted.
- [x] Metadata resolves.
- [x] File listings are correct.
- [x] Directory structure is preserved.
- [x] Video candidates are identified.
- [x] The user can select a video.
- [x] Invalid input and metadata failures are displayed correctly.

**Deliverable:** A user can add a torrent and inspect its files in GPUI.

**Tests:** Valid torrent fixture, malformed torrent, delayed magnet metadata, and multi-file torrent.

---

[← Roadmap index](../../ROADMAP.md) · [← Slice 1 — Local video playback](slice-01-local-player.md) · [Slice 3 — Download and manage a selected video →](slice-03-download-manager.md)
