# Slice 7 — Release verification and Wayland honesty

## Goal

Verify the remaining slice-1/slice-3/slice-7 manual acceptance items that can be
checked in the current Linux environment, and make native Wayland behaviour
explicit after finding that libmpv's `wid` option does not support Wayland
surfaces.

## Scope

- Rebuild and verify the Linux release archive from the tracked `Cargo.lock`.
- Install the archive into an isolated prefix, validate the desktop file,
  check `libmpv` linkage, run the packaged binary under X11 with an isolated
  data directory, and verify a v2 database upgrades to v4 preserving rows.
- Verify audio output, window resizing and fullscreen on X11.
- Native Wayland (`TVP_FORCE_WAYLAND=1`): verify the issue, return an explicit
  backend error instead of a black video surface, and update docs.
- Verify Library rendering/scrolling with a larger seeded list.
- Record project licence decision and include LICENSE in the release archive.

## Acceptance criteria

- [x] Package script, archive install, desktop entry, libmpv linkage and
      packaged binary pass verification.
- [x] v2→v4 upgrade through the packaged binary preserves settings/torrents.
- [x] X11 audio output, resize and fullscreen verified live.
- [x] Wayland returns an explicit unsupported-embedding error, covered by a
      unit test and documented; slice checkboxes match verified reality.
- [x] Larger Library list renders and scrolls without crash/stall.
- [x] Project licence settled as GPL-2.0-or-later and shipped in archive.
