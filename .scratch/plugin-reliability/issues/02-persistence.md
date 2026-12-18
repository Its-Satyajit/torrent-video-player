# Persist scores per engine and category

Status: implemented and verified

## Requirement

Migration v7 adds `engine_reliability(engine, category, score, samples,
latency_ms, updated_at, PRIMARY KEY(engine, category))`. `Database` gains
`load_engine_reliability` / `save_engine_reliability` / `clear_engine_reliability`.

## Acceptance

- Round trip through SQLite preserves score, samples and latency.
- A fresh database yields no rows (all engines use the neutral prior).
- Removing a plugin (`remove_plugin`) drops its rows.

## Comments

2026-12-19: migration v7 `engine_reliability`; `load/save/clear_engine_reliability`
+ `reliability_map` with a round-trip test. `remove()` now drops an engine's
rows and in-memory score. Schema-version assertions in persistence tests moved
to 7.
