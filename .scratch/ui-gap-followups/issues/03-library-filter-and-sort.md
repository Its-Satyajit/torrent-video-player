# 03 — Library filters and sorting

Status: resolved

## Goal

Filter the Library by All / Torrents / Local and sort entries by name, recently
added, or size.

## Implementation

- Add `LibraryFilter` and `LibrarySort` enums plus a pure `filter_and_sort`
  helper in `src/ui/library.rs`.
- Track selection in `AppView` (defaults: All, Recently added) and render
  filter/sort chip buttons with stable IDs (`library.filter.*`,
  `library.sort.*`) registered in the component registry.
- `LibraryEntry` carries `added_at` (torrent `added_at`; local file history
  time) so "recently added" sorts deterministically.

## Acceptance criteria

- Filter Torrents hides the Local section and vice versa; All shows both.
- Sort options reorder cards; default order matches previous behaviour
  (torrents most-recent first, locals most-recent first).
- Filter/sort buttons expose `aria_pressed` state and appear in the debug
  snapshot.

## Tests

- Unit tests for `filter_and_sort` (filter, each sort, ties).
- UI test clicks a filter chip and asserts the section visibility changes.

## Comments

Added `LibraryFilter`, `LibrarySort` and `filter_and_sort` in
`src/ui/library.rs`, `LibraryEntry.added_at` (torrent `added_at`; local file
`last_played_at`), filter/sort chip buttons with toggled state, and section IDs
`library.section.torrents` / `library.section.local`. Unit tests cover filters,
each sort and ties; `library_filter_chips_and_grouped_settings_sections` in
`tests/debug_ui.rs` clicks the chips against the debug snapshot.
