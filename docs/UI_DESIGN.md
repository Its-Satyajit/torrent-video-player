# UI design — Torrent Video Player

Status as of 2026-12-18 — application-wide redesign in progress. This document
is the single design reference for the shell, every page and the video player.
Implementation tickets live in `.scratch/app-wide-redesign/` and
`.scratch/player-redesign/`; the earlier brief and audit remain in
[`UX_REDESIGN.md`](UX_REDESIGN.md).

## Direction

A native desktop media application: cinematic and content-first, dark-first,
restrained purple accent, clear typographic hierarchy, generous whitespace,
subtle separators and elevation, and a compact horizontal top navigation bar.
No permanent sidebar. Each page has its own composition:

- **Home** feels welcoming: hero, Continue Watching, Recently Added, Recent
  Activity and a compact Active Downloads summary.
- **Discover** feels exploratory: large search, compact underline categories,
  collapsed advanced filters and cinematic result cards.
- **Library** feels personal: a poster collection with search, category tabs,
  sort, grid/list view and context actions.
- **Downloads** feels powerful but uncomplicated: status tabs, prominent
  active progress, cleaner completed rows and tucked-away advanced actions.
- **Plugins** feels like an extension marketplace: search/filter tabs, plugin
  entries and the existing install/trust/enable/remove lifecycle.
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

Tokens live in [`src/ui/theme.rs`](../src/ui/theme.rs) and are covered by WCAG
contrast unit tests.

| Token | Hex | Use |
|---|---|---|
| `BG` | `#0B0B0F` | Application background |
| `ELEVATED` | `#111116` | Elevated background, input wells |
| `SURFACE` | `#18181F` | Cards, panels, popovers |
| `SURFACE_ELEVATED` | `#202029` | Hover/raised rows and menus |
| `ACCENT` | `#8B5CF6` | Primary actions, active nav, progress fill |
| `ACCENT_HOVER` / `ACCENT_ACTIVE` | `#9D74F8` / `#7C4DE8` | Accent interaction states |
| `ACCENT_SOFT` | `#A78BFA` | Secondary accent, focus/hover highlights |
| `TEXT` | `#F5F5F7` | Primary text |
| `TEXT_MUTED` | `#92929F` | Secondary/supporting text |
| `SUBTLE_BORDER` | `rgba(255,255,255,0.08)` | Hairline borders/dividers |
| `BORDER` | `#26262F` | Stronger borders and input outlines |
| `SELECTED_BG` | `#241C3A` | Selected nav/tab/row tint |
| `FOCUS` | `#A78BFA` | Visible keyboard focus ring |
| `SUCCESS_BG` / `SUCCESS` | `#143326` / `#6EE7B7` | Enabled/success states |
| `DANGER_BG` / `DANGER_HOVER` / `DANGER_TEXT` | `#3A1A21` / `#4D222C` / `#FCA5A5` | Destructive/error states |
| `WARNING_BG` / `WARNING` | `#3A2E16` / `#FCD34D` | Warnings |
| `INK` | `#0B0B0F` | Text/icons on accent fills |

Player tokens (`PLAYER_*`) use `#08080C` canvas, `#111116` elevated,
`#191920` surface, `#F5F5F7` primary, `#92929F` secondary, `#8B5CF6` accent,
`#44444E` progress track, `#A78BFA` progress fill and focus ring.

Contrast verified (sRGB): `TEXT` on `BG`/`SURFACE` >= 7.0 (AAA); `TEXT_MUTED`
on `BG`/`SURFACE` >= 4.5 (AA); `INK` on `ACCENT` >= 4.5 (AA).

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
px empty states/hero placeholders. Icon-only buttons always carry `aria_label`
and a visible focus ring. The component registry (`src/ui/component_registry.rs`)
is the source of truth for stable debug/accessibility IDs.

## Shell and navigation

- Compact horizontal top bar (`topnav`, 56 px) spanning the window, subtly
  elevated background with a hairline bottom border; not visually dominant.
- Left: brand mark/name. Center: Home, Discover, Library, Downloads, Plugins,
  Settings with Lucide icons. Right: primary **Add Video**, Search and profile
  actions. Profile menu exposes History, Search plugins and Settings plus the
  app version.
- The Search action is a shortcut, not a destination: it opens Discover with
  the query field focused (the same behaviour as `Ctrl K`), so it never
  competes with the Discover nav link for a selected state.
- Active route: accent text/icon plus restrained selected pill and
  `aria_toggled`. Exactly one destination is selected at a time (History is the
  only page that lights up Home, because it is reached from Home). Hover uses
  `SURFACE`; keyboard focus uses a visible focus ring.
- Responsive: below 720 px the center links move into a compact menu
  (`topnav.menu` / `topnav.menu_panel`) with all destinations; brand shortens
  to `TVP`.
- Content is centered at `MAX_CONTENT_WIDTH` (1400 px) below the top bar; the
  Player uses the full window and has no global top bar.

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
| Home | Welcome header; cinematic Continue Watching hero (or guided empty state; without artwork the hero uses a wide banner backdrop with a quiet watermark, never a centred poster monogram); Recently Added shelf with posters/placeholders; Recurrent watched shelf/activity; compact Active Downloads summary with Open Downloads; all actions keyboard accessible. |
| Discover | Header + subtitle, large search with `Ctrl K`, underline category tabs, collapsed advanced filter drawer, cinematic 16:9 result cards (poster or monogram placeholder, title/year/quality/size/seeds/source), skeleton/empty/error states. |
| Library | "Your Library" header/subtitle, search field, category tabs (All + supported types + Torrents/Local), sort control and grid/list toggle; poster cards or rows with year/quality/type/status, visible Play/Details actions; preserved media, torrent and local sections. |
| Downloads | Header + Add Video; status tabs All/Downloading/Queued/Completed/Paused/Failed; active transfers prioritized with title, progress, speeds, size, seeds/peers, ETA/state and primary pause/resume/play; cleaner completed rows; advanced actions in a disclosure (priority, remove, remove + delete); density toggle; per-filter empty states. |
| Plugins | Marketplace-style header; trust warning preserved; install from URL/file with confirmation; search + All/Enabled/Disabled filters; plugin cards with name, engine, description/metadata, categories, status, source, enable/disable/remove; honest state (no invented marketplace availability or configuration). |
| Settings | "Settings" header/subtitle + Save changes/dirty indicator; search field; category tabs (All plus Playback, Downloads, Network, Search, Content & Subtitles, About); grouped rows with switches/inputs/chips; all existing settings and persistence preserved. |
| History | Existing history list with progress, Continue/Remove/Clear and library link. |
| Torrent details / media details | Existing real metadata, file selection, playback/download actions and media management dialogs, restyled with shared components. |
| Player | Cinematic shell per `.scratch/player-redesign/spec.md`: video canvas, top/bottom overlays, Subtitles/Audio/Speed/Settings/More menus, Diagnostics, auto-hide, keyboard/focus. |

## Scroll containers and responsive layout

- Every screen root has exactly one vertical scroll container built with
  `.overflow_y_scroll().restrict_scroll_to_axis()`, wrapping a non-shrinking
  content column (`w_full().flex_shrink_0()`). Page content stacks naturally
  and never shrinks inside the scroll viewport.
- Horizontally wrapping shelves (Home continue/recently watched/recently
  added, Library and Plugins card grids, Discover results) use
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
- No plugin update/available marketplace catalog or per-plugin configuration
  exists in the backend; the Plugins page only exposes real installed-plugin
  state and actions.
- Windows/macOS packaging and WebTorrent production support remain future work.
