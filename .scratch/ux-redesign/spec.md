# UX redesign — specification

## Goal

Turn the working Torrent Video Player into a content-first, polished streaming
experience: Home leads with the user's content, a prominent Add Video action
opens a streamlined add-watch flow, the player exposes real playback controls
without engine internals, and Settings are organised by user intent.

## User journey

- Returning user opens the app and resumes from the Continue Watching hero.
- New user sees a guided empty state and clicks Add Video, pastes a link, drops
  a file or picks a `.torrent`.
- A single-video torrent resolves and starts playing without an intermediate
  technical screen; multi-video torrents show a simple video selection screen.
- Player controls: play/pause, seek, ±10s, volume, fullscreen, speed, audio
  track, subtitles, with an optional technical Info panel.
- Settings are grouped Playback / Streaming / Downloads / Network / Advanced.

## Scope

Audit in `docs/UX_REDESIGN.md`; slices 1–8 as listed there. Preserve all
existing backend, streaming, persistence and accessibility behaviour.

## Out of scope

- Backend/engine rewrite, new external crates, web frontend.
- Features with no backend today (recommendations, cast, accounts, search
  across a remote catalogue, subtitle download).

## Architecture

- `docs/UX_REDESIGN.md` — brief, audit, design system, slice plan.
- `.scratch/ux-redesign/issues/NN-*.md` — one ticket per slice.
- UI changes confined to `src/ui/*`, `src/app.rs` shell/dialog state; backend
  commands added only where the UI needs a real capability (libmpv speed,
  audio/subtitle selection, auto-play of single-video torrents).

## Acceptance criteria

See `docs/UX_REDESIGN.md` §Acceptance (from the brief). Each slice must build,
pass `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets`, and be
checked live with the debug bridge and screenshots.
