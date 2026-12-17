# UI shell refresh — specification

## Problem

The product specification calls for a premium native desktop shell: permanent
left sidebar (Home, Library, Downloads, History, Settings), the documented
dark-charcoal/indigo palette, bundled Inter and IBM Plex Mono typography,
outline Lucide icons, and a dedicated History screen. The current GPUI shell
uses a top tab bar, hard-coded zinc/blue colours, system fallback fonts, no
icons, and mixes playback history into the Library screen.

## Goal

Deliver the first vertical UI slice: a reusable design-token module, bundled
local fonts with licence notices, embedded Lucide navigation icons, a
permanent sidebar shell, a dedicated History screen, and consistent palette
application across existing screens — without changing torrent, streaming,
playback, or persistence behaviour.

## Out of scope

- Player auto-hiding controls, drag-and-drop, modal dialogs, toasts redesign.
- New external UI dependencies or an icon-font crate.
- Functional changes to torrents, playback, queueing, or SQLite schema.
- Poster-grid rewrite of Library cards (follow-up slice).

## Acceptance criteria

- `src/ui/theme.rs` holds the palette tokens and font families; contrast tests
  prove primary text >= 4.5:1 on background/surface/sidebar and dark text on
  accent >= 4.5:1.
- Inter (Regular/Medium/SemiBold) and IBM Plex Mono (Regular/Medium/SemiBold)
  are bundled under `assets/fonts/` with their OFL licence texts and registered
  at application startup; UI text resolves to Inter and numeric/technical text
  can use IBM Plex Mono.
- Lucide SVGs (house, library, download, clock/history, settings) are embedded
  through a minimal `AssetSource` with the Lucide ISC licence retained.
- The main window shows a permanent sidebar with Home, Library, Downloads,
  History and Settings; the Player screen remains reachable through playback
  and keeps sidebar access except in fullscreen.
- History is its own screen with Continue actions; Library no longer duplicates
  the playback-history list.
- Existing automated tests remain green and live X11 verification confirms the
  sidebar, fonts/icons, History navigation, and fullscreen player behave.

## Risks

- GPUI SVG `currentColor` rendering may differ from browser expectations; the
  live screenshot is the verification gate.
- Bundled font files increase the binary size by roughly 1.7 MB; acceptable
  and documented in the licence audit.
