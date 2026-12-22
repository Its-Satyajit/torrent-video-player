# History in primary navigation and consistent desktop/compact nav

Status: Done

P1 item 6 from the first-time UX audit (findings F1, F3). Plan: `../spec.md`.

## Acceptance
- History is a primary link in the desktop top bar and the compact menu, with
  the same shared item list/order (`Home, Discover, Library, Downloads,
  History, Plugins, Settings`) and `nav.*` ids in both layouts.
- Selected state is the current screen only (History selects History, Plugins
  selects Plugins); compact breakpoint prevents nav overflow at narrow widths
  while desktop (1280+) stays desktop.
- Profile menu no longer duplicates History.
- Automated UI tests cover desktop (1920/1440/1280) and narrow (breakpoint-1,
  600x900) layouts; registry, docs and screenshot baselines updated.

## Comments

Implemented (2026-12-22):
- `src/ui/shell.rs`: added shared `PRIMARY_NAV` (Home, Discover, Library,
  Downloads, History, Plugins, Settings) used by both the desktop top bar and
  the compact hamburger menu; all items use `nav.*` ids and `current == screen`
  selection (removed the Home-on-History and Discover-on-Plugins hacks); link
  horizontal padding tightened 11px → 9px; removed History from the Local
  profile menu; `COMPACT_NAV_BREAKPOINT` raised 720 → 1280 (measured minimum
  width where the seven links fit without clipping the right-side actions).
- `src/ui/component_registry.rs`: added `nav.history`, normalised `nav.plugins`
  to `nav_item`, removed obsolete `topnav.profile.history` and
  `topnav.menu.{history,settings,plugins}` entries.
- Tests (`tests/debug_ui.rs`): updated
  `top_navigation_profile_and_compact_menus_work`; added
  `history_navigation_is_primary_and_consistent_across_layouts` covering
  1920/1440/1280 desktop geometry and selection, 1279 and 600×900 compact menu
  order/geometry/selection, History navigation and no History in the profile
  menu at both layouts.
- Screenshot baselines regenerated for the intended top-bar change (desktop
  01–05; player and compact unchanged) and reviewed; an additional offscreen
  pass checked 600×900 and 900×800 with the compact menu open and 1280×800 on
  History (all seven items visible, in order, unclipped, History selected).
- Verification: `cargo test`, `cargo clippy --locked --tests -- -D warnings`,
  `cargo fmt --check`, screenshot gate all pass. Visual checks used the
  headless renderer; a real Wayland/X11 window (pixel rendering, hover states,
  real pointer input) was not exercised.
