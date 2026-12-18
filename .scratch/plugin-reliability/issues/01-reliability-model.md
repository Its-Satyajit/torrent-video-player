# Reliability model and scoring unit

Status: implemented and verified

## Requirement

`src/search/reliability.rs` owns the score: neutral prior, EWMA update from one
outcome, ordering key, adaptive timeout. Pure functions, no I/O, unit tested.

## Acceptance

- `Reliability::neutral()` scores 0.5 with 0 samples.
- A timeout/error outcome lowers the score; a fast, productive outcome raises it.
- Score stays inside `[0, 1]`; a single outcome cannot swing it more than 15%
  after the first sample.
- `ordering_key()` returns the neutral prior while `samples < 3`.
- `timeout(default)` is `clamp(3 × latency, 5 s, default)`; the neutral row
  keeps the full default timeout.

## Comments

2026-12-19: `src/search/reliability.rs` with unit tests for cold start,
failure/success direction, the 15% EWMA bound, untrusted ordering keys, the
timeout clamp (5 s floor, default ceiling) and median latency.
