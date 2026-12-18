# Fail engines silently, log the detail

Status: implemented and verified

## Requirement

An engine that errors, times out, or returns no results must not produce a
prominent error card in Discover. It is logged with its name, elapsed time and
error, and the UI shows at most one muted note naming the failed sources.

## Implementation

- `src/search/manager.rs::log_engine_report` (done) logs failure / zero-result
  / success per engine.
- `src/ui/search.rs`: replace the per-engine `discover_alert` loop with one
  muted note: `"<names> didn't respond. Continuing with the other sources."`
  with a `search.sources_failed` debug selector; keep `search.error.<engine>`
  ids out of the UI.

## Acceptance

- A search where one plugin raises keeps rendering results from the others.
- No full-width error card per failed engine; app log has the error text.

## Comments

2026-12-19: per-engine error cards are gone. `failing_engine_is_a_muted_note_not_an_error_card`
asserts `search.sources_failed` (Role::Status) and the absence of
`search.error.<engine>`. Live: EZTVX timed out and the app kept showing the
other sources' 779 results; app.log holds `engine=eztvx failed … timed out`.
