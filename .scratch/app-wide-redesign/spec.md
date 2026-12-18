# Application-wide premium media application redesign

Status: implemented and verified (2026-12-18)

## Goal

Transform the existing GPUI-CE torrent-streaming application into one cohesive,
premium native desktop media application without replacing GPUI-CE, the Rust
backend, the playback engine, plugin runner, persistence or real data.

Screens: shell/top navigation, Home, Discover (already redesigned; audit and
keep), Library, Downloads, Plugins, Settings, History/details surfaces and the
cinematic video player (player redesign tracked in `.scratch/player-redesign`).

## Compatibility audit (2026-12-18)

- `gpui-ce 0.3.0`, `gpui_ce_platform 0.3.0`, `gpui-icons = "=0.11.0"` pinned.
- Installed gpuicn CLI 0.15.3 / registry v0.15.3 emits source for
  `gpui-kit = "=1.0.0"` (upstream gpui facade), whose types are incompatible
  with GPUI-CE. Migrating the app off GPUI-CE is out of bounds.
- Decision: mirror gpuicn's token/component patterns in project-owned
  GPUI-CE primitives (`src/ui/components.rs`), use gpui-icons exclusively and
  document the decision in ADR 0008.
- GPUI-CE supports `.focusable()`, `.tab_stop(true)`, `.focus_visible(...)` and
  keyboard activation of `.on_click` via Enter/Space. Tab/Shift+Tab currently
  only work in the player; bind them application-wide.

## Design system

- Palette: bg `#0B0B0F`, elevated `#111116`, surface `#18181F`, elevated
  surface `#202029`, text `#F5F5F7`, muted `#92929F`, accent `#8B5CF6`,
  secondary accent `#A78BFA`, subtle border `rgba(255,255,255,0.08)`.
- Geist / Geist Mono; page titles 28-34px, section 18-22px, card 14-16px,
  body 13-14px, metadata 11-12px.
- Shared primitives: buttons, icon buttons, tabs/underline filters, toggle
  switches, section headings, inputs, progress bars, dialogs/popovers, poster
  and media cards, focus-visible ring.
- Page-specific composition, no forced card template; no permanent sidebar.

## Requirements by screen

- **Shell**: horizontal top navigation Home, Discover, Library, Downloads,
  Plugins and Settings; brand left, global actions right (Add Video, Search,
  profile); active/hover/focus states; responsive compact menu; keyboard
  operable; no domination of content.
- **Home**: welcoming hero (real continue-watching or real recent content, or
  guided empty state), Continue Watching, Recently Added, Recent Activity,
  compact Active Downloads summary; real metadata/artwork only.
- **Discover**: preserve the redesigned cinematic search, category tabs,
  advanced filter drawer, result cards, skeleton/empty/error states; ensure
  keyboard operability/focus rings.
- **Library**: "Your Library" collection with search, category tabs, sorting,
  grid/list toggle, poster cards/rows with title/year/quality/type/status and
  essential actions always available; preserve media grouping, torrent/local
  sections and filters.
- **Downloads**: header, add action, status tabs (All/Downloading/Queued/
  Completed/Paused/Failed), prioritized active rows with title, progress,
  speeds, size, seeds/peers, ETA/state; cleaner completed section; contextual
  advanced actions (pause, resume, play, details, priority, remove, delete);
  real-time updates without focus loss; empty states per filter.
- **Plugins**: marketplace-style Plugins page with header, search, filter tabs
  (All/Enabled/Disabled; no fabricated Available/Updates), trust warning,
  install row, plugin cards with real name/engine/description/metadata/
  categories/status and enable/disable/remove actions; no invented config.
- **Settings**: preference center with header, settings search, category tabs
  (All + real sections), grouped section rows with switches/inputs/chips,
  preserve persistence and Save behavior, dirty indicator.
- **Player**: tracked in `.scratch/player-redesign`: video-dominant canvas,
  top/bottom overlays, menus, intelligent auto-hide, keyboard shortcuts and
  focus.

## Accessibility

- Global Tab/Shift+Tab traversal on every screen; Enter/Space activation of
  focused controls; arrow-key handling for sliders/menus; Escape dismissal;
  visible focus rings; accessible roles/labels/states; no traps; focus
  restoration for overlays; text inputs unaffected; player shortcuts intact.

## Constraints

Preserve all existing functionality, data sources, IDs used by stable flows,
persistence, torrent engine, library indexing, plugin lifecycle, playback and
window resizing. No fake content or fabricated plugin/activity states.
