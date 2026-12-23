# UI design — Torrent Video Player

Status as of 2026-12-18 — application-wide redesign in progress. This document
is the single design reference for the shell, every page and the video player.
Implementation tickets live in `.scratch/app-wide-redesign/` and
`.scratch/player-redesign/`; the earlier brief and audit remain in
[`UX_REDESIGN.md`](UX_REDESIGN.md).

## Direction

A native desktop media application: cinematic and content-first, neutral
Ocean-inspired surfaces with one purposeful blue accent in separate light and
dark palettes, clear typographic hierarchy, generous whitespace,
subtle separators and elevation, and a compact horizontal top navigation bar.
No permanent sidebar. Each page has its own composition:

- **Home** feels welcoming: hero, Continue Watching, In your library, Recent
  Activity and a compact Active Downloads summary.
- **Discover** feels exploratory: large search, compact underline categories,
  collapsed advanced filters and cinematic result cards.
- **Library** feels personal: a poster collection with search, category tabs,
  sort, grid/list view and context actions.
- **Downloads** feels powerful but uncomplicated: status tabs, prominent
  active progress, cleaner completed rows and tucked-away advanced actions.
- **Plugins** feels like an extension marketplace: search/filter/sort controls,
  scannable plugin list rows and the existing install/trust/enable/remove
  lifecycle.
- **Settings** feels like a preference center: search, category tabs and
  grouped setting rows with switches/selects/inputs.
- **Player** feels cinematic: video-dominant canvas, restrained top/bottom
  overlays, compact menus and optional Diagnostics.

## Technology and gpuicn compatibility

- Runtime: Rust + **GPUI-CE 0.3.0** (`gpui-ce`, `gpui_ce_platform`).
- Icons: **gpui-icons 0.11.0** (`=0.11.0` pinned), Lucide names served by
  `src/assets.rs`; every icon is a `LucideIcon`. No emoji, unicode icon
  substitutes or ad-hoc SVGs.
- **gpuicn** CLI 0.15.3 is installed and `gpuicn.toml` pins registry v0.15.3.
  Generated gpuicn component source targets `gpui-kit = "=1.0.0"` (upstream
  `gpui` 0.3.0 facade), whose `App`/`Window`/`IntoElement`/`Rgba` types are
  incompatible with GPUI-CE. Linking gpuicn source would require migrating the
  whole app off GPUI-CE, which is out of bounds. See
  [`docs/adr/0008-app-wide-design-system.md`](adr/0008-app-wide-design-system.md).
- Decision: mirror gpuicn's shadcn/Nova token hierarchy and component patterns
  in project-owned GPUI-CE primitives (`src/ui/components.rs`, player
  primitives in `src/ui/player/`) using gpui-icons. Do not upgrade or migrate
  dependencies for the redesign.

## Design tokens

Tokens live in [`src/ui/theme.rs`](../src/ui/theme.rs) as a `Palette` with
separate light and dark values. The app follows the platform window appearance
(`AppView` observes `WindowAppearance`) and resolves role accessors at runtime,
so no page or component carries literal color values. Both palettes are covered
by WCAG contrast unit tests.

Palette roles: `bg`, `elevated`, `surface`, `surface_elevated`, `surface_hover`,
`accent`, `accent_hover`, `accent_active`, `accent_soft`, `focus`, `text`,
`text_muted`, `border`, `subtle_border`, `selected_bg`, `accent_tint`, `ink`,
`success_bg`/`success`, `danger_bg`/`danger_hover`/`danger_text`,
`warning_bg`/`warning`, `overlay`, `link`, placeholder tints and `player_*`.

| Role | Light | Dark |
|---|---|---|
| Background | `#FFFFFF` | `#0B1220` |
| Elevated | `#F8FAFC` | `#0F1A2E` |
| Surface | `#F1F5F9` | `#16213A` |
| Surface elevated / hover | `#E2E8F0` | `#1E2C4A` / `#24345A` |
| Primary action | `#1D4ED8` | `#60A5FA` |
| Action hover / active | `#1E40AF` / `#1E3A8A` | `#7CB8FB` / `#3B82F6` |
| Text on primary action | `#FFFFFF` | `#0B1220` |
| Link / accent text | `#1D4ED8` | `#93C5FD` |
| Main text | `#0F172A` | `#F1F5F9` |
| Muted text | `#475569` | `#A3B1C6` |
| Border | `#64748B` | `#7C8BA3` |
| Focus ring | `#1D4ED8` | `#93C5FD` |
| Selected background | `#DBEAFE` | `#1E3A5F` |
| Success / bg | `#166534` / `#DCFCE7` | `#6EE7B7` / `#123326` |
| Danger text / bg | `#991B1B` / `#FEE2E2` | `#FCA5A5` / `#3A1A21` |
| Warning / bg | `#92400E` / `#FEF3C7` | `#FCD34D` / `#3A2E16` |

Hairline dividers use `subtle_border` (12% ink alpha). Media overlays (video,
artwork scrims, the cinematic player chrome) use the fixed dark `MEDIA_*` /
`PLAYER_*` tokens in both appearances so light text stays legible over
arbitrary video and posters; the player canvas remains dark in light mode by
design.

Contrast verified in sRGB for both palettes: primary text >= 7:1 on all
surfaces; muted/accent/status text >= 4.5:1 on all surfaces and tinted status
backgrounds; primary-action ink, hover and active states >= 4.5:1; borders,
focus rings and selected accents >= 3:1.

## Typography and spacing

- **Geist** for headings, body, buttons, labels and navigation; **Geist Mono**
  for speeds, sizes, times, hashes and technical statistics. Bundled under
  `assets/fonts/` (SIL OFL, `assets/fonts/OFL.txt`) and registered at startup.
- Hierarchy: page titles 28-34 px semibold; section headings 18-22 px; card
  titles 14-16 px medium/semibold; body/supporting 13-14 px; metadata 11-12 px.
- Spacing: page content uses the shared `layout` tokens
  (`CONTENT_PADDING_X` 36 px, `CONTENT_PADDING_Y` 30 px,
  `CONTENT_PADDING_COMPACT` 16 px, `SECTION_GAP` 24 px) so every screen starts
  its content on the same grid and the left edge does not shift between pages;
  `layout::responsive_columns` derives grid fits from the same gutter. Row gaps
  8-16 px, control heights 34-40 px; radii 6/10/14/18 px.
- Use grouping, whitespace, typography and subtle separators — not a card
  around every item.

## Icons

`src/ui/widgets.rs::icon(LucideIcon)` renders embedded Lucide SVGs through
`src/assets.rs`. Consistent sizes: 14-16 px inline/nav, 16-18 px buttons, 20-24
px empty states/hero placeholders. Icon-only buttons always carry `aria_label`,
a hover tooltip and a visible focus ring. The component registry
(`src/ui/component_registry.rs`) is the source of truth for stable
debug/accessibility IDs.

- Text buttons use the shared `button`, `primary_button`, `danger_button` and
  `ghost_button` families; the `*_with_icon` variants add a 15 px leading Lucide
  icon with the same 6 px gap, alignment and colour tokens. Icons are reserved
  for actions where they aid recognition (Add, Play, Pause, Download, Choose
  file, Refresh, Reset, Trash/Delete, Back up/Restore); passive or ambiguous
  controls keep text only rather than adding decoration.
- `icon_only_button(id, label, icon)` is the square icon-only primitive for
  familiar actions (dialog close, queue priority `−`/`+`). It sets
  `aria_label`, `accessibility_id`, a debug selector and a hover tooltip;
  `components::icon_button` provides the same tooltip for top-nav buttons and
  `player_icon_button` for player chrome. Both use the same focus ring and
  accessibility name contract.
- Every destructive or hard-to-reverse action first opens the shared
  `confirm.dialog` modal (`src/app.rs`, `DestructiveAction`): it names the item,
  states exactly what will change, and offers Cancel plus an action-specific
  confirm button. Cancel receives default focus; Escape closes the dialog.
  Permanent high-impact actions (deleting downloaded files, restoring a backup
  over the library) additionally require typing `DELETE` or `RESTORE` before
  the confirm button is enabled. The confirmation overlay renders above media
  details and other dialogs, and its stable IDs are
  `confirm.{overlay,dialog,title,message,input,cancel,accept}`.
- Every dialog carries a close (X) icon button in its top-right corner, on the
  title row: `add_video.close`, `media_details.close_x`, `series_details.close_x`,
  `search_details.close_x`, `confirm.close_x`, `plugin_trust.close_x`, and the
  player popovers `player.menu.close` (their header row is the same pattern).
  The X closes the dialog without running its action; footers keep their
  labelled Close/Cancel buttons as well.
- Card action rows wrap inside the card (`flex_wrap`): a card must never clip
  its own buttons at the right edge when it carries a primary action plus
  Details.

## Shell and navigation

- Compact horizontal top bar (`topnav`, 56 px) spanning the window, subtly
  elevated background with a hairline bottom border; not visually dominant.
- Left: brand mark/name. Center: Home, Discover, Library, Downloads, History,
  Plugins, Settings with Lucide icons. Right: primary **Add Video**, search,
  theme toggle and local profile actions. The Local profile menu shows the
  local profile header and app version only; it duplicates no navigation
  destination. At compact widths the primary action shortens to a labelled
  `+ Add` pill with an `Add Video` tooltip instead of an unlabeled icon.
- The search action is a shortcut, not a destination: its tooltip/aria label
  is `Open Discover search` and it opens Discover with the query field focused
  (the same behaviour as `Ctrl K`), so it never competes with the Discover nav
  link for a selected state.
- Active route: accent text/icon plus restrained selected pill and
  `aria_toggled`. Exactly one destination is selected at a time (Torrent
  details keeps Downloads selected). Hover uses `SURFACE`; keyboard focus uses
  a visible focus ring.
- Responsive: below 1280 px the center links move into a compact menu
  (`topnav.menu` / `topnav.menu_panel`) with the same seven destinations in
  the same order; brand shortens to `TVP`.
- Content spans the full window width with the shared 36 px gutters (16 px
  compact) below the top bar; the Player uses the full window and has no global
  top bar.
- A theme toggle (`topnav.theme`, Sun/Moon icon) switches between the light and
  dark palettes from the top navigation and remembers the choice; until it is
  used, the app follows the platform appearance.

## Shared components and accessibility

Project-owned primitives live in [`src/ui/widgets.rs`](../src/ui/widgets.rs)
and [`src/ui/components.rs`](../src/ui/components.rs) (buttons, icon buttons,
tabs, switches, search field, section headings, cards, progress, dialogs,
popovers, focus ring).

Keyboard accessibility uses actual GPUI-CE focus APIs:

- Interactive elements are focusable tab stops (`.focusable().tab_stop(true)`
  or explicit `.track_focus` for composite controls) with `.focus_visible`
  focus rings.
- Tab / Shift+Tab are bound application-wide to `Window::focus_next` /
  `focus_prev` (player keeps its reveal-on-focus handling).
- Enter / Space activate focused `.on_click` controls through GPUI-CE's built-in
  keyboard click synthesis; text inputs keep their editing/IME key handling.
- Sliders and player menus handle arrows; Escape closes dialogs/menus/filters
  before leaving fullscreen; no keyboard traps.
- Roles, labels, `aria_selected`/`aria_toggled`/`aria_expanded` and numeric
  slider values are set on every control and verified through the debug tree.

## Screens (target state)

| Screen | Composition |
|---|---|
| Home | Welcome header with a persistent `Open local video...` action once content exists; cinematic Continue Watching hero (or guided empty state leading with local video and without artwork using a wide banner backdrop with a quiet watermark, never a centred poster monogram) with a darkened `CONTINUE WATCHING` badge, cleaned titles with the raw filename as a secondary line and human-readable `Last played 14 Nov 2023` dates; In your library shelf with posters/placeholders; Recently watched shelf/activity; compact Active Downloads summary with Open Downloads; all actions keyboard accessible. The Add Video dialog leads with a primary `Open local video...` action and local-first copy, then an `Or add a torrent` section with the magnet/.torrent/URL input, Paste, Add, and a `Torrent downloads go to …` destination line (`add_video.download_dir`). |
| Discover | Header + subtitle, large search with `Ctrl K`, underline category tabs, collapsed advanced filter drawer (including `Video torrents only`, which hides results without video, unavailable metadata and results not checked yet; minimum seeders defaults to 10+; 90+ sources use a searchable bounded source picker `search.source_filter_input` / `search.engine.list`), concise single-row result list (small thumbnail, title/year/quality/size/source/seeders/leechers, inline state (`Verified` with check icon) / duplicate badges, compact details/source-page icons and Play now / Add to library actions), one compact status strip combining the short summary, failed-sources chip (names and app-log note in tooltip/accessible label) and info-icon action hint, enabled-source count, a compact `Show 20 more` status-strip action (full count in tooltip/accessible label) that reveals and checks the next page, honest not-checked states, compact skeleton rows/empty/error states. |
| Library | "Library" header/subtitle, search field, media category tabs (All, Movies, TV Shows, Anime, Other), separate Source filter (All sources, Torrents, Local files), sort control and grid/list toggle; poster cards or rows with year/quality/type/status and visible Play/Details actions; each item shown once with represented torrents' raw rows behind a collapsed Raw torrents disclosure and a single first-run empty state. |
| Downloads | Header + Add Video; status tabs All/Downloading/Queued/Completed/Paused/Failed (Queued matches only Queued rows); download slot status (`Max N at once` / `K of N slots used`); active transfers prioritized with title, progress, speeds, size, seeds/peers, ETA/state and primary pause/resume/play; cleaner completed rows; `More`/`Hide options` disclosure with a chevron containing queue priority with a plain-language explanation, a collapsed `Technical details` disclosure for raw engine stats (state, downloaded, peers, priority), remove, remove + delete; density toggle; per-filter empty states. |
| Plugins | Header whose subtitle says plugins supply results for Discover, **Reload plugins** and **Check for updates** with distinguishing tooltips, trust warning preserved; install from URL/file with a scrolling trust confirmation list; a 3-step setup hint when empty; search + All/Enabled/Disabled filters + sort (Name/Updated/Reliability); installed plugins as a compact single-column list (not cards) with name, engine, metadata, categories, status, source, updated/installed dates, a compact reliability summary with a Details toggle for the breakdown, enable/disable/update/reset/remove (remove and reset confirmed); honest state (no invented marketplace availability or configuration). |
| Settings | "Settings" header/subtitle + Save changes/dirty indicator; search field; category tabs (All plus Playback, Downloads, Network, Search, Content & Subtitles, Services, Backup & Restore, About); grouped rows with switches/inputs/chips; Backup & Restore includes `Clear library…` (`settings.clear_library`) which asks for confirmation and clears all media items, history and torrents from Home and Library while keeping downloaded files on disk; all existing settings and persistence preserved. |
| History | "History" header, "Watch history" list with cleaned titles, secondary filenames, human-readable last-played dates, progress, Continue/Remove/Clear and library link. |
| Torrent details / media details | Torrent details has a Back to Downloads action (Downloads stays active in navigation), plain selection summary, a resolving card whose copy explains both single-video auto-start and multi-video selection and offers a visible Cancel action, file/folder checkboxes, a marked Play target, and clear Play now / Download selected / Play this actions with explanatory hints and tooltips. Media details keeps existing metadata, playback/download actions and management dialogs. |
| Player | Cinematic shell per `.scratch/player-redesign/spec.md`: video canvas, top/bottom overlays, Subtitles/Audio/Speed/Settings/More menus, Diagnostics, a top-bar `?` Keyboard shortcuts sheet (also bound to `?`) listing every player shortcut, shortcut hints in control tooltips and More menu trailing labels, labelled network stats (`Peers`, `Down`, `Up`), auto-hide, keyboard/focus. |

## Scroll containers and responsive layout

- Every screen root has exactly one vertical scroll container built with
  `.overflow_y_scroll().restrict_scroll_to_axis()`, wrapping a non-shrinking
  content column (`w_full().flex_shrink_0()`). Page content stacks naturally
  and never shrinks inside the scroll viewport.
- Horizontally wrapping shelves (Home continue/recently watched/in your
  library, Library card grids, Discover results) use
  `flex().flex_wrap()` with fixed-width `flex_none()` children instead of CSS
  grid or nested horizontal/vertical scroll containers.
- Discover's category strip is the only horizontal scroll region and is
  axis-restricted so it never captures vertical wheel/trackpad input.
- Downloads, Settings, History, Torrent details and dialogs use the same
  content/scroll split. This prevents simultaneous nested scrolling and card
  overlap at every supported window width.

## Known gaps

- Actual gpuicn components cannot link against GPUI-CE (see ADR 0008);
  patterns/tokens are mirrored in project-owned primitives.
- Wayland video is CPU software-rendered into GPUI at up to 960 px longest
  side; X11 uses the same software path in the redesigned player so overlays
  paint above video.
- Screen-reader behavior is exercised through the GPUI accessibility tree and
  debug snapshots, not a live screen reader.
- No plugin marketplace catalog or per-plugin configuration exists in the
  backend; the Plugins page exposes installed-plugin state (including
  last-updated/installed dates, update source and a reliability breakdown),
  enable/remove and source-URL updates (manual per plugin or all, plus
  optional automatic updates from the saved URL).
- Windows/macOS packaging and WebTorrent production support remain future work.
