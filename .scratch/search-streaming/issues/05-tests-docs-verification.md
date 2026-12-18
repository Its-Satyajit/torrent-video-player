# Tests, docs and live verification

Status: implemented and verified

## Requirement

- Update `tests/search_plugins.rs` harness to consume streamed
  `SearchEngineFinished` events before the final `SearchFinished`.
- Add a test that engine concurrency is capped and that streamed events arrive
  before the final event.
- Add coordinator/unit coverage for the reveal window (page size and cap).
- Document the new behaviour (README + any search docs the repo keeps).
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` clean; live app check of Discover.

## Acceptance

- All tests pass; streaming test fails if concurrency bound or streaming is
  removed.
- Docs mention paged results, streamed sources and silent engine failures.

## Comments

2026-12-19: full `cargo test --all-targets` green (16 binaries), clippy
`-D warnings` clean, fmt clean. README + docs/SEARCH_PLUGINS.md updated.
Live check on the running debug build (Wayland: screenshots unavailable — the
bridge only captures on X11).
