# Discover page redesign: premium streaming discovery

Status: implemented and verified (2026-12-18)

## Goal

Replace the generic torrent-search dashboard on the Discover screen with a
premium, cinematic streaming discovery UI inspired by Miruro, reusing the
existing qBittorrent Nova search runtime, inspection pipeline, actions and
state. No mock data, no invented artwork or metadata.

## Requirements

1. Remove the multi-row pill filter dashboard. Primary page shows only:
   header, large search field, compact horizontal category navigation, a
   subtle toolbar and the results.
2. Header: "Discover" + "Find something worth watching."; plugin management
   stays accessible but visually secondary.
3. Search: large input with leading search icon and placeholder
   "Search movies, anime, shows, torrents..."; subtle accent Search button;
   Ctrl+K focuses the Discover search from anywhere.
4. Categories: All | Anime | Movies | TV Shows | Games | Music | Books |
   Software as understated underline tabs; tabs must actually update results
   (re-run the current query for the selected Nova category when a query is
   present).
5. Advanced filters hidden in a collapsible drawer opened by a Filters button:
   sources, content types, minimum seeders, file size, sort by, video torrents
   only; all must work and selections must be clear (active count + drawer
   state).
6. Results in a responsive grid of cinematic 16:9 cards with consistent size:
   poster when locally available else a graceful designed placeholder; title,
   year when available, resolution/quality, size, seeders/leechers, source and
   Stream / Add / Details / Description / Check actions as supported.
   Preserve uncertainty/status honesty.
7. Loading skeletons while searching; intentional empty states for no plugins,
   no search yet, no results, adult results hidden.
8. Palette: BG #0B0B0F, surface #14141B, elevated #1C1C25, text #F5F5F7,
   secondary #92929F, accent #8B5CF6, subtle borders rgba(255,255,255,0.08).

## Out of scope

- No changes to Nova plugin runtime, provider APIs, torrent engine, playback
  or search lifecycle outside Discover filters/category re-run.
- No invented posters/metadata; missing artwork stays a placeholder.


## Implementation notes

- Theme tokens were updated to the streaming palette; all text/background pairs
  pass the WCAG AA contrast test in `src/ui/theme.rs`.
- Fonts moved to Geist / Geist Mono (`assets/fonts/OFL.txt`); icons moved to
  the embedded `gpui-icons` 0.11.0 Lucide set served by `src/assets.rs`
  (`gpuicn.toml` pins the registry).
- Discover uses a 3-column (desktop) or 1-column (compact) advanced filter
  drawer; cards use a monogram/gradient placeholder when no local poster is
  available, resolution badge, metadata, source/verification row, overlay
  Details/Description actions and Stream/Add buttons. Deferred results keep an
  explicit Check contents action.
- Verification: `cargo test` passed (235 passed, 2 ignored; includes 12
  `tests/debug_ui.rs` tests and `cargo test --lib` theme/assets tests);
  `cargo fmt --check` clean. Live X11 verification at 1100x760 captured:
  `.scratch/discover-redesign/live/d8-discover-empty.png`,
  `d10-discover-results.png`, `d11-filters-drawer.png`.
  `cargo clippy` could not run in this environment because the installed
  `cargo-clippy`/`clippy-driver` is 0.1.98 while rustc/cargo is 1.100.1.
