# Plugins page clarity: purpose, setup, check buttons and reliability disclosure (F27)

Implementation spec for finding F27 from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md). This is P2
item 14 of the audit's prioritized improvement plan.

## Problems

- **F27** — Plugins page subtitle ("Extend your application with additional
  providers and integrations.") never says plugins supply Discover search
  results. `Check plugins` (re-import installed files) and `Check for updates`
  (re-fetch URL-installed plugins) sound identical. The empty page has no
  step-by-step setup hint. Every row shows full reliability telemetry (score,
  trust chip, bar, outcome counts, latency, last results) at all times, making
  the page dense.

## Design

### Purpose copy

- Page subtitle: "Plugins supply search results for Discover. Each plugin is
  a small third-party Python engine you install and enable here."
- No plugin URLs, examples or recommendations are added; plugins stay
  unbundled and unlinked.

### Distinct header actions

- `plugins.refresh` label becomes `Reload plugins` (tooltip/aria explains:
  "Re-read installed plugin files from disk"). Behaviour unchanged
  (`Command::SearchRefreshPlugins`).
- `plugins.check_updates` keeps `Check for updates` and gets a tooltip
  ("Download newer versions of URL-installed plugins"). Behaviour unchanged.

### 3-step setup hint when empty

- When no plugin is installed, show a `plugins.setup_steps` card with the
  heading `Set up search in 3 steps` and three labelled steps:
  1. `plugins.setup_step.1` — "Find a plugin you trust: a .py search engine
     supplied by you."
  2. `plugins.setup_step.2` — "Install it from its direct URL or a .py file
     above and confirm the trust prompt."
  3. `plugins.setup_step.3` — "Enable it, then search in Discover."
- Existing `plugins.empty` / `plugins.empty_discover` state stays.

### Collapsed reliability telemetry

- Each row shows a compact reliability summary
  (`plugins.<engine>.reliability`, role Label) with the score percentage and
  trust state ("Reliability 80% (Trusted), 5 searches"); unscored engines keep
  "not scored" plus "Fills in after your next search" and no toggle.
- A `Details` / `Hide details` toggle
  (`plugins.<engine>.reliability_toggle`, chevron) expands the breakdown
  (`plugins.<engine>.reliability_details`, role Group) with the bar, outcome
  counts, latency and last-results line. Collapsed by default; open state is
  tracked per engine in `AppView::plugins_reliability_open` and pruned when a
  plugin disappears.
- `Reset score` stays in the row actions when a score exists.

## Files

- `src/ui/search_plugins.rs` — purpose copy, header buttons, setup steps,
  compact reliability summary + toggle + details, unit test for copy.
- `src/app.rs` — `plugins_reliability_open` set.
- `src/ui/component_registry.rs` — `plugins.setup_steps`,
  `plugins.setup_step.{1,2,3}`, dynamic `.reliability_toggle` /
  `.reliability_details`; update `.reliability` description.
- `tests/debug_ui.rs` — button labels, setup steps, collapsed/expanded
  reliability assertions, update row-height/visibility expectations.
- `docs/SEARCH_PLUGINS.md`, `docs/UI_DESIGN.md`, audit implementation status.

## Acceptance criteria

1. Plugins page subtitle says plugins supply search results for Discover and
   the copy contains no plugin URL/recommendation.
2. Header buttons are `Reload plugins` (re-read installed files) and `Check
   for updates` (updates URL-installed plugins), each with a distinguishing
   tooltip.
3. With no plugins installed, `plugins.setup_steps` and the three step labels
   render, and `plugins.empty` / `plugins.empty_discover` still work.
4. Reliability breakdown (bar, outcome counts, latency, last results) is
   hidden until `plugins.<engine>.reliability_toggle` is clicked; summary
   remaining visible carries score and trust state; unscored engines have no
   toggle.
5. Rows stay compact (desktop row height ceiling test passes) and all existing
   plugin actions (test, open folder, update, toggle, reset score, remove,
   bulk selection) keep working at desktop and 600×900.
6. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass.
