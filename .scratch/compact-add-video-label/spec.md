# Give the compact Add Video action a visible label (F3 follow-up)

Follow-up from the first-time-user audit re-check of F3 in
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md).

## Problem

F3 asked for "a visible cue for Add Video on narrow widths". The compact top
bar still collapsed the primary `Add Video` button to an unlabeled accent `+`
icon, with only an ARIA label and no hover tooltip, so a new user at a narrow
window sees five symbols without knowing which one adds a video.

## Design

- At compact widths (`< 1280 px`), the top-bar Add Video button shows the plus
  icon plus the short visible label `Add` in a pill (`px 10px`), keeping the
  stable id `shell.add_video` and ARIA label `Add Video`.
- At desktop widths it keeps `+ Add Video` as before.
- The button gets a hover tooltip `Add Video` at every width.

## Files

- `src/ui/shell.rs` — compact label and tooltip.
- `tests/debug_ui.rs` — compact layout assertions: width grows for the label
  and it stays inside the viewport.
- `docs/UI_DESIGN.md`, audit implementation status / re-audit section.

## Acceptance criteria

1. At 600 px the `shell.add_video` button is visibly wider than a 34 px icon
   button, still labelled `Add Video` for accessibility, and inside the
   viewport.
2. Desktop widths still read `Add Video`; compact menu behaviour is unchanged.
3. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass (compact baselines updated).
