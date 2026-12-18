# Tests, docs and verification

Status: implemented and verified

## Requirement

- Unit tests for the model and the persistence round trip.
- A search test proving score-based ordering and the adaptive timeout.
- Docs: `docs/SEARCH_PLUGINS.md` (scoring section), README Discover paragraph.
- `cargo fmt/check`, clippy, full test suite; live app sanity check.

## Acceptance

- Suites green; removing the ordering makes the ordering test fail.
- Docs describe the score, the exploration rule, the timeout floor and how to
  reset the data (delete the rows / reinstall the plugin).

## Comments

2026-12-19: 150 lib tests + all integration suites green, clippy/fmt clean.
Scoring documented in docs/SEARCH_PLUGINS.md ("Engine reliability scoring") and
README. Reset path: reinstall the plugin or delete its `engine_reliability`
rows; scores are visible in `search.reliability` of the debug state snapshot.
