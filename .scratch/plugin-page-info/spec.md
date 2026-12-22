# Plugin page: richer plugin and reliability information

## Goal

Make the Plugins screen more informative for each installed plugin:

- Show the last-updated date (separate from the original install date) for
  every plugin, updated whenever its source file is installed or updated.
- Show the update source explicitly (saved source URL or local-file status).
- Expand the reliability panel with trust state, success/failure/timeout
  breakdown, average and last search latency, and last-run result count.

## Problem

Plugin cards only show "Installed <date>"; updates to a plugin never record
when they happened, and `source_url` is printed as a bare URL with no label or
local-file explanation. The reliability area only shows a percentage, a search
count and one latency number, hiding whether the engine succeeds, times out,
how fresh the last run was and how many results it returned.

## Scope

- Migration v10: `search_plugins.updated_at`; `engine_reliability` columns
  `successes`, `failures`, `timeouts`, `last_latency_ms`, `last_results`.
- `InstalledPlugin.updated_at` persisted and refreshed on install/update while
  preserving `installed_at`.
- `Reliability` gains success/failure/timeout counts, last latency, last
  result count, `trusted()` / `success_rate()` helpers, and a `from_stored`
  constructor; legacy `from_parts` seeds keep neutral breakdown fields.
- Reliability panel shows score, Trusted/Learning badge, bar, outcome counts
  (or sample count for legacy rows), average latency, last latency, last
  result count.
- Plugin card shows labelled **Updated** and **Installed** dates and a
  labelled **Update source** row (URL or "Local file — no update source").
- Stable IDs: `plugins.{engine}.updated`, `plugins.{engine}.source`.
- Tests, snapshot fields, registry and docs.

## Out of scope

- Plugin changelogs, release notes fetching, per-category reliability chart,
  or historical graphs.
- Click to edit source URL.

## Acceptance criteria

- [x] Installing sets `updated_at == installed_at`; updating changes
      `updated_at` and keeps `installed_at`.
- [x] Existing databases migrate cleanly (old plugin rows get
      `updated_at = installed_at`, old reliability rows keep legacy behavior).
- [x] Reliability records successes/failures/timeouts/last run and persists
      them; reset still clears the row.
- [x] Plugin card shows updated/installed dates and labelled source info;
      reliability panel shows breakdown and trust state.
- [x] Snapshot JSON exposes new plugin/reliability fields.
- [x] Tests, clippy, fmt and docs updated.
