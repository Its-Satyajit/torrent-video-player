# 01 — Plugin self-test on the Plugins page

Status: implemented and verified

## Acceptance criteria

- [x] Manager runs only video-related declared categories with predefined
      queries and reports per-category results/errors without recording
      reliability.
- [x] Coordinator has `SearchTestPlugin`, tracks per-engine test state and
      emits `PluginTestFinished`.
- [x] Each plugin row has a **Test** button and result panel with query,
      result count/error and elapsed time.
- [x] Registry, docs, README and tests cover video-only categories, all-only
      and non-video-only plugins, failures, coordinator and UI.

## Comments

Verified by `plugin_test_queries_only_video_categories_with_predefined_terms`,
`plugin_test_reports_no_video_categories_for_non_video_plugin`,
`coordinator_plugin_test_reports_video_categories` in
`tests/search_plugins.rs` and
`plugins_page_test_runs_predefined_video_category_queries` in
`tests/debug_ui.rs`.
