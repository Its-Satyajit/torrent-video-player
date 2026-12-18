# Bound plugin engine concurrency

Status: implemented and verified

## Requirement

Never spawn one Python process per enabled plugin at once. Run at most
`DEFAULT_MAX_CONCURRENT_ENGINES` (6) engines in parallel, queue the rest, and
start a queued engine as soon as a slot frees up. Cancelling the search stops
launching queued engines.

## Implementation

- `src/search/manager.rs`: `max_concurrent_engines` field +
  `set_max_concurrent_engines` (tests/tuning), scheduler loop over
  `pending_engines` with `in_flight` counter, `done_rx` drives refill.
- Search timeout lowered from 45s to 30s per engine so one dead source cannot
  hold a slot for a whole minute.

## Acceptance

- With N > 6 plugins, the number of concurrently running `nova2.py` processes
  never exceeds 6 (verified by test).
- A cancelled search stops starting queued engines.

## Comments

2026-12-19: `engine_concurrency_is_bounded` proves a 3-engine search is
~2× slower with `max_concurrent_engines = 1`; the pool caps process count at
`DEFAULT_MAX_CONCURRENT_ENGINES` (6).
