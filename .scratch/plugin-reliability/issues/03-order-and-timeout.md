# Order the engine queue and adapt the timeout

Status: implemented and verified

## Requirement

`SearchPluginManager::search` sorts the pending engines by reliability,
promotes the lowest-scored engine on every 5th request, launches each engine
with its own adaptive timeout, and records the outcome (now persisted, shared
in memory with the next search).

## Acceptance

- With two engines of known scores, the higher-scored engine's results arrive
  first.
- A timed-out engine's next search starts later than a fast engine's
  (observable in the streamed event order / engine start order).
- The reliability map is updated after each engine and written to the database
  so a fresh process orders engines the same way.
- Scores are exposed in the debug state snapshot under `search.reliability`.

## Comments

2026-12-19: engine queue is sorted by `ordering_key()` (category, then
`all`, then neutral), every 5th request promotes the weakest engine, per-engine
`timeout = clamp(3 × latency, 5 s, default)`, and each finished engine is folded
into the shared map and written to SQLite. `reliability_orders_the_engine_queue`
proves order with one slot: high → mid → low score. Live: scores persisted
across a restart (aio_free 0.70, apache 0.32, 97d 0.31, eztvx 0.00 after two
searches).
