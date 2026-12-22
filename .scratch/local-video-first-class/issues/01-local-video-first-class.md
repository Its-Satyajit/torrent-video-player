# Make opening a local video first-class (F17)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` finding F17.
Spec: `../spec.md`.

## Scope

- Lead the Add Video dialog with a primary `Open local video...` action and
  local-first intro copy; keep the torrent input below.
- Keep `Open local video...` available from the Home header once content
  exists, and lead the Home empty state with local video copy.
- Registry, tests, docs and screenshot check.

## Acceptance

See `../spec.md` criteria 1–5.

## Comments

Implemented (2026-12-22):
- Add Video dialog now leads with `add_video.intro` local-first copy and a
  primary `Open local video...` button above an `Or add a torrent` section
  containing the input, Paste and Add row; `.torrent` file picker stays in the
  local actions row.
- Home empty state copies local-video-first and offers `Open local video...`.
- Home keeps `home.open_video_file` (`Open local video...`) in the header
  whenever content exists.
- Registered `add_video.intro` and `home.open_video_file`, updated component
  descriptions and `docs/DEBUG_BRIDGE.md`.
- Tests: new `add_video_leads_with_local_video_and_home_keeps_it_available`
  debug UI test covering dialog order/copy, 600px containment and persistent
  Home header action.
- Updated `docs/UI_DESIGN.md` and audit implementation status.
- Re-seeded `01-home` baseline (new Home header action); all other baselines
  unchanged.
- Verified: `cargo fmt --check`, `cargo clippy --tests`, full `cargo test`,
  screenshot gate.
