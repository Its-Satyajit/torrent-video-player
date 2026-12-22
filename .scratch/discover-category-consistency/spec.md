# Settings and Discover category consistency (F22)

P1 item 7 from [`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md):
finding F22 — Settings offers category choices that Discover does not have,
non-video leftovers can silently become `all`, and the two screens do not share
one label set. No other P1/P2 items are in scope.

## Current behaviour (inspected)

- `src/search/plugin.rs` defines `DISCOVER_CATEGORIES: [&str; 5]`
  (`all`, `anime`, `movies`, `tv`, `music`) as ids only, plus
  `is_discover_category`.
- `src/ui/search.rs` has a second, private labeled list
  `DISCOVER_CATEGORIES: [(&str, &str); 5]` (All, Anime, Movies, **TV Shows**,
  Music) and its own `category_label` match that also knows the hidden Nova
  categories.
- `src/ui/settings.rs` iterates the id list from `search` but has its own
  label match (All, Anime, Books, Games, Movies, Music, Pictures, Software,
  **TV**) — so Settings says "TV" while Discover says "TV Shows", and stale
  non-Discover label branches remain.
- Persistence/validation:
  - `LibraryManager::load_settings` silently ignores a stored
    `search_default_category` that isn't a Discover category (leaving the
    default `"all"`).
  - `AppState::new` silently replaces an unsupported category with `"all"`.
  - `Coordinator::save_settings` and `LibraryManager::save_settings` accept an
    unsupported category without rejecting it.
  - Valid saved categories already load back into `AppState.search.category`,
    but there is no end-to-end regression test for save → restart → Discover
    and Settings state.

## Design

1. **One definition of Discover categories.**
   In `src/search/plugin.rs`:
   ```rust
   #[derive(Clone, Copy, Debug, PartialEq, Eq)]
   pub struct DiscoverCategory {
       pub id: &'static str,
       pub label: &'static str,
   }

   pub const DISCOVER_CATEGORIES: [DiscoverCategory; 5] = [
       DiscoverCategory { id: "all", label: "All" },
       DiscoverCategory { id: "anime", label: "Anime" },
       DiscoverCategory { id: "movies", label: "Movies" },
       DiscoverCategory { id: "tv", label: "TV Shows" },
       DiscoverCategory { id: "music", label: "Music" },
   ];
   ```
   Add helpers:
   - `is_discover_category(id)` — exact id match against the same constant;
   - `discover_category(id) -> Option<DiscoverCategory>`;
   - `validate_discover_category(id) -> Result<(), String>` — error names the
     unsupported value and lists the supported labels;
   - `unsupported_default_category_message(value) -> String` — the single
     user-facing notice used when a legacy/unsupported persisted value is
     repaired to `all`.
   Re-export the new items from `src/search/mod.rs`.
2. **Both screens render the same definitions.**
   - `src/ui/search.rs`: remove the private labeled array; Discover category
     tabs iterate `crate::search::DISCOVER_CATEGORIES` and use `.id`/`.label`.
     `category_label()` resolves Discover categories through
     `discover_category()` first (so result labels also say "TV Shows"), with a
     fallback only for hidden Nova categories used by plugin metadata.
   - `src/ui/settings.rs`: category chips iterate the same constant and use
     `chip(format!("settings.search_category.{id}"), label, active)`; remove
     the local label match (no Books/Games/Pictures/Software/TV chips). Update
     the row description to state that Discover opens on this category after
     restart.
3. **Saved preferences and restart.**
   - `LibraryManager::load_settings_report() -> (AppSettings, Vec<String>)`
     reads settings as before, but when `search_default_category` is present
     and unsupported it: records the explicit notice, resets the settings
     value to `"all"`, and repairs the stored DB value to `"all"` so the
     warning is shown once. `load_settings()` stays as a wrapper returning the
     settings.
   - Both coordinator startup paths (`AppCoordinator::new` and
     `new_local_test`) use the report and surface notices through
     `state.error(...)`, which appears in the in-flow notification banner.
   - `AppState::new` never silently coerces: an unsupported category becomes
     `"all"` and sets the same explicit error notification; valid categories
     leave `notification` untouched.
   - `Coordinator::save_settings` validates
     `validate_discover_category` before touching state or storage and reports
     the error; `LibraryManager::save_settings` also rejects unsupported values
     (`AppError::InvalidInput`) as a persistence guard.

## Acceptance criteria

- Settings → Search offers exactly the five Discover categories (All, Anime,
  Movies, TV Shows, Music) from the shared definitions; no Books, Games,
  Pictures, Software or "TV" label.
- Discover and Settings read labels/ids from `DISCOVER_CATEGORIES`; labels are
  identical ("TV Shows" in both), and a unit test locks the label set.
- Saving a supported default category (`tv`), shutting down and creating a new
  coordinator on the same data dir restores both
  `settings.search_default_category == "tv"` and
  `search.category == "tv"`, and Settings/Discover UI render that chip/tab
  selected.
- An unsupported persisted value (e.g. legacy `books` or `games`) is never
  silently shown as All: startup normalizes to All, repairs the DB value, and
  raises a visible error notification naming the unsupported value and
  explaining the reset; the next restart is clean.
- `Command::SaveSettings` with an unsupported category is rejected with a
  visible error and leaves the previous settings, DB value and Discover state
  unchanged. `LibraryManager::save_settings` rejects it too.
- Existing Discover categories, non-video hidden categories, search filtering,
  and unrelated settings saving behave unchanged.
- Tests updated/added; clippy/fmt/full test suite pass; screenshots of Settings
  → Search and Discover at desktop and compact widths visually checked.

## Files

- `src/search/plugin.rs`, `src/search/mod.rs` — labeled definitions and helpers.
- `src/ui/search.rs` — render from shared definitions; labels.
- `src/ui/settings.rs` — render chips from shared definitions; description.
- `src/core/state.rs` — explicit notice instead of silent fallback.
- `src/library/manager.rs` — load report/repair and save validation.
- `src/coordinator.rs` — startup notices and save validation.
- `tests/persistence_and_coordinator.rs` — restart, legacy repair and invalid
  save tests.
- `tests/debug_ui.rs` — Settings/Discover shared labels, selection, save and
  no non-Discover chips test.
- `docs/UX_FIRST_TIME_AUDIT.md`, `.scratch/discover-category-consistency/` —
  status updates.

## Regressions and notes

- The existing state test that asserts silent fallback to All is replaced with
  assertions on the explicit notification.
- Existing UI tests that check Discover categories continue to pass; tests
  targeting Settings chips use the new shared ids/labels.
- No validation of unrelated Settings text fields is introduced (F23 remains
  separate).
- No new crates; persistence format is unchanged (`search_default_category`
  remains a string setting, now validated on both boundaries and migrated from
  legacy values with a notice).
