# Plugin reliability scoring

Status: implemented and verified (2026-12-20)

Verified: `src/search/`; `tests/search_plugins.rs` — `reliability_orders_the_engine_queue`, `slow_plugin_times_out_without_blocking_the_search`, `plugin_exception_is_reported_per_engine_without_hiding_other_results`.

## Goal

Discover should prefer sources that have proven fast, reliable and productive,
so the first page of results appears sooner and slow/broken plugins stop
occupying the engine pool before the good ones. Scoring is per engine **and
per Nova category** (an anime-only engine is not "bad" at Movies, it is
irrelevant), persisted per user, and self-correcting.

## Model

Each `(engine, category)` row keeps `score` in `[0, 1]`, `samples`,
`latency_ms` (EWMA) and `updated_at`.

Per search, after an engine finishes, one outcome is scored in `[0, 1]`:

| Component | Weight | Value |
|---|---|---|
| Outcome | 0.5 | `1.0` ok · `0.35` ok with 0 results · `0.0` error or timeout |
| Speed | 0.3 | `1 - elapsed / (2 × median of the engines finished so far)` (neutral `0.5` with no median yet) |
| Yield | 0.2 | `results / (results + malformed + 1)` |

Storage update: `score = score × 0.85 + outcome × 0.15` (first sample seeds the
score), `latency_ms = 0.7 × latency_ms + 0.3 × elapsed`.

Ordering: engines are queued by score descending. Untrusted engines
(`samples < 3`) use the neutral prior `0.5` so a single lucky or unlucky search
cannot reorder the world. Every 5th search (`request_id % 5 == 0`) promotes the
lowest-scored engine to the front, so a fixed/updated plugin gets a chance to
climb back instead of being starved forever.

Adaptive timeout: a trusted engine gets
`clamp(3 × latency_ms, 5 s, DEFAULT_SEARCH_TIMEOUT)` instead of the flat 30 s,
so historically slow sources stop occupying a pool slot for the full timeout.

## Non-goals

- Changing the Nova protocol or what plugins return.
- Hard-excluding engines or hiding them from the UI.
- Cross-user or global (shared) ranking.

## Acceptance

- A slow, timed-out engine is queued behind a known-good one on the next search.
- A previously broken engine that starts answering climbs back within a few
  searches (EWMA + exploration).
- The shortest timeout applies to historically fast engines only, and never
  below 5 s.
- Scores survive a restart (SQLite `engine_reliability` table) and are visible
  in the debug state snapshot.
