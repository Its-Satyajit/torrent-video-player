# Terminology, navigation names and Settings IA pass (F2, F20, F24)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` findings F2, F20, F24.
Spec: `../spec.md`.

## Scope

- One name per concept across nav, profile menu, Settings, Library, History
  and Home (F2, F20).
- Remove duplicate Plugins/Settings destinations from the Local profile menu.
- Align Settings tab/section names and fix the auto-disable description (F24).
- Update registry, tests, docs and screenshot baselines where pixels move.

## Acceptance

See `../spec.md` criteria 1–6.

## Comments

Implemented (2026-12-22):
- `src/ui/shell.rs`: `topnav.search` label/aria/tooltip is `Open Discover
  search`; Local profile menu keeps only profile info and app version (no
  Plugins/Settings/History duplicates).
- `src/ui/settings.rs`: tab + section `Services`; tab + section `Backup &
  Restore` (ids `settings.category.data` / `settings.section.data` kept stable);
  auto-disable copy now says 5 completed searches with under 30% success;
  Settings → Search row label is `Plugins`.
- `src/ui/library.rs`: heading `Library`. `src/ui/history.rs`: heading `History`
  with registered `history.heading` and `history.list_heading` (`Watch
  history`). `src/ui/home.rs`: library shelf `In your library`.
- `src/ui/component_registry.rs`: updated descriptions, added
  `history.heading` / `history.list_heading`, removed `topnav.profile.plugins`
  and `topnav.profile.settings`.
- Tests (`tests/debug_ui.rs`): updated profile-menu expectations and added
  assertions for magnifier label, Library/History/Home/Settings names and
  `Manage plugins`.
- Docs updated (`UI_DESIGN.md`, `INTEGRATIONS.md`, `MEDIA.md`,
  `SEARCH_PLUGINS.md`, audit implementation status). Screenshot gate re-seeded
  for 09-library-compact only; all 10 baselines match.
- Verified: `cargo fmt --check`, `cargo clippy --tests`, full `cargo test`,
  `cargo test --test ui_screenshots -- --ignored --nocapture`.
