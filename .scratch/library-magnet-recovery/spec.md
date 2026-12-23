# Attach the source reference to library items so they never become zombies

Status: implemented and verified (2026-12-24) — from `issues/01-attach-magnet-to-library-items.md`
after triage verification.

## Problem Statement

A new-user path breaks the library: I add a torrent, it registers in my Library
and Home, then I remove the download (or remove its history entry). The card
stays behind but its only remaining control is **Details** — **Play** is gone
and nothing can bring the video back. The card is a zombie I can neither use
nor repair except by removing it.

## Solution

The library item remembers where it came from. Every item created from a torrent
stores the reference the user supplied (magnet link, `.torrent` URL or `.torrent`
path) together with the search plugin that supplied it, when known. When the
live torrent is gone, the card offers **Re-download** instead of a dead Play
button: it re-adds the stored reference through the normal add path, selects
that item's file and starts the download. Items with no recoverable source say
so plainly (**Source unavailable**) and keep **Details** and **Remove**.

Nothing re-adds a torrent by itself; only an explicit click starts a download.

## User Stories

1. As someone who removed a download to save disk space, I want the Library card
   to offer Re-download, so that I can get the video back without searching for
   the magnet again.
2. As someone who removed a playback-history entry, I want the Library item to
   stay usable, so that clearing history does not orphan my library.
3. As someone with a season pack, I want each episode card to restore only its
   own file, so that restoring one episode does not download the whole season.
4. As someone who restored an episode, I want the other episodes to keep
   playing, so that a restore never disturbs what already works.
5. As someone whose library predates this change, I want my existing items to
   keep working and to inherit their source from a saved torrent when one
   exists, so that upgrading does not lose anything.
6. As someone whose item has no recoverable source, I want an explicit "Source
   unavailable" state, so that I know why Play is missing instead of guessing.
7. As someone with a poster chosen by hand and playback progress, I want a
   restore to keep them, so that the item does not reset to an unclassified
   entry.
8. As someone who restarts the app, I want the stored source to survive, so
   that recovery works after a restart, not only in the session that added it.
9. As a user on a 600 px window, I want the same Re-download / Source
   unavailable states on the compact cards and the Home hero, so that the
   behaviour does not depend on window width.
10. As a user, I never want a library item to render with no working action at
    all.

## Implementation Decisions

- **Source record on the item.** `MediaItem` gains one optional field holding
  the source reference and the optional search-plugin attribution. The item is
  persisted as a JSON payload, so the field is `#[serde(default)]` and existing
  rows load with `None` — no SQL migration and no rewrite of stored posters,
  metadata or history.
- **One construction site stamps it.** Items are built from an inspection
  (`MediaItem::from_inspection`); the caller that has the live torrent stamps
  the reference and engine onto each fresh item before the existing
  `merge_with_existing` merge. `from_inspection` keeps its signature so no test
  or call site has to change.
- **Merge rules.** A fresh item with a stamped source replaces the stored one
  (the reference may have been corrected by the user); a fresh item without a
  source keeps the existing one, so re-registering an inspection never erases a
  recoverable reference.
- **Backfill.** On load, items with no source inherit the reference from a
  restored torrent with the same infohash when one is present, and are saved
  back. Items with neither keep `None` and render as unavailable.
- **Restore is a command.** A new `RestoreMediaSource` user command does
  everything: it looks the item up, refuses when there is no source, reuses the
  existing add path (duplicate-torrent reuse included) and records a pending
  restore keyed by infohash with the wanted file index. When metadata resolves
  for that infohash, the pending entry selects the stored file index and starts
  the download, then clears itself and notifies once. Reuse of the current
  Settings download folder keeps folder handling in one place.
- **Display state is derived once.** The five current call sites of the
  playable check (`Library` media card, `Home` media card, `Home` featured hero)
  read one helper that answers Playable / Restorable / Unavailable, so the
  cards cannot drift apart.
- **Copy.** The action reads `Re-download` (tooltip explains it re-adds the
  stored source and downloads only this item). The unavailable state is a muted
  `Source unavailable` label with a tooltip explaining the torrent, its saved
  row and its magnet are gone. No raw reference is ever displayed, copied to the
  clipboard, or shared with search plugins, and the copy stays neutral.
- **Series and season groups.** Each episode is its own item with its own file
  index, so a restore touches exactly one file; grouped series cards offer
  Re-download only when the group has at least one restorable episode.

## Testing Decisions

Good tests here drive the public seams that already exist: coordinator commands
plus the SQLite round trip, and the UI snapshot harness. No new seams.

- Media model unit tests: an item JSON payload written before this change loads
  with no source; a payload with a source round-trips.
- Coordinator tests (existing integration style): add a real `.torrent` fixture,
  remove the torrent, run `RestoreMediaSource`, and assert the torrent is back
  with the stored reference and the stored file selected and downloading;
  repeat for a history removal; assert a series restore selects only the asked
  file; assert an item without source produces an error notice and no torrent.
- Persistence test: the source survives a database close/reopen, and a legacy
  item row backfills from a saved torrent row.
- UI tests (`tests/debug_ui.rs` snapshot harness, desktop and 600 px): a seeded
  item with no live torrent and a source renders `Re-download`; the same item
  without a source renders `Source unavailable` and no restore action; the Home
  hero follows the same rule.

## Out of Scope

- Playing the leftover local file after the torrent row is removed (the
  "optional local-file fallback" in the source issue). It needs a stored
  download folder plus file-existence probing, and the acceptance criteria do
  not require it.
- Re-fetching a source from search plugins, trackers or magnets by infohash.
- Re-adding torrents automatically, in the background, or on startup.
- Preserving a queue priority or pause state across a restore: a restore starts
  a normal download.

## Further Notes

- SQLite already stores the whole item as JSON, so the schema cost of this
  change is one nullable key inside the payload.
- The `Re-download` click is the only place in the app that re-adds a torrent
  the user previously removed; keep it explicit and logged with the infohash
  and file index.
