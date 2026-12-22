# Plugins page clarity: purpose, setup, check buttons and reliability disclosure (F27)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` finding F27.
Spec: `../spec.md`.

## Scope

- Purpose subtitle naming Discover search results.
- Rename `Check plugins` to `Reload plugins`, explain both check buttons with
  tooltips.
- Add a 3-step setup hint when no plugin is installed.
- Collapse reliability telemetry behind a per-row Details toggle.
- Update registry, tests, docs and screenshots if needed.

## Acceptance

See `../spec.md` criteria 1–6.

## Comments

Implemented (2026-12-22):
- `src/ui/search_plugins.rs`: `PLUGINS_PURPOSE` subtitle (no links); header
  buttons `Reload plugins` (tooltip: re-read installed files from disk) and
  `Check for updates` (tooltip: newer versions of URL-installed plugins);
  `plugins.setup_steps` + 3 labelled steps when empty; compact reliability
  summary with `Details`/`Hide details` toggle and collapsible
  `plugins.<engine>.reliability_details` breakdown; unit test for purpose copy.
- `src/app.rs`: `plugins_reliability_open` set (pruned to installed engines).
- `src/ui/component_registry.rs`: setup steps ids and dynamic
  `.reliability_toggle` / `.reliability_details` entries; updated
  `.reliability` description.
- Tests (`tests/debug_ui.rs`): button labels, unscored no toggle, collapsed by
  default then details expanded showing outcome/latency breakdown, reset hides
  details, setup steps copy with no links.
- Docs updated (`SEARCH_PLUGINS.md`, `UI_DESIGN.md`, audit status).
- Verified: `cargo fmt --check`, `cargo clippy --tests`, full `cargo test`,
  `cargo test --test ui_screenshots -- --ignored --nocapture`.
