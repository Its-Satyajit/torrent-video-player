# Torrent details wayfinding and selection clarity (F11–F13)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` findings F11–F13.
Spec: `../spec.md`.

## Scope

- Back to Downloads button and Downloads nav active state on Torrent details.
- Checkboxes per file and folder; plain header selection summary; explain the
  header Play target badge.
- Clarify Play now vs Download selected vs per-row Play with labels, tooltips,
  one primary action, and updated hints.
- Update registry, tests, docs and screenshot baselines.

## Acceptance

See `../spec.md` criteria 1–7. Verify desktop and 600×900 layouts and run fmt,
clippy, full tests and screenshot gate.

## Comments

## Comments

Implemented (2026-12-22):
- `src/ui/torrent_details.rs`: Back to Downloads button `details.back`;
  `details.summary` plain selection sentence; file/folder checkbox controls
  with `CheckBox` role and existing ids; `Play button uses this` primary badge
  (`details.file.<i>.primary`); header actions reordered (download all,
  download selected primary while awaiting selection, Play now secondary there
  and primary otherwise); per-row action is default `Play this` with tooltip;
  selection hints updated to explain checkboxes, Download selected and Play
  now; summary helper unit test.
- `src/ui/shell.rs`: `nav_screen_selected` maps Torrent details to Downloads in
  both desktop and compact navigation.
- `src/ui/component_registry.rs`: added `details.back`, `details.summary`,
  `details.selection_hint`; updated selection/play descriptions and added
  `details.file.<i>.primary`; updated registry tests for checkbox roles.
- Tests (`tests/debug_ui.rs`): new
  `torrent_details_wayfinding_has_back_and_downloads_nav_state` (desktop nav
  state, back navigation, compact bounds/menu state and action bounds); updated
  `multi_video_torrent_offers_guidance_and_download_all` and folder tests for
  checkboxes, summary, labels and primary target badge.
- Verification: fmt, clippy, full test suite and screenshot gate (04-torrent
  details baseline regenerated); visual inspection of updated details
  screenshot. Unverified: real Wayland/X11 hover tooltips and pointer input.
