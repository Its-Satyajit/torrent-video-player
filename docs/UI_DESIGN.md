# UI design — Torrent Video Player

Status as of 2026-12-17. This document records the visual direction, design
tokens, bundled assets, implemented GPUI shell, and the remaining UI gaps.
It is being superseded screen by screen by the premium streaming redesign in
[`UX_REDESIGN.md`](UX_REDESIGN.md) (audit, design system, slice plan).

## Direction

A native desktop media application: dark charcoal foundation, soft indigo
accent, clear typographic hierarchy, restrained cards and borders, and a
permanent left sidebar. The interface prioritises the video and download state
over technical dashboards.

> Superseded screen-by-screen by the premium streaming redesign in
> [`UX_REDESIGN.md`](UX_REDESIGN.md), which also added the Discover/Search
> screen, media library, player subtitle controls, media details dialogs and
> the **Add Video** dialog. The gaps tracked below are kept current with the
> code.

## Design tokens

Tokens live in [`src/ui/theme.rs`](../src/ui/theme.rs) and are covered by a WCAG
contrast unit test.

| Token | Hex | Use |
|---|---|---|
| `BG` | `#101319` | Application background and inset rows |
| `SIDEBAR` | `#171C25` | Permanent navigation sidebar |
| `SURFACE` | `#1D2430` | Cards and content panels |
| `ELEVATED` | `#293343` | Buttons, badges, progress tracks |
| `ACCENT` | `#8998FF` | Primary actions, progress fill, active nav |
| `ACCENT_HOVER` | `#A3AEFF` | Primary button hover |
| `ACCENT_ACTIVE` | `#7484E8` | Primary button active |
| `TEXT` | `#E7EBF3` | Primary text |
| `TEXT_MUTED` | `#A0A8B7` | Secondary labels and statistics |
| `BORDER` | `#2A3342` | Subtle borders and input outlines |
| `SELECTED_BG` | `#24304A` | Selected sidebar item / neutral notification |
| `SUCCESS_BG` / `SUCCESS` | `#1F3D33` / `#6EE7B7` | Enabled toggles and success badges |
| `DANGER_BG` / `DANGER_HOVER` / `DANGER_TEXT` | `#5B1F24` / `#743038` / `#FCA5A5` | Destructive actions and errors |
| `INK` | `#0B0E14` | Text on accent fills |

Verified contrast ratios (sRGB relative luminance):

- `TEXT` on `BG` / `SIDEBAR` / `SURFACE`: 15.56 / 14.30 / 13.05 (>= 7.0, AAA)
- `TEXT_MUTED` on `BG` / `SIDEBAR` / `SURFACE`: 7.77 / 7.14 / 6.52 (>= 4.5, AA)
- `INK` on `ACCENT`: 7.08 (>= 4.5, AA)

## Typography

- **Inter** — headings, body, buttons, labels, navigation.
- **IBM Plex Mono** — download speeds, file sizes, times, info hashes, and
  technical statistics.

Bundled locally under [`assets/fonts/`](../assets/fonts/) and registered at
startup with `cx.text_system().add_fonts(...)`:

- Inter Regular, Medium, SemiBold (`OFL-Inter.txt`)
- IBM Plex Mono Regular, Medium, SemiBold (`OFL-IBMPlexMono.txt`)

The root GPUI element sets `font_family("Inter")`; numeric/technical lines set
`font_family("IBM Plex Mono")`. If font registration fails the app logs a
warning and falls back to platform fonts.

## Icons

Outline SVG icons from Lucide are bundled under
[`assets/icons/`](../assets/icons/) with the Lucide ISC licence
(`assets/icons/LICENSE`) and embedded through
[`src/assets.rs`](../src/assets.rs):

- `house.svg` (Home)
- `library.svg` (Library)
- `download.svg` (Downloads)
- `clock.svg` saved as `history.svg` (History)
- `settings.svg` (Settings)
- `play.svg` (brand mark)

No icon-font dependency is used; GPUI renders the SVGs through its asset source.

## Layout and navigation

- Permanent left sidebar, 216 px wide, with brand block, primary navigation
  (Home, Library, Downloads, History), a flexible spacer, Settings anchored at
  the bottom, and the version label.
- Selected item uses `SELECTED_BG`, an indigo leading border, accent text, and
  a medium font weight. Unselected items have hover feedback.
- Main content fills the remaining width with independent vertical scrolling.
- The sidebar remains available on every screen except while the Player is in
  fullscreen.
- Player controls auto-hide after 3 s of inactivity while Playing and stay
  visible in every non-Playing state. Activity comes from GPUI mouse events
  (window chrome and Wayland UI) plus `XQueryPointer` polling of the native X11
  video child window; without an X11 child (Wayland) the X11 poll is skipped
  and GPUI events drive visibility. Hidden controls collapse so the video
  surface expands, and reappear on pointer/keyboard activity.
- Notifications appear above the content area inside the main column.
- Shared layout constants live in `src/ui/layout.rs`: sidebar 216 px,
  notification banner 44 px, player controls panel base 116 px plus rows for
  audio/subtitle chips, subtitle files, subtitle timing and the optional Info
  panel (`player_panel_height`). The embedded X11 video child window is
  positioned from the same function so the sidebar and player controls are
  never covered; fullscreen removes the sidebar but keeps the controls panel
  visible below the video surface.

## Screens

| Screen | Implemented state | Remaining design work |
|---|---|---|
| Home | Continue Watching hero, downloading/preparing row, recently watched, Library preview, guided empty state, global **Add Video** dialog with clipboard **Paste**, file pickers, drag-and-drop `.torrent`/video input with overlay | — |
| Torrent details | Metadata info, file tree, multi-file Select/Deselect toggles, Select all videos / Deselect all, SELECTED/PRIMARY badges, per-selected-video Play, multi-file summary, progress/stats, play/pause/resume/retry, remove keep/delete | — |
| Downloads | Per-torrent progress, speeds, peers, priority, pause/resume/play/remove, **Comfortable / Compact** density chips (compact hides thumbnails and filename/size details) | — |
| Library | Media items (movies, series/seasons/episodes, other) with validated posters, plus torrent/local cards, filter chips and sorting | — |
| History | Dedicated playback-history list with progress, saved position/date, Continue, per-entry **Remove**, and **Clear history** | — |
| Player | Video surface (X11 native child or Wayland software-rendered frames), auto-hiding controls, keyboard shortcuts, subtitle tracks/delay/size, Info poster panel, and a separate **Torrent N%** download-progress chip while streaming | — |
| Settings | Grouped Playback / Downloads / Network / Search / Content & Subtitles / About sections with download directory, concurrency/speed limits, subtitles, adult visibility, video extensions and optional external metadata | Appearance section (no appearance settings exist yet) |

## Components

Reusable primitives live in [`src/ui/widgets.rs`](../src/ui/widgets.rs):
`TextInput`, `button`, `primary_button`, `danger_button`, `progress_bar`, and
`card`. Shell navigation lives in
[`src/ui/shell.rs`](../src/ui/shell.rs) and playback history in
[`src/ui/history.rs`](../src/ui/history.rs).

## Known gaps

- Native Wayland video is software-rendered on the CPU through libmpv into
  GPUI images and capped at 960 px longest side; GPU-accelerated libmpv Render
  API embedding on Wayland remains future work. Auto-hide is display-server
  agnostic and uses GPUI events whenever no X11 child surface exists.
- Modal dialogs are implemented per flow (Add Video, plugin trust, media
  details/series/result); there is no shared reusable dialog primitive, toast
  stack or dropdown component, and no unified focus-visible ring. Feedback uses
  the dismissible notification banner and inline status text.
- Torrent selection supports multiple files and bulk select-all-videos, but
  playback remains a single stream at a time.
- Accessibility is keyboard-driven for playback shortcuts, with roles/labels
  and debug-tree checks, but screen-reader support through GPUI has not been
  verified against a real assistive technology.
- Windows and macOS packaging and WebTorrent production support remain future
  work (slice 7, ADR 0005).
