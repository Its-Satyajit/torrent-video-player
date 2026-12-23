# Product UX redesign — premium streaming experience (historical)

> Historical record of the 2026-12-18 redesign: the brief, the audit that
> preceded it, the slice plan and its verification. The design it produced is
> specified in [`../design/principles.md`](../design/principles.md) and the
> sibling `design/` documents; the current behaviour is in
> [`../getting-started/first-run.md`](../getting-started/first-run.md).

Status as of 2026-12-18. This document holds the redesign brief, the UX audit,
the design-system rules and the slice plan. Implementation tickets live in
`.scratch/ux-redesign/`.

> Top navigation follow-up (2026-12-18): the left sidebar was removed and
> replaced by a responsive horizontal top navigation bar with centered content,
> horizontal Home shelves and responsive Library grids; see
> `.scratch/nav-redesign/spec.md` and `docs/UI_DESIGN.md`.
>
> Discover redesign follow-up (2026-12-18): the Discover screen was rebuilt as
> a cinematic streaming discovery page with Geist typography, gpui-icons
> Lucide icons, a large search field, underline category tabs, a collapsed
> advanced filter drawer and a responsive 16:9 result card grid; see
> `.scratch/discover-redesign/spec.md` and `docs/UI_DESIGN.md`.

## Brief

Redesign the Rust + GPUI desktop torrent-streaming application into a polished,
intuitive, content-first streaming experience (Netflix / Crunchyroll as
interaction and visual-quality references, not assets to copy).

- The application is already technically functional; this work is UX,
  information architecture, interaction design, usability and visual
  consistency. Working backend functionality is not rewritten for the UI.
- Content-first, dark and cinematic, understandable without documentation,
  minimal steps for common actions, responsive to window resizing, consistent
  navigation/spacing/typography/interaction.
- Never invent functionality or pretend unfinished functionality exists. Never
  simulate successful playback. Never populate the UI with fake movies or
  fabricated metadata.

## 1. UX audit (2026-12-18)

### Current user journeys (before redesign)

| Journey | Steps today |
|---|---|
| Launch → watch a torrent video | Launch → Home shows an "Add torrent" card first, then local-file card, then a download-directory row, then active downloads, completed downloads and recently played → paste magnet → app jumps to Torrent Details ("Resolving metadata…") → wait → pick a file with a Select button → click Start (or Play) → Player screen. Settings such as the download directory sit on Home. |
| Launch → resume | Launch → Home → scroll past add/open/download-dir/active/completed cards → "Recently played" → Continue (or sidebar → History → Continue). |
| Add a local video | Home → "Open local video" card → Open File dialog or type a path → Open Local. |
| Multiple-video torrent | Torrent Details lists every file (folders, videos, junk) with Select/Deselect, badges, progress, stats, info hash and action buttons. Users must understand torrent file selection before watching. |
| Manage downloads | Sidebar → Downloads → per-torrent card with technical stats row (bytes, speed, peers), Details/Play/Pause/Resume/Prioritize/Remove/Delete-files. "Prioritize" toggles queue priority. |
| Change settings | Sidebar → Settings → grouped sections (General/Downloads/Network/Playback/About) → Save Settings. Some settings also live on Home (download directory). |

### UX friction points found

1. **Home is settings-first, not content-first.** The two largest cards on Home
   are an Add-torrent form and an Open-local-file form; the user's actual
   content (resume, downloads, library) is below the fold. The download
   directory control also duplicates Settings.
2. **No global Add Video entry point.** Adding is only possible from Home, and
   drag-and-drop is the only shortcut. Sidebar has no primary action.
3. **Too many steps to playback.** A single-video torrent requires
   resolve → select file → start → play (3–4 clicks) even when the torrent has
   exactly one obvious video. A technical file list is shown before playback.
4. **Torrent Details exposes engine internals by default.** Info hash, total
   size, file sizes, status badges, SELECTED/PRIMARY badges and peer stats are
   mixed with the primary "Play" action.
5. **Duplicate destinations.** Home duplicates Recently played and the
   downloads list; History is a separate sidebar destination with the same
   "Continue" list; Library and Downloads duplicate Play/Pause/Resume actions.
   Primary navigation has five destinations plus Settings, with History rarely
   needed as a top-level destination.
6. **Player controls are thin and technical.** No playback speed, no audio
   track or subtitle selection even though libmpv supports them; buffering text
   says "waiting for torrent pieces…" (engine internals) instead of a simple
   buffering state; the status line shows raw volume percent.
7. **Technical controls exposed to ordinary users.** "Prioritize" (queue
   priority), "Delete files" next to "Remove", peer counts, piece stats and
   info hash are surfaced as first-class UI. There is no "Technical details"
   drawer for users who want them.
8. **Notifications are a full-width banner** that shifts the whole layout and
   needs dismissing; no toast/auto-dismiss layer.
9. **Empty states are plain sentences** ("No torrents yet.") without a guiding
   action.
10. **Un-discoverable features.** Drag-and-drop input works but nothing tells
    the user; "Resume playback position" exists only in Settings; "Open File…"
    and manual path entry are two equal-weight controls.

### Proposed simplified journeys (after redesign)

| Journey | Steps after redesign |
|---|---|
| Launch → resume | Launch → Home shows a Continue Watching hero (title, thumbnail, progress, Resume button) → one click resumes. Recently Watched row below for other entries. |
| Add → watch (single video) | Click **Add Video** (always visible in the shell) → paste link / drop file / choose `.torrent` → metadata resolves in the background → the only video file is auto-selected, download starts and playback opens automatically. |
| Add → watch (multiple videos) | Add Video → resolve → simplified selection screen lists only the videos with poster rows and a Play button per video; "Download all videos" available. |
| Add a local video | Add Video → Open video file…, or drop it on the window. |
| Resume another video | Home → Recently Watched → Continue, or "See all" → History screen. |
| Manage downloads | Downloads (Activity) → per-torrent card with progress, speeds, pause/resume/play; priority and delete-files live behind the row's advanced actions. |
| Technical info | Player → "Info" toggle opens a technical panel (peers, pieces, stats, source). Hidden by default. |

### Existing features that must be preserved

- Magnet link / `.torrent` path / HTTP(S) `.torrent` URL input, local file open,
  drag-and-drop `.torrent`/video drop with overlay.
- Torrent metadata resolution, multi-file selection, engine `only_files`,
  single-video and multi-video download, queue concurrency, pause/resume/retry,
  remove keep/delete files, torrent priority.
- Streaming playback before completion, seeking into undownloaded ranges,
  buffering state, subtitles/audio tracks via libmpv, volume/mute, fullscreen,
  keyboard shortcuts, auto-hiding controls, X11 native child surface and Wayland
  software frames.
- SQLite persistence of torrents, file selections, playback history/position,
  settings, volume, and startup restore/resume.
- Debug bridge stable IDs, accessibility roles/labels, component registry,
  snapshots and scripted UI tests (IDs may move with the redesign, and are
  updated in the same change with `docs/DEBUG_BRIDGE.md`).

### Screens and components requiring redesign

| Screen / component | Redesign |
|---|---|
| Shell / sidebar (`shell.rs`) | Brand + prominent **Add Video** primary button; primary nav Home, Library, Downloads; Settings anchored bottom; History reachable from Home's Recently Watched "See all"; remove duplicate destinations from nav. |
| Add Video (`app.rs` dialog) | Global overlay dialog: link/path input, Add button, Open video file…, Open .torrent file…, drop hint; closes on success; background resolve with progress state. |
| Home (`home.rs`) | Continue Watching hero, Downloading / Preparing row, Recently Watched row, Your Library preview; guided empty state for new users; no add forms or settings rows. |
| Torrent Details (`torrent_details.rs`) | "Select videos" screen for multi-video torrents: video rows with Play, playable primary action, non-video files collapsed, technical details behind a toggle. |
| Downloads (`downloads.rs`) | Activity list with clean rows, progress, primary Play/Pause/Resume; priority and delete-files behind an "Advanced" disclosure; technical stats secondary. |
| Library (`library.rs`) | Keep filter/sort chips and poster grid, restyle cards with the shared design tokens. |
| History (`history.rs`) | Same Continue list, restyled as a "Recently watched" full list reached from Home. |
| Player (`player.rs`) | Video-first controls: seek bar, play/pause, ±10s, volume, fullscreen, playback speed, audio track and subtitle pickers (libmpv properties), clean buffering indicator, optional Info panel with torrent/peer details. |
| Settings (`settings.rs`) | Regrouped by intent: Playback, Streaming, Downloads, Network, About/Advanced; download directory lives here only. |
| Design system (`theme.rs`, `widgets.rs`) | Tokens for surfaces, borders, radii, spacing, states; shared components: buttons (primary/secondary/ghost/danger), section headers, cards, media cards, progress bars, empty state, toast, dialog, settings row, chips. |

### Backend capability check (no engine rewrite)

- Playback speed: libmpv `speed` property through the existing
  `Mpv::set_property_double`.
- Audio tracks / subtitles: libmpv `aid`/`sid` properties and the `track-list`
  JSON property through existing `set_property_string` / `get_property_string`.
- Buffering/statistics: existing `paused_for_cache`, `is_seeking`, download
  stats and peer counts already polled by `AppCoordinator`.
- No new crates, no web frontend, no engine change.

## 2. Design system

Tokens (extending `src/ui/theme.rs`, contrast-tested):

- Surfaces: `BG`, `SIDEBAR`, `SURFACE`, `ELEVATED`, `OVERLAY` (dialog scrim).
- Text: `TEXT`, `TEXT_MUTED`, `INK`.
- Accent: `ACCENT`, `ACCENT_HOVER`, `ACCENT_ACTIVE`, `SELECTED_BG`.
- Semantic: `SUCCESS_BG`/`SUCCESS`, `DANGER_BG`/`DANGER_HOVER`/`DANGER_TEXT`,
  `WARNING_BG`/`WARNING`.
- Radius scale: `RADIUS_SM` 6, `RADIUS_MD` 10, `RADIUS_LG` 14, `RADIUS_XL` 18.
- Spacing scale: 4/8/12/16/24/32.
- Components (`src/ui/widgets.rs`): `button` (secondary), `primary_button`,
  `ghost_button`, `danger_button`, `icon_button`, `card`, `media_card`,
  `progress_bar`, `accessible_progress_bar`, `chip`, `empty_state`,
  `section_header`, `settings_section`, `dialog`, `toast`.

## 3. Slice plan

1. **Shell and navigation** — sidebar redesign, Add Video primary action, nav
   dedupe (README/DEBUG_BRIDGE updated).
2. **Home and library presentation** — hero, shelves, empty states, restyled
   cards.
3. **Add Video workflow** — global dialog, file pickers, background resolve,
   auto-select + auto-play for a single obvious video.
4. **File selection and playback handoff** — Select Videos screen, collapsed
   non-video files, technical details toggle.
5. **Player controls and buffering feedback** — speed, audio/subtitle pickers,
   clean buffering indicator, optional Info panel.
6. **Settings information architecture** — intent-based groups, download
   directory only in Settings, technical options under Advanced.
7. **Empty, loading, error and recovery states** — guided empty states, loading
   indicators, toast notifications, error recovery actions.
8. **Visual polish and consistency** — apply tokens and shared components
   across every screen, verify at multiple window sizes.

Each slice: build, run tests, exercise the journey, inspect screenshots, fix
regressions before continuing.

## 4. Platform: native Wayland first (2026-12-18)

The redesign targets current Linux desktops, so the window now opens on native
Wayland and only falls back to X11 ([ADR 0006](../adr/0006-windowing-wayland-first.md)).
`src/main.rs::windowing_preference` allows both backends
(`WindowingModes::WAYLAND | X11`) so gpui picks Wayland when `WAYLAND_DISPLAY`
is set and X11 otherwise; `TVP_WINDOWING=wayland|x11` (or
`TVP_FORCE_WAYLAND`/`TVP_FORCE_X11`) forces one.

Because the Wayland path renders libmpv frames into GPUI rather than into a
native child window, the player can draw state overlays on the video there:
*Opening video…*, *Buffering…*, *Seeking…* and *Playback finished*. On X11 the
mpv child surface covers the video area, so those states stay in the control
panel, which is always visible while not playing. The software frame path was
also simplified (per-row block copy + one alpha pass instead of a per-pixel
conversion loop).

## 5. Second pass: findings and fixes (2026-12-18)

Screens reviewed live at 880×620, 1400×900 and 1680×1000 under both backends.

| Finding | Fix |
|---|---|
| Escape did not close the Add Video dialog, so the modal trapped the window | `escape` → close, `enter` → add, via a `Dialog` key context; the tip line documents both |
| Playback at end of media did nothing: Space and **Play** cleared the pause flag while the engine stayed at EOF | mpv now keeps the file open at EOF (`keep-open=yes`), so the last frame stays on screen and replay seeks to 0 and plays; the button reads **Replay** |
| Buffering, opening, seeking and end-of-media were only visible as small panel text (nothing over the video on Wayland) | Centred overlay on the software-render path; panel status unchanged for X11 |
| The player showed a full filesystem path as the title | Local playback shows the file name; the full path stays in the Info panel |
| Volume had no level read-out outside the Info panel, and `Mute`/`Vol-`/`Vol+` read as three unrelated buttons | Volume group reads `-5 · 100% · +5 · Mute/Unmute` with a fixed-width level |
| Settings toggles repeated the row label (`Restore playback position: On`) and the two limit fields had different placeholders | Toggles show `On`/`Off` (full label kept for assistive tech); both limit fields use `Unlimited` |
| Nothing said whether Settings edits were pending | **Unsaved changes** appears next to **Save changes** when the draft differs from the saved settings |
| Downloads empty state was pinned under the header with its body text left-aligned inside centred content | Empty state is centred in the list area and its body text is centred |
| The Continue Watching **Resume** button stretched across the whole hero at large widths | Button keeps its natural width |
| `Close` in the Add Video dialog looked like plain text | Close is a normal secondary button |

Deliberate simplifications (not bugs):

- No separate "Recently added" shelf: *Your Library* is already ordered by when
  items were added, so a fourth shelf would repeat it.
- Card rows use a fixed 236 px card width with wrapping, as streaming services
  do; they do not stretch to fill very wide windows.

## 6. Verification (2026-12-18)

- `cargo build`, `cargo clippy --all-targets`, `cargo fmt --check`: clean.
- `cargo test`: 14 suites, 117 tests, all passing — including a new
  `single_video_torrent_auto_selects_and_starts_playback` (resolve → auto-select
  → playback with no selection screen) and
  `overlay_only_covers_transient_and_end_states`.
- Live Wayland run (KDE/KWin, mpv 0.42): `platform selected windowing
  backend=wayland`, software renderer active, local playback reached `Playing`
  with the position advancing, and every screen was inspected from real window
  screenshots.
- Live X11 run (`TVP_WINDOWING=x11`): `backend=x11`, mpv `wid` embedding, all
  screens and the Add Video dialog inspected at 880×620, 1400×900 and
  1680×1000.
- Journeys exercised through the debug bridge: open Add Video → Escape closes →
  navigate Home/Library/Downloads/Settings → Add Video reopen → close, player
  pause/play, Info panel toggle, end of media → Replay (`Ended` → `Playing`
  from the start), fullscreen toggle.
- The finished-state overlay was verified by pixel analysis of a fullscreen
  Wayland capture: its label pixels are centred at x=959 against a 960 px
  centre, inside the video area.
- Screen-grid geometry was checked from the accessibility tree (all four
  library cards report identical bounds), which also disproved a suspected
  card-title/thumbnail overlap seen in screenshots of the colour-bar test
  videos.

Known limitations:

- On X11 the video area is an mpv child window, so GPUI cannot overlay it; the
  same information lives in the control panel.
- Wayland playback is CPU-rendered and capped at 960 px on the long side.
- `get_screenshot` in the debug bridge needs `XGetImage`; some compositors
  (and native Wayland) refuse it, so window screenshots there come from the
  desktop's screenshot tool.

## 7. Screenshots

Final-state captures live in `.scratch/ux-redesign/live/` (superseded
iterations were removed):

| File | Screen |
|---|---|
| `empty-home.png` | First-run Home with nothing added (1100x760, empty data dir) |
| `v7-02-home-small.png`, `v7-01-home-large.png` | Home with content at 900x640 and 1680x1000 |
| `v4-03-add-video-wayland.png` | Add Video dialog over Home |
| `v4-04-library-wayland.png` | Library: filter/sort chips and card grid |
| `v5-03-downloads-empty.png` | Downloads empty state, centred |
| `v5-04-settings.png` | Settings: Playback / Downloads / Network / About |
| `v5-01-player-paused.png`, `v5-02-player-info.png` | Player controls and the technical Info panel |
| `v8-03-player-finished-fullscreen-wayland.png` | End of playback with the centred "Playback finished" overlay (Wayland software render, fullscreen) |

## Phase 2 — application-wide premium redesign (2026-12-18, in progress)

The follow-up brief expands the redesign to the whole application: shell,
Home, Discover audit, Library, Downloads, Plugins, Settings and the cinematic
player. The compatibility audit (GPUI-CE 0.3.0 vs gpuicn's gpui-kit target),
design tokens, component plan and page briefs are recorded in
[`UI_DESIGN.md`](../UI_DESIGN.md), [`adr/0008-app-wide-design-system.md`](../adr/0008-app-wide-design-system.md),
`.scratch/app-wide-redesign/spec.md` and
`.scratch/player-redesign/spec.md`. All work preserves the existing backend,
persistence, plugin runner, playback engine and real-data contracts.
