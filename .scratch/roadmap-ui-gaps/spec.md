# Roadmap gap fill: remaining UI gaps (2026-12-18)

Status: implemented

## Audit

`docs/ROADMAP.md` slices 0–7 are implemented and all slice checklists are
closed. `docs/roadmap/testing.md` lists no required manual checks for the
Linux release path; the remaining roadmap notes are optional future work
(GPU-accelerated Wayland rendering, Windows/macOS packaging, WebTorrent
production support) or UI gaps recorded in `docs/UI_DESIGN.md`.

## Gaps found and filled

1. **Add Video clipboard paste** — the Add Video dialog had no clipboard
   action; added a **Paste** button (`add_video.paste`) that trims clipboard
   text into the link/path/URL input and reports an error when the clipboard
   has no text.
2. **History management** — `Database::remove_history` existed but was not
   exposed; added `Database::clear_history`, `LibraryManager::{remove_history,
   clear_history}`, commands `RemoveHistoryEntry` / `ClearHistory`, per-entry
   **Remove** and header **Clear history** actions, and state refresh.
3. **Downloads density** — added persisted-per-session **Comfortable /
   Compact** chips; compact rows hide thumbnails and the filename/size line
   and tighten card spacing.
4. **Player torrent vs buffer indicator** — while streaming an incomplete
   torrent, the player shows a separate `Torrent N%` status chip beside the
   playback status (including `Buffering…`), so transfer progress and player
   buffering are visibly distinct.

## Tests

- `tests/persistence_and_coordinator.rs::history_entries_can_be_removed_individually_and_cleared`
- `tests/debug_ui.rs::add_video_paste_history_remove_and_clear`
- `tests/debug_ui.rs::drag_and_drop_overlay_and_torrent_drop_work` (downloads
  density chips with a real torrent)
- `ui::component_registry` registry test covers all new IDs.
