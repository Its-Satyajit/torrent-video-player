# Settings and Discover category consistency

Status: Done

P1 item 7 from the first-time UX audit (finding F22). Plan: `../spec.md`.

## Acceptance
- Settings → Search and Discover render the same five categories from one
  shared definition with identical names (`TV Shows`, not `TV`); no non-video
  Options appear.
- Valid saved default category survives restart and applies to Discover and
  Settings.
- Unsupported persisted categories are reported and repaired, not silently
  turned into All; unsupported saves are rejected.
- Regression tests cover shared labels, save → restart, legacy repair and
  invalid save rejection; Settings/Discover visually verified desktop and
  compact.

## Comments

Implemented (2026-12-22):
- `src/search/plugin.rs`: `DISCOVER_CATEGORIES` is now one labeled definition
  (`DiscoverCategory { id, label }`): All, Anime, Movies, TV Shows, Music.
  Added `discover_category`, `validate_discover_category` and
  `unsupported_default_category_message`; re-exported from `search`.
- `src/ui/search.rs`: removed the duplicate labeled array; Discover tabs and
  result category labels use the shared definition (`TV Shows` in both).
- `src/ui/settings.rs`: Default search category chips render from the shared
  definition (no Books/Games/Pictures/Software/TV labels); description now
  explains Discover uses it when the app restarts.
- Persistence: `LibraryManager::load_settings_report` reports a legacy or
  unknown stored category (`books` etc.), repairs the stored value to `all`
  and returns a visible notice; both coordinator startup paths surface it via
  `state.error`. `AppState::new` no longer silently coerces invalid input. Both
  `Coordinator::save_settings` and `LibraryManager::save_settings` reject
  unsupported categories (`AppError::InvalidInput`) without changing state,
  Discover selection or the DB.
- Tests: `search::plugin::tests::discover_categories_are_shared_and_validate_default_choice`,
  `core::state::tests::unsupported_default_search_category_is_reported_not_silently_ignored`,
  `ui::search::tests::discover_navigation_uses_video_categories_only`,
  `persistence_and_coordinator::{saved_default_search_category_applies_after_restart, unsupported_search_category_is_reported_repaired_and_rejected}`,
  `debug_ui::{settings_and_discover_share_categories_and_save_default, saved_default_category_selects_discover_and_settings_after_ui_restart}`.
- Visual verification: offscreen screenshots of Settings → Search
  (1280×800 and 600×900) and Discover (1280×800 and 600×900) with a test
  plugin show All/Anime/Movies/TV Shows/Music in order, TV Shows selected after
  choosing it, no hidden non-video chips, and no clipping or overlap.
- Verification: `cargo test`, `cargo clippy --locked --tests -- -D warnings`,
  `cargo fmt --check`, screenshot gate. Unverified: real Wayland/X11 window and
  pointer interaction (headless renderer only).
