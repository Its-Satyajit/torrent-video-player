# Library IA simplification (F18, F19)

Implementation spec for the Library usability findings from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md):

- **F18** — Library mixes media kinds (Movies, TV Shows, Anime, Other) with
  source kinds (Torrents, Local) in one tab row, and in `All` every recognized
  torrent appears twice (Media card + Torrent library card).
- **F19** — An empty Library stacks three empty states and duplicates the
  "Add Video" / "Browse Discover" calls to action.

## Current behaviour

- `LibraryFilter` has one enum with seven tabs; choosing `Movies` hides the
  Torrents and Local sections (`src/ui/library.rs`).
- `library_data_cached` always builds `media`, `torrents` and `local` data for
  the same filter; `library_rows` emits Media, Torrent library and Local
  sections/empty panels for every source even when nothing is there.
- A torrent that has been registered as media (`MediaItem`) is rendered both
  as a Media card and as a raw Torrent card.
- No disclosure state exists for raw torrent rows.

## Design

### Separate axes

- **Media category tabs** (`LibraryFilter`): `All`, `Movies`, `TV Shows`,
  `Anime`, `Other` with existing ids `library.filter.*`. They filter only the
  organized Media section.
- **Source filter** (new `LibrarySource`): `All`, `Torrents`, `Local` with ids
  `library.source.all`, `library.source.torrents`, `library.source.local`.
  It controls which source sections are shown.
- The Source filter is its own labelled row (`Source:`), separate from the
  media tab row. Changing a media category never hides Torrents or Local;
  changing Source never changes the selected media category.
- `Local` source hides the media category tabs because local files have no
  media category; switching back to `All` or `Torrents` restores the previous
  category selection.
- `Torrents` source hides Local; `Local` source hides Media and Torrents;
  `All` shows every populated source.

### Show each item once, raw rows behind a disclosure

- A torrent is **represented** when a `MediaItem` exists for it (`info_hash`
  or `torrent_id` matches the library entry id).
- Represented torrents are rendered only as Media cards in the default view.
  Their raw torrent rows live under a collapsed-by-default disclosure
  `Raw torrents (N)` (`library.raw_torrents.toggle`, `aria_expanded`).
  Expanding shows the raw cards with their existing Play/Pause/Resume/Details/
  Remove actions; collapsing removes them again.
- Torrents with no `MediaItem` (unresolved, awaiting selection, non-video) are
  shown directly once in an "Other torrents" section so they remain reachable
  and manageable.
- Local files are shown once in `Local files`.

### One empty state

- When the library has no media, torrents or local files at all (default
  `All` category, `All` source, empty search), render exactly one empty state:
  the existing `library.section.media` panel with `library.empty_add_video`
  and `library.empty_discover`. No empty Torrents or Local headings/panels.
- Empty source sections/panels are rendered only when the user explicitly
  filters to that source (`library.source.torrents` / `library.source.local`).
- A category tab or search with no matches renders one compact
  "No matching media" panel.
- If the library has content but no media, omit the Media empty panel; show the
  populated sources only.

## Files

- `src/ui/library.rs` — `LibrarySource`, split `filter_and_sort` by source,
  partition torrents into unrepresented/represented, new `library_rows`
  empty-state logic, raw disclosure row, source filter controls.
- `src/app.rs` — `library_source`, `library_raw_torrents_open`, cache/shape
  keys include source and disclosure state.
- `src/ui/component_registry.rs` — replace `library.filter.torrents/local`
  with `library.source.*`; add `library.raw_torrents.toggle`; update
  descriptions.
- `tests/debug_ui.rs` — update existing Library expectations and add F18/F19
  regression tests (desktop + narrow layouts).
- `docs/UX_FIRST_TIME_AUDIT.md`, `docs/UI_DESIGN.md` — mark F18/F19 and update
  Library description after verification.

## Acceptance criteria

1. Tabs are only All/Movies/TV Shows/Anime/Other; source filter offers All/
   Torrents/Local; both axes are visible at desktop and narrow widths without
   clipping and changes on one axis do not reset the other.
2. A torrent represented by Media renders one Media card initially; its
   `library.torrent.<id>.*` card is absent from the component tree until
   `library.raw_torrents.toggle` is activated, and returns to absent when
   collapsed again.
3. Unrepresented torrents render once as raw cards in the Other torrents
   section and are not hidden by the raw disclosure.
4. Selecting `Torrents` hides Local files; selecting `Local` hides Media and
   Torrents; selecting `All` shows all populated sources. Media category tabs
   remain selected across source changes and still narrow Media when back on
   All/Torrents.
5. A fresh/empty Library shows one empty state with Add Video and Browse
   Discover; `library.section.torrents` and `library.section.local` are absent.
   Explicitly selecting Torrents or Local shows a single source-specific empty
   panel, not stacked empties.
6. Search/category no-match shows one "No matching media" panel.
7. All existing media/torrent/local Play, Details, Remove, Pause/Resume, sort,
   grid/list, lazy rendering and scroll behaviour keeps working.
8. Tests cover desktop and 600x900 compact layouts; screenshots for Library
   are regenerated and visually checked.

## Risks / regressions

- Cache invalidation: `library_view_cache` and `library_rows_shape` must
  include source and disclosure state; otherwise toggling raw rows or source
  leaves stale rows.
- Partitioning torrents must keep every torrent reachable exactly once on the
  default surface and not drop represented torrents when media is hidden by
  adult-content settings (raw disclosure still lists them).
- Unit tests for `filter_and_sort` and existing UI tests assume old
  `LibraryFilter::Torrents/Local`; update them to the new source axis.
- Screenshot baselines for `02-library` and `09-library-compact` change
  intentionally.
