# Resolving screen copy and visible Cancel action (P2 item 17)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` prioritized improvement plan item 17.
Spec: `../spec.md`.

## Scope

- Replace the resolving copy with accurate single-video/multi-video wording.
- Add a visible Cancel action in the resolving card that cancels the pending
  resolve and returns to Downloads.
- Registry, tests, docs and screenshot check.

## Acceptance

See `../spec.md` criteria 1–4.

## Comments

Implemented (2026-12-22):
- `src/ui/torrent_details.rs`: `details.resolving` group, `details.resolving_note`
  status with accurate single-video/multi-video wording, visible
  `details.cancel_resolve` button that runs `Command::RemoveTorrent { keep
  files }` and navigates to Downloads.
- `src/ui/component_registry.rs`: registered the three new ids.
- Tests (`tests/debug_ui.rs`): resolving copy assertions, Cancel visible without
  Technical details, cancel returns to Downloads, removes the provisional
  torrent, clears selection and reports "Torrent resolution cancelled".
- Docs updated (`UI_DESIGN.md`, audit status). Screenshot gate verified.
- Verified: `cargo fmt --check`, `cargo clippy --tests`, full `cargo test`,
  `cargo test --test ui_screenshots -- --ignored --nocapture`.
