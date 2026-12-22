# Simplify Library information architecture (F18, F19)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` findings F18 and F19.
Spec: `../spec.md`.

## Scope

- Split media categories (All/Movies/TV Shows/Anime/Other) from a new source
  filter (All/Torrents/Local).
- Show each item once: represented torrents only as Media cards; raw torrent
  rows behind a collapsed `Raw torrents (N)` disclosure; unrepresented
  torrents and local files in their own sections.
- Replace the stacked first-run empty states with one empty state carrying the
  Add Video / Browse Discover actions; render source empty states only when
  that source is explicitly selected.
- Update component registry, tests, screenshots and audit/docs.

## Acceptance

See `../spec.md` acceptance criteria 1–8. Verify desktop and 600x900 compact
layouts, run fmt/clippy/full tests/screenshot gate, and visually inspect the
updated Library screenshots.

## Comments

## Comments

Implemented (2026-12-22):
- `src/ui/library.rs`: `LibraryFilter` is now media categories only
  (`library.filter.all|movies|tvshows|anime|other`); new `LibrarySource`
  (`library.source.all|torrents|local`) renders its own labelled Source row.
  `filter_and_sort` takes the source. `library_data_cached` tracks media/torrent/
  local presence and partitions torrents into unrepresented rows (`Torrents`
  section) and represented rows behind `library.raw_torrents.toggle`
  (`library.section.raw_torrents`); expanded raw cards reuse the existing
  torrent card actions. Media category tabs are hidden under Local source and
  preserved across source changes. Empty-state logic shows a single first-run
  media panel with Add Video/Browse Discover, hides empty Torrents/Local
  sections unless explicitly filtered, and shows one compact no-match panel
  otherwise.
- `src/app.rs`: added `library_source` and `library_raw_torrents_open`; cache
  key and row-shape signature include source and disclosure state.
- `src/ui/component_registry.rs`: replaced `library.filter.torrents/local`
  with `library.source.all|torrents|local`; added
  `library.section.raw_torrents` and `library.raw_torrents.toggle`.
- Tests (`tests/debug_ui.rs`): updated Library expectations in
  `library_filter_chips_and_grouped_settings_sections` and
  `discover_filters_media_library_and_content_settings_ui`; added
  `library_separates_media_tabs_from_source_filter_and_shows_each_item_once`
  (movie/series media, unrepresented torrent, local file, raw disclosure
  toggle, independent axes, 600x900 compact bounds and disclosure) and
  `library_first_run_has_single_empty_state_without_stacked_source_panels`
  (single CTA panel, source-specific panels, no-match state, compact bounds).
- Visual verification: offscreen screenshots `02-library` and
  `09-library-compact` inspected after the change; category tabs and Source
  row are distinct, controls wrap cleanly at 600x900, and no overlapping or
  stacked empty states remain.
- Verification: `cargo clippy --locked --tests -- -D warnings`,
  `cargo fmt --check`, screenshot gate pass; all suites pass except the
  pre-existing intermittent `persistence_and_coordinator::the_app_starts_on_home_and_never_resumes_playback_by_itself`
  timing flake (passes alone on reruns; unrelated to Library). Unverified: real
  Wayland/X11 pointer and keyboard interaction; headless renderer only.
