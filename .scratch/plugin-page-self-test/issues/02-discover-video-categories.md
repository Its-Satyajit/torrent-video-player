# 02 — Discover only offers video categories

Status: implemented and verified

## Acceptance criteria

- [x] Discover category tabs show only `All`, `Anime`, `Movies`, `TV Shows`,
      `Music`; `Books`, `Games`, `Pictures` and `Software` are removed.
- [x] Settings default search category offers the same video-only choices and
      ignores a persisted non-video default (falls back to `all`).
- [x] Coordinator rejects `SearchSetCategory` for non-video categories.
- [x] Registry resolves only video Discover category ids.
- [x] Tests and docs updated.

## Comments

Verified with `discover_navigation_uses_video_categories_only`,
`non_video_default_search_category_falls_back_to_all`, and
`discover_filters_media_library_and_content_settings_ui`.
