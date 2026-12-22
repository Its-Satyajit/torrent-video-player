# History in primary navigation and desktop/compact nav consistency

P1 item 6 from [`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md):
findings F1 (History hidden behind the "Local profile" avatar menu) and F3
(compact layout navigation model differs from desktop). No other P1/P2 items
are in scope.

## Existing architecture (inspected before modifying)

- `src/ui/shell.rs` owns the whole top chrome:
  - `render_top_nav()` — brand, centered desktop links, right-side actions
    (`Add Video`, search, theme, profile, and a hamburger on narrow windows).
    Its desktop link list is a local 6-item array (Home, Discover, Library,
    Downloads, Plugins, Settings); no History entry.
  - `top_nav_link()` — builds one desktop link and currently special-cases
    selected state (`screen == Home && current == History`).
  - `render_profile_menu()` — avatar menu with History, Search plugins and
    Settings; this is the only desktop entry point for History (plus the Home
    "View history" shortcut when a hero exists).
  - `render_compact_nav_menu()` — a second, separately maintained 7-item list
    (Home, Discover, Library, Downloads, History, Settings, Plugins) with
    different ids (`topnav.menu.history/settings/plugins`) and extra selected
    hacks (`SearchPlugins` marks Discover as selected).
  - `COMPACT_NAV_BREAKPOINT = 720.0` — measured: the 6-item desktop bar
    already clips the right-side actions below ~1040 px (e.g. at 800 px the
    Settings link ends at x=891 and Add Video is clipped at 907..1030). Adding
    a seventh link pushes the minimum fitting width up further.
- `src/app.rs` opens/closes `topnav_menu_open` / `profile_menu_open` and
  renders the panels on top of the root; `Escape` closes them.
- `src/ui/component_registry.rs` lists static component ids for the snapshots
  and debug overlay (`nav.*`, `topnav.profile*`, `topnav.menu*`).
- `tests/debug_ui.rs` has `top_navigation_profile_and_compact_menus_work`,
  which currently asserts the profile-menu History path and the old
  `topnav.menu.*` compact ids.

## Expected behaviour

1. **One shared primary navigation definition** in `shell.rs`
   (`PRIMARY_NAV`), in display order:
   Home, Discover, Library, Downloads, **History**, Plugins, Settings.
   Desktop top bar and compact hamburger menu both render this exact list with
   the same labels, icons, `nav.<name>` ids and aria semantics.
2. **Selected state** is `current == screen` for every item in both layouts;
   History highlights History (not Home), and Plugins highlights Plugins (not
   Discover).
3. **History is easy to discover:** it is a visible primary link in the desktop
   top bar and a top-level item in the compact menu. It is removed from the
   Local profile menu (no duplicate entry); the Home "View history" shortcut
   and the History screen itself are unchanged.
4. **Responsive fit without clipping:** desktop link spacing is tightened
   slightly so all seven links fit at 1280 px logical width (the screenshot
   gate width) with clear separation from the right-side actions. The compact
   breakpoint is raised to the measured minimum fitting width so narrower
   windows switch to the hamburger before anything overlaps; compact and
   desktop items/order stay identical so nothing is lost when the layout
   collapses.
5. **Preserved behaviour:** navigation still closes open menus, navigates with
   the existing `coordinator.navigate`, keeps Tab/focus traversal on links,
   keeps the right-side search/theme/profile/Add Video actions, keeps the
   compact menu panel open/close behaviour and the version line in the profile
   menu.
6. **Registry:** add `nav.history`; remove ids for the deleted controls
   (`topnav.profile.history`, `topnav.menu.history`, `topnav.menu.settings`,
   `topnav.menu.plugins`); update the profile-menu description.

## Files and components

- `src/ui/shell.rs` — shared `PRIMARY_NAV`, desktop link rendering, selected
  logic, link padding, compact breakpoint, compact menu rendering, profile
  menu item list.
- `src/ui/component_registry.rs` — static component metadata updates.
- `tests/debug_ui.rs` — update the existing navigation test, add a dedicated
  History / layout-consistency test across desktop (1920, 1440, 1280) and
  narrow (breakpoint−1, 600×900) windows.
- `docs/UX_FIRST_TIME_AUDIT.md` — mark F1/F3 (P1 item 6) implemented.
- Screenshot baselines under `target/ui-screens/baseline/` — regenerated for
  the intended top-nav spacing/History change and visually reviewed.

## Acceptance criteria

1. Desktop (≥ breakpoint): `nav.home`, `nav.search`, `nav.library`,
   `nav.downloads`, `nav.history`, `nav.plugins`, `nav.settings` are all
   rendered left-to-right in that order, with labels Home, Discover, Library,
   Downloads, History, Plugins, Settings.
2. Clicking `nav.history` navigates to History; `nav.history` reports selected
   and `nav.home` does not. Selecting Plugins highlights Plugins only.
3. At 1280 px and wider, no top-nav link overlaps another link, the brand area
   or the right-side `shell.add_video` control, and every link is inside the
   window.
4. At widths below the breakpoint (including 600×900), the desktop links are
   absent, the hamburger (`topnav.menu`) is present, and its panel lists the
   same seven `nav.*` ids in the same order and within the viewport; clicking
   History in the panel navigates to History, closes the panel, and the next
   open shows History selected (Home not selected).
5. The Local profile menu no longer contains History, still opens/closes, and
   still offers Search plugins and Settings.
6. Existing navigation paths (top-bar search → Discover, Settings/Plugins
   links, Home "View history", Tab traversal to `nav.settings`) keep working.
7. `cargo test`, `cargo clippy --locked --tests -- -D warnings`,
   `cargo fmt --check` and the screenshot gate pass after baseline regeneration.

## Regressions and dependencies

- Existing tests that reference `topnav.profile.history` or `topnav.menu.*`
  must be updated to the unified `nav.*` ids; the registry uniqueness test
  must keep passing after removing obsolete entries.
- `COMPACT_NAV_BREAKPOINT` is private to `shell.rs`; screens keep their own
  720 px content breakpoint, so between the new nav breakpoint and 720 px the
  top chrome uses the hamburger while page content remains desktop — this is
  valid and avoids overflow; verify visually at 900×800.
- `topnav.profile_menu`/`topnav.menu_panel` anchor under `TOP_NAV_HEIGHT` and
  are unchanged.
- Screenshot baselines for all desktop screens change slightly because of the
  History link and tighter link padding (intended); compact shots only if
  affected (expected unchanged; verify).

## Tests

- Update `tests/debug_ui.rs::top_navigation_profile_and_compact_menus_work`:
  desktop nav includes History; profile menu no longer has History; navigate
  to History through `nav.history`; compact panel uses the unified `nav.*` ids.
- New `tests/debug_ui.rs::history_navigation_is_primary_and_consistent_across_layouts`:
  - at 1920, 1440 and 1280: all seven links present in order, no overlap
    between consecutive links, all links left of `shell.add_video`, inside the
    window;
  - History click navigates and selects only History;
  - at `breakpoint-1` and 600×900: desktop links absent, hamburger present,
    panel shows the same seven ids in the same order inside the viewport,
    History navigation works, selection matches desktop;
  - profile menu has no History entry at either layout.
- Manual/visual verification of regenerated screenshots (desktop + compact) and
  a 900 px intermediate width snapshot check.
