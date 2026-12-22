# 01 — Schema, persistence and models for plugin updates and reliability breakdown

Status: resolved

## Acceptance criteria

- [x] Migration v10 adds `search_plugins.updated_at` (backfilled from
      `installed_at`) and reliability breakdown/last-run columns.
- [x] `SavedSearchPlugin` / `InstalledPlugin` carry `updated_at`; install sets
      it equal to `installed_at`, update refreshes it.
- [x] `SavedReliability` / `Reliability` carry successes, failures, timeouts,
      last_latency_ms, last_results; `record` updates them.
- [x] `Reliability::from_parts` compatibility keeps old tests working;
      `from_stored` loads persisted breakdown.
- [x] Persistence and reliability unit tests updated.

## Comments

Implemented migration v10, updated `InstalledPlugin`/`SavedSearchPlugin`
timestamps, extended `Reliability` with success/failure/timeout and last-run
fields (plus `from_stored`, `trusted`, `success_rate`), richer reliability
panel and labelled updated/installed/source rows on plugin cards. Tests cover
model/persistence, update timestamp, card labels, reliability breakdown and
registry lookups; docs and snapshot JSON updated.
