# 03 — Live Wayland verification and documentation updates

Status: resolved

## Goal

Verify forced native Wayland video playback and update docs/ADRs/roadmaps and
licence audit to match the implemented software rendering path.

## Verification

- Full test suite (90 tests), `cargo fmt --check`, `cargo check --all-targets`,
  clippy with `-D warnings`, relative doc link check, package script.
- Live KDE Plasma Wayland with `TVP_FORCE_WAYLAND=1 --open /tmp/tvp_gui_long.mp4`:
  window opened without backend error; software-rendered test-pattern frames
  animated in the GPUI video area; controls visible initially then auto-hidden
  after 3 s of playback.
- Not separately live-checked on Wayland: audio sink output and pointer-move
  controls reveal (documented as manual checks).

## Acceptance criteria

- [x] Live Wayland playback confirmed and documented honestly.
- [x] README, PACKAGING, ADR 0002, technical decisions, evidence, testing,
  UI design, roadmap/slice/audit status and LICENSE-AUDIT updated.

## Comments

Updated documentation set; native Wayland software rendering recorded as
implemented, X11/XWayland remains preferred when `DISPLAY` is set.
