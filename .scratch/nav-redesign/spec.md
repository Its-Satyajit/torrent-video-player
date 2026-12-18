# Navigation redesign: remove sidebar, horizontal top navigation

Status: implemented and verified (2026-12-18)

## Goal

Remove the permanent left sidebar and reclaim its layout footprint. Replace it
with a compact floating-style horizontal top navigation bar inspired by
premium streaming platforms (Miruro), and adapt page layout to use the full
width with centered content, spacious sections, horizontal content shelves and
responsive library grids. No route, feature, action or state is removed.

## Requirements mapped

1. Sidebar component removed (no `sidebar` node, no 216 px layout reservation).
2. Top navigation bar (`topnav`, 56 px) at the top on every non-fullscreen
   screen; hidden only while the player is fullscreen.
3. Brand logo + application name on the left.
4. Center links: Home (`nav.home`), Discover (`nav.search`), Library
   (`nav.library`), Downloads (`nav.downloads`); active route highlighted.
5. Right actions: Add Video (`shell.add_video`), Search (`topnav.search`),
   Settings (`nav.settings`), Profile (`topnav.profile`, opens a local menu with
   History, Search plugins, Settings and version).
6. Subtle elevated dark background with thin border.
7. Restrained hover/pressed/active states.
8. Active route indicated by accent text + selected background pill.
9. Compact 56 px height.
10. Responsive: below 720 px the center links move into a compact menu
    (`topnav.menu`, Home/Discover/Library/Downloads + History, Settings,
    Search plugins); brand shortens to the logo mark + `TVP`.

## Layout changes

- App root becomes a column: top navigation bar above the content area.
- Content screens are centered inside `MAX_CONTENT_WIDTH` (1400 px), while the
  player uses the full width.
- Embedded X11 video surface geometry computed for full width below the top
  navigation bar (`TOP_NAV_HEIGHT`), still accounting for player controls.
- Home: larger padding/gaps, horizontal scrollable shelves for Recently
  watched and Your Library.
- Library: responsive grid columns computed from window width for media,
  series, torrent and local card grids.
- Notification toast positioned below the top navigation bar.

## Preserved IDs / features

- Routes/screens unchanged: Home, Discover/Search (Screen::Search),
  SearchPlugins, TorrentDetails, Library, Downloads, History, Player, Settings.
- Existing IDs preserved: `app.root`, `shell.add_video`, `nav.home`,
  `nav.search`, `nav.library`, `nav.downloads`, `nav.settings`; `sidebar` is
  removed and replaced by `topnav`.
- Add Video, clipboard paste, history actions, player controls/info/subtitles,
  search plugins, media details and drag-and-drop unchanged.


## Verification

- `cargo test` (lib + integration, including new
  `top_navigation_profile_and_compact_menus_work`) and clippy/fmt clean.
- Live desktop 1100x760 and compact 600x720 screenshots under
  `.scratch/nav-redesign/live/`: sidebar absent, active nav state, profile
  menu, Home hero + horizontal shelf, Library responsive grid, compact brand +
  menu panel (opaque) and stacked compact hero.
- Embedded player surface bounds updated and covered by
  `playback::render_surface` unit tests.
