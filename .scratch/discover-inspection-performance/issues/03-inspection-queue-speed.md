# 03 — Faster inspection queue: priority, workers, timeout

Status: done

## Scope

- Add a priority to `InspectJob` (seeds descending for automatic jobs, highest
  priority for on-demand inspection) and sort queued jobs when new jobs are
  added so later high-seed results jump ahead of queued low-seed jobs.
- Increase `MAX_INSPECTION_WORKERS` from 4 to 8 and lower `INSPECTION_TIMEOUT`
  from 25 s to 12 s.
- Document the updated inspection concurrency/timeout in `docs/MEDIA.md`.

## Comments

`InspectJob` now carries priority (seeds for automatic jobs, `USER_PRIORITY` for on-demand); `InspectionPool` keeps its queue sorted by priority with stable enqueue order. Workers increased to 8, inspection timeout reduced to 12 s, and the worker exit race (empty-pop vs active-worker decrement) was closed by decrementing under the queue lock. Added `inspection_queue_runs_user_and_high_seed_jobs_first` unit test and updated `docs/MEDIA.md`. Checks: `cargo fmt --check`, `cargo clippy --tests`, `cargo test --locked`, UI screenshot baselines.
