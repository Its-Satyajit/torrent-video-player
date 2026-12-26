# Design principles

Design decisions for the shell, every page and the player: direction,
technology, design tokens, typography, icons, navigation, screen targets,
responsive rules and known gaps. Components, interactions (including the
keyboard shortcut table) and accessibility have their own documents:

- [components.md](components.md)
- [interactions.md](interactions.md)
- [accessibility.md](accessibility.md)

<!-- migrated from docs/UI_DESIGN.md -->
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
  [`docs/decisions/0008-app-wide-design-system.md`](../decisions/0008-app-wide-design-system.md).
- Decision: mirror gpuicn's shadcn/Nova token hierarchy and component patterns
  in project-owned GPUI-CE primitives (`src/ui/components.rs`, player
  primitives in `src/ui/player/`) using gpui-icons. Do not upgrade or migrate
  dependencies for the redesign.

## Design tokens

Tokens live in [`src/ui/theme.rs`](../../src/ui/theme.rs) as a `Palette` with
separate light and dark values. The app follows the platform window appearance
(`AppView` observes `WindowAppearance`) and resolves role accessors at runtime,
so no page or component carries literal color values. Both palettes are covered
by WCAG contrast unit tests.

Palette roles: `bg`, `elevated`, `surface`, `surface_elevated`, `surface_hover`,
`accent`, `accent_hover`, `accent_active`, `accent_soft`, `focus`, `text`,
`text_muted`, `border`, `subtle_border`, `selected_bg`, `accent_tint`, `ink`,
`success_bg`/`success`, `danger_bg`/`danger_hover`/`danger_text`,
`warning_bg`/`warning`, `info`, `overlay`, `glass`/`glass_strong`, `scrim`,
`link`, placeholder tints and `player_*`.

| Role | Light | Dark |
|---|---|---|
| Canvas | `#F3F5F9` | `#0B0F16` |
| Canvas raised | `#EAEFF6` | `#101722` |
| Surface | `#FFFFFF` | `#141C28` |
| Surface raised / hover | `#FFFFFF` / `#E4EAF3` | `#1B2635` / `#243247` |
| Primary action | `#4759CC` | `#8297FF` |
| Action hover / active | `#3F50BE` / `#3646A8` | `#9BACFF` / `#6F83EA` |
| Text on primary action | `#FFFFFF` | `#0B0F16` |
| Link / accent text | `#4759CC` | `#9BACFF` |
| Main text | `#182235` | `#F3F6FB` |
| Muted text | `#48566D` | `#B8C3D4` |
| Control border (3:1) | `#788699` | `#667894` |
| Hairline border | `#E4E9F0` | `#263447` |
| Focus ring | `#405BCB` | `#A6B5FF` |
| Selected background | `#E9EDFF` | `#202B49` |
| Success / bg | `#16764F` / `#DCFCE7` | `#65D6A0` / `#123326` |
| Danger text / bg | `#B42332` / `#FEE2E2` | `#FF7D86` / `#3A1A21` |
| Warning / bg | `#96600B` / `#FEF3C7` | `#F1BD70` / `#3A2E16` |
| Info | `#245D9E` | `#7CB8FF` |
| Glass / glass strong | `#FFFFFF` at 82% / 93% | `#141E2D` at 82% / `#111926` at 92% |
| Scrim | `#121B2A` at 38% | `#000000` at 58% |

The control border keeps 3:1 against every surface (WCAG non-text contrast), so
it is stronger than the hairline used for dividers. The light accent is
`#4759CC` rather than a lighter blue so accent text clears 4.5:1 on every
surface.

Hairline dividers use `subtle_border`. Glass fills (`glass`, `glass_strong`)
back floating chrome; they ship as tinted translucency with a solid surface
behind them, never as a blur that depends on the compositor. Media overlays
(video, artwork scrims, the cinematic player chrome) use the fixed dark
`MEDIA_*` / `PLAYER_*` tokens in both appearances so light text stays legible
over arbitrary video and posters; the player canvas remains dark in light mode
by design, and a unit test pins that.

Scales beside the palette: `SPACE_1..SPACE_12` (4/8/12/16/24/32/48),
`TYPE_DISPLAY..TYPE_CAPTION` (32/28/20/16/15/14/13/12/11 px),
`RADIUS_XS/SM/MD/LG/XL` (4/6/10/14/18) and `MOTION_FAST_MS`/`MOTION_BASE_MS`
(140/180 ms).

Status colours are one-to-one with the state they describe and are never the
only cue: every state also carries its wording and an icon. Download states use
accent (downloading), accent outline (resolving metadata), neutral hairline
(queued), info (paused), warning (awaiting selection), danger (failed) and
success (completed); Discover inspection states use accent (queued/checking),
neutral (not checked), danger (no video/unavailable) and success (verified).

Contrast verified in sRGB for both palettes: primary text >= 7:1 on all
surfaces; muted/accent/status text >= 4.5:1 on all surfaces and on every tinted
status chip; primary-action ink, hover and active states >= 4.5:1; borders,
focus rings and selected accents >= 3:1.

## Typography and spacing

- **Geist** for headings, body, buttons, labels and navigation; **Geist Mono**
  for speeds, sizes, times, hashes and technical statistics. Bundled under
  `assets/fonts/` (SIL OFL, `assets/fonts/OFL.txt`) and registered at startup.
- Hierarchy: page titles 28-34 px semibold; section headings 18-22 px; card
  titles 14-16 px medium/semibold; body/supporting 13-14 px; metadata 11-12 px.
- Spacing: page content uses the shared `layout` tokens
  (`CONTENT_PADDING_X` 32 px, `CONTENT_PADDING_Y` 28 px,
  `CONTENT_PADDING_COMPACT` 16 px, `SECTION_GAP` 24 px) so every screen starts
  its content on the same grid and the left edge does not shift between pages;
  `layout::responsive_columns` derives grid fits from the same gutter. Row gaps
  8-16 px, control heights 34-40 px; radii 6/10/14/18 px.
- Use grouping, whitespace, typography and subtle separators - not a card
  around every item.

## Icons

`src/ui/widgets.rs::icon(LucideIcon)` renders embedded Lucide SVGs through
`src/assets.rs`. Consistent sizes: 14-16 px inline/nav, 16-18 px buttons, 20-24
px empty states/hero placeholders. Icon-only buttons always carry `aria_label`,
a hover tooltip and a visible focus ring. The component registry
(`src/ui/component_registry.rs`) is the source of truth for stable
debug/accessibility IDs.

### Brand mark and app icon

The brand mark (`assets/icons/app-mark.svg`) is a two-piece play triangle in
`currentColor` - the shell paints it in `theme::ink()` on a `theme::accent()`
tile (see `src/ui/shell.rs`). It is the only place the brand glyph is used in
the UI; the full logo is reserved for README and marketing.

The app icon (`assets/icons/app-icon.svg` / `app-icon-dark.svg`) is the
three-piece version: the top piece is drawn at reduced opacity to read as the
chunk still streaming in. The dark variant uses the dark-palette accent
(#8297FF) on the dark surface (#1B2635) with a subtle hairline edge so it
keeps an outline on dark desktops. Both are generated into `assets/icons/hicolor/`
at 16/24/32/48/64/128/256/512 px plus a scalable SVG, and into the Windows
`.ico` (16-256 px PNG entries).

Regenerate the hicolor set and `.ico` files after editing any master SVG:
`scripts/gen-icons.sh`. The packaging scripts (`scripts/package-linux.sh`,
`scripts/package-windows.ps1`) pick up the generated files automatically.

### Logo

`assets/icons/logo-light.svg` and `logo-dark.svg` are the two-tone brand:
the app icon tile plus the "Swarmio" wordmark in the palette's main text
colour, with the tagline in muted text. The README picks between them via
`prefers-color-scheme`. They are not used in the app UI - only in README and
marketing materials.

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
  the same order; brand shortens to `Swarmio`.
- Content spans the full window width with the shared 32 px gutters (16 px
  compact) below the top bar; the Player uses the full window and has no global
  top bar.
- Appearance is a single persisted preference (`system`, `dark`, `light`,
  default `system`) owned by `AppView::set_theme_preference`. Two controls drive
  it: the `topnav.theme` Sun/Moon toggle (flips straight to the opposite
  explicit theme) and the Settings **Appearance** section
  (`settings.theme.system` / `.dark` / `.light`), which also offers System and
  hands the window appearance back to the platform so System keeps observing
  the desktop. Changing the theme never resets navigation, playback, filters or
  scroll positions.

## Screens (target state)

| Screen | Composition |
|---|---|
| Home | Welcome header with a persistent `Open local video...` action once content exists; cinematic Continue Watching hero (or guided empty state leading with local video and without artwork using a wide banner backdrop with a quiet watermark, never a centred poster monogram) with a darkened `CONTINUE WATCHING` badge, cleaned titles with the raw filename as a secondary line and human-readable `Last played 14 Nov 2023` dates; In your library shelf with posters/placeholders; Recently watched shelf/activity; compact Active Downloads summary with Open Downloads; all actions keyboard accessible. The Add Video dialog leads with a primary `Open local video...` action and local-first copy, then an `Or add a torrent` section with the magnet/.torrent/URL input, Paste, Add, and a `Torrent downloads go to …` destination line (`add_video.download_dir`). |
| Discover | Header + subtitle, large search with `Ctrl K`, underline category tabs, collapsed advanced filter drawer (including `Video torrents only`, which hides results without video, unavailable metadata and results not checked yet; minimum seeders defaults to 10+; 90+ sources use a searchable bounded source picker `search.source_filter_input` / `search.engine.list`), concise single-row result list (small thumbnail, title with inline state (`Verified` with check icon) / duplicate badges, a description line with year/quality/source and fixed right-aligned monospace columns for size, seeders and leechers so the numbers line up row to row, compact details/source-page icons and Play now / Add to library actions), one compact status strip combining the short summary, failed-sources chip (names and app-log note in tooltip/accessible label) and info-icon action hint, enabled-source count, a compact `Show 20 more` status-strip action (full count in tooltip/accessible label) that reveals and checks the next page, honest not-checked states, compact skeleton rows/empty/error states. |
| Library | "Library" header/subtitle, search field, media category tabs (All, Movies, TV Shows, Anime, Other), separate Source filter (All sources, Torrents, Local files), sort control and grid/list toggle; poster cards or rows with year/quality/type/status where the footer is one row - the labelled primary action (Play / Re-download / Episodes) plus quiet icon actions for Details, Pause, Resume and Remove, with a warning boundary on an item whose source is gone; each item shown once with represented torrents' raw rows behind a collapsed Raw torrents disclosure and a single first-run empty state. |
| Downloads | Header + Add Video; status tabs All/Downloading/Queued/Completed/Paused/Failed (Queued matches only Queued rows); download slot status (`Max N at once` / `K of N slots used`); active transfers prioritized with title, progress, speeds, size, seeds/peers, ETA/state and primary pause/resume/play; each status has its own chip (fill, boundary, icon and wording) and the speed/peers/ETA cells plus the action column have fixed widths so progress bars and numbers line up regardless of which buttons a state has; cleaner completed rows; `More`/`Hide options` disclosure with a chevron containing queue priority with a plain-language explanation, a collapsed `Technical details` disclosure for raw engine stats (state, downloaded, peers, priority), remove, remove + delete; density toggle; per-filter empty states. |
| Plugins | Header whose subtitle says plugins supply results for Discover, **Reload plugins** and **Check for updates** with distinguishing tooltips, trust warning preserved; install from URL/file with a scrolling trust confirmation list; a 3-step setup hint when empty; search + All/Enabled/Disabled filters + sort (Name/Updated/Reliability); installed plugins as a compact single-column list (not cards) with name, engine, metadata, categories, status, source, updated/installed dates, a compact reliability summary with a Details toggle for the breakdown, enable/disable/update/reset/remove (remove and reset confirmed); honest state (no invented marketplace availability or configuration). |
| Settings | "Settings" header/subtitle + Save changes/dirty indicator; search field; category tabs (All plus Appearance, Playback, Downloads, Network, Search, Content & Subtitles, Services, Backup & Restore, About); the Appearance section offers System / Dark / Light theme chips that apply at once and persist through `AppSettings.theme`; grouped rows with switches/inputs/chips; Backup & Restore includes `Clear library…` (`settings.clear_library`) which asks for confirmation and clears all media items, history and torrents from Home and Library while keeping downloaded files on disk; all existing settings and persistence preserved. |
| History | "History" header, "Watch history" list with cleaned titles, secondary filenames, human-readable last-played dates, progress, Continue/Remove/Clear and library link. |
| Torrent details / media details | Torrent details has a Back to Downloads action (Downloads stays active in navigation), plain selection summary, a resolving card whose copy explains both single-video auto-start and multi-video selection and offers a visible Cancel action, file/folder checkboxes, a marked Play target, and clear Play now / Download selected / Play this actions with explanatory hints and tooltips. Media details keeps existing metadata, playback/download actions and management dialogs. |
| Player | Cinematic shell per an internal note: video canvas, top/bottom overlays, Subtitles/Audio/Speed/Settings/More menus, Diagnostics, a top-bar `?` Keyboard shortcuts sheet (also bound to `?`) listing every player shortcut, shortcut hints in control tooltips and More menu trailing labels, labelled network stats (`Peers`, `Down`, `Up`), auto-hide, keyboard/focus. |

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
