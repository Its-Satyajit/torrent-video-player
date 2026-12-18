# 02 — Content-first Home: Continue Watching hero, Downloading/Preparing row, Recently Watched, Your Library, guided empty state; restyled library cards.

Status: done (2026-12-18)

## Acceptance criteria

- Building, tests, clippy and live debug-bridge verification confirm this slice.

## Verification

- `cargo build`, `cargo clippy --all-targets`, `cargo fmt --check` clean.
- `cargo test`: 14 suites / 117 tests passing (includes the single-video
  torrent resolve-to-playback regression test).
- Live runs on both backends (native Wayland and `TVP_WINDOWING=x11`) with
  debug-bridge journeys and window screenshots at 880x620, 1400x900 and
  1680x1000; findings and fixes recorded in `docs/UX_REDESIGN.md`.
