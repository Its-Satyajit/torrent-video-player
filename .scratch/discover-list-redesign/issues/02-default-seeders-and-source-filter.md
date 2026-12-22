# Default 10+ seeders and scalable source filter

Status: Done

Spec: `../spec.md`.

## Scope

- `DEFAULT_MIN_SEEDERS = 10` with reset/count behaviour.
- Searchable, bounded source list for 90+ plugins.
- Unit/UI coverage for both.

## Comments

- Added `DEFAULT_MIN_SEEDERS = 10` for Discover state and Reset.
- Added searchable, bounded source chip list for >8 enabled plugins
  (`search.source_filter_input`, `search.engine.list`, count/no-match states)
  and cleared its query on Reset.
- Added unit tests for source matching/thousands formatting and UI test
  `discover_source_filter_scales_to_many_plugins` with 10 generated plugins.
- Updated `discover_filters_media_library_and_content_settings_ui` for the new
  10+ default.
