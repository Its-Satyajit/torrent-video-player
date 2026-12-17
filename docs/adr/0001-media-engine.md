# ADR 0001 — Media engine: libmpv in-process

Status: accepted

## Context

Playback must happen inside the app with no separate process, support custom
random-access stream protocols (torrent files), and keep control over seeking,
buffering and error reporting. Alternatives considered: GStreamer (AppSrc
random-access), external player process.

## Decision

Use libmpv (via `libmpv-sys`) in-process. mpv handles container parsing,
decoding, audio output, seeking and buffering. The app supplies torrent data
through an mpv custom stream protocol (`tvs://`) and never launches an external
player.

## Consequences

- Custom protocol callbacks let libmpv pull bytes on demand from a
  `VideoSource`; the media engine decides which byte ranges it needs.
- Native dependency on system `libmpv`; licensing/distribution needs care
  (see ADR 0004 and `docs/LICENSE-AUDIT.md`).
- GStreamer remains the fallback if libmpv integration becomes unsuitable; do
  not maintain two backends simultaneously.
