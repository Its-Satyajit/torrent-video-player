# Stream engine results to the UI as each engine finishes

Status: implemented and verified

## Requirement

`SearchPluginManager::search` must emit `AppEvent::SearchEngineFinished`
(request id, that engine's results, its report, completed/total count, elapsed
ms) for every engine that finishes, then the merged `AppEvent::SearchFinished`
as before. The coordinator merges streamed results into `SearchState` and
queues inspections for the newly arrived rows.

## Implementation

- `src/core/events.rs`: `AppEvent::SearchEngineFinished`.
- `src/search/manager.rs`: worker thread loops a bounded pool and sends
  per-engine events; final event still carries the deduplicated, seed-sorted
  union plus one report per engine.
- `src/coordinator.rs`: handles the event, extends `search.results`,
  replaces/appends the engine report, updates
  `engines_total`/`engines_done`/`elapsed_ms`, and calls
  `queue_inspections_for_results`.
- `src/core/state.rs`: `engines_total`, `engines_done`.

## Acceptance

- Results become visible after the first engine finishes, not the slowest.
- The final `SearchFinished` set is identical to the pre-change behaviour
  (same dedupe + seed ordering).
- `engines_done`/`engines_total` drive the running progress text.

## Comments

2026-12-19: live search observed streaming: engines_done 1→4 while
`result_count` grew (11 → 211 → 779) and each engine's rows appeared before
`SearchFinished` (30 s). Streamed order matches EngineReport completion order
in app.log (`engine finished … completed=N/4`).
