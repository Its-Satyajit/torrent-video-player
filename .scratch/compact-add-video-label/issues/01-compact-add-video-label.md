# Give the compact Add Video action a visible label (F3 follow-up)

Status: Done

Source: F3 re-audit follow-up in `docs/UX_FIRST_TIME_AUDIT.md`.
Spec: `../spec.md`.

## Scope

- Show `+ Add` on the compact Add Video button and add a tooltip.
- Update tests, docs and compact screenshot baselines.

## Acceptance

See `../spec.md` criteria 1–3.

## Comments

Implemented (2026-12-22):
- `shell.add_video` now shows `+ Add` at compact widths (desktop keeps
  `+ Add Video`) and has an `Add Video` hover tooltip at all widths.
- `history_navigation_is_primary_and_consistent_across_layouts` now asserts
  the compact button is wider than an icon button and stays inside 1279 px and
  600 px viewports.
- Updated `docs/UI_DESIGN.md`, component registry description and the audit
  re-audit section (which records the F1–F27 re-check and this F3 follow-up).
- Re-seeded compact baselines `09-library-compact` and `10-discover-compact`;
  screenshot gate passes.
- Verified: `cargo fmt --check`, `cargo clippy --tests`, full `cargo test`
  (the known `the_app_starts_on_home_and_never_resumes_playback_by_itself`
  timing flake failed under parallel load and passed standalone), screenshot
  gate.
