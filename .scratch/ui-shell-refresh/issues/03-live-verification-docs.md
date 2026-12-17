# 03 — Live X11 verification and documentation

Status: resolved

## Goal

Verify the shell visually under the real GPUI/X11 windowing path and document
the design system honestly.

## Implementation

- Launch the debug binary under X11 with an isolated HOME/XDG and seeded data.
- Capture a screenshot; verify sidebar items, selected state, fonts, icons, and
  palette via image inspection/OCR.
- Navigate to History and verify entries render with Continue actions.
- Enter the Player/fullscreen state and verify sidebar handling and fullscreen
  behaviour do not regress.
- Add `docs/UI_DESIGN.md` documenting tokens, typography, layout, components,
  current implementation, and remaining UI gaps; link it from the roadmap map.
- Record the slice in the audit/reconciliation docs and update `docs/LICENSE-AUDIT.md`
  for the bundled OFL fonts and ISC icons.

## Acceptance criteria

- Screenshot evidence confirms the new shell and History screen under X11.
- Documentation matches implementation and lists remaining unverified UI work.
- `cargo fmt --check`, `cargo clippy --all-targets`, full tests and relative
  doc-link check pass.

## Tests

- Live X11 screenshot + OCR check; automated suite; doc link validation.

## Comments

Live X11 verification on KDE Plasma/XWayland (`DISPLAY=:0`, isolated
HOME/XDG): window rendered at 1100x760; sampled pixels matched BG `#101319`,
SIDEBAR `#171C25`, SURFACE `#1D2430`; OCR confirmed sidebar labels, brand text,
History heading/empty state and (after seeding 3 history rows) entries with
saved times and Continue buttons. Clicking Continue opened the Player screen
for `/tmp/tvp_gui_long.mp4` showing Playing and controls. `f` toggled window to
1920x1080 and Escape restored 1100x760; fullscreen remains video-only because
the native libmpv child surface covers GPUI chrome (noted as remaining gap).
Added `docs/UI_DESIGN.md`, updated roadmap map, ADR 0005, technical decisions,
evidence, licence audit and packaging script. Relative link check passes.
