# Terminology, navigation names and Settings IA pass (F2, F20, F24)

Implementation spec for findings F2, F20 and F24 from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md). This is
P1 item 12 of the audit's prioritized improvement plan.

## Problems

- **F2** — Names disagree across surfaces:
  - nav `Plugins` vs profile menu `Search plugins` vs Settings row
    `Search plugins`.
  - `Settings` appears twice: nav and the Local profile menu.
  - the magnifier in the top bar is labelled `Search` but opens Discover
    search.
  - Library page heading `Your Library` vs nav `Library`.
  - History page heading `Recently watched` vs nav `History`.
- **F20** — Home shows `Recently watched` (history) above `Recently added`
  (library), and History's list heading is `Continue watching`, the same label
  as Home's continue-watching hero.
- **F24** — Settings tab `Services` vs section heading `Third-Party
  Services`; tab `Data` holds backup/restore; the auto-disable description
  says "5 failed-search samples" while the real rule is 5 completed samples
  (successes + failures) with under 30% success.

## Design

### F2: one name per concept

- `Plugins` is the destination name everywhere:
  - Settings → Search row label becomes `Plugins` (description: "Install,
    enable, update and remove search plugins that supply results for
    Discover."); the `Manage plugins` button and `settings.manage_plugins` id
    stay.
  - Remove the duplicated `Plugins` and `Settings` links from the Local
    profile menu. The menu keeps the local-profile header and the app version;
    primary navigation is the only navigation model.
- Magnifier button `topnav.search` label/aria/tooltip becomes
  `Open Discover search` (behaviour is unchanged: opens Discover with the
  query focused).
- Library page heading (`library.heading`) becomes `Library`.
- History page heading becomes `History` with a new registered heading id
  `history.heading`; its subtitle stays.
- History list heading (`Continue watching`) becomes `Watch history` so
  `Continue watching` refers only to the Home hero.

### F20: Home shelf naming

- Home's library shelf heading (`home.section.library`) becomes `In your
  library`, subtitle "Movies, shows and files from your library.".
- Home's `Recently watched` shelf (history items after the hero) keeps its
  name; it now sits unambiguously against `In your library`.

### F24: Settings IA and copy

- Align the tab and section heading: `Services` for both
  (`settings.category.services` / `settings.section.services`); the section
  description already lists metadata providers, availability and cache.
- Rename the `Data` tab and section heading to `Backup & Restore`
  (`settings.category.data` / `settings.section.data` ids stay stable to avoid
  churning tests and the debug tree; deliberate: label-only rename).
- Fix the auto-disable description to match
  `AUTO_DISABLE_MIN_SAMPLES = 5` over completed samples and
  `AUTO_DISABLE_MAX_SUCCESS_RATE = 0.30`: "after at least 5 completed searches
  with under 30% success".

## Files

- `src/ui/shell.rs` — magnifier label, drop profile-menu destination links.
- `src/ui/settings.rs` — tab labels, section headings/match strings,
  auto-disable copy, Plugins row label.
- `src/ui/library.rs`, `src/ui/history.rs`, `src/ui/home.rs` — page/section
  headings.
- `src/ui/component_registry.rs` — update descriptions, add `history.heading`,
  remove `topnav.profile.plugins` / `topnav.profile.settings`.
- `tests/debug_ui.rs` — update profile-menu expectations; assert the unified
  labels on Library, History, Home, Settings and the magnifier.
- `docs/UI_DESIGN.md`, `docs/INTEGRATIONS.md`, `docs/MEDIA.md`,
  `docs/UX_FIRST_TIME_AUDIT.md`.
- Screenshot baselines re-seeded if heading/tab changes move pixels.

## Acceptance criteria

1. Nav, Settings row and registry all use `Plugins`; the Local profile menu
   contains no navigation duplicates (no `Plugins`, `Settings` or `History`
   entries) and still closes on navigation.
2. `topnav.search` exposes `Open Discover search` as its label/tooltip and
   still opens Discover with the search focused.
3. `library.heading` reads `Library`; `history.heading` reads `History`;
   History's list heading reads `Watch history`; Home's library shelf reads
   `In your library`.
4. Settings tab and section names match: `Services` and `Backup & Restore`;
   auto-disable description says "completed searches" and matches the real
   rule.
5. Existing backup/restore, provider and plugin tests keep passing with the
   stable ids; desktop and 600×900 layouts stay unclipped.
6. `cargo fmt --check`, `cargo clippy --tests`, `cargo test` and the
   screenshot gate pass.
