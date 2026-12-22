# 01 — Manager: update installed plugins from source_url

Status: resolved

## Acceptance criteria

- [x] `PluginUpdateOutcome` (`Updated` / `UpToDate`) and
      `PluginUpdateSummary` are public search types.
- [x] `update_plugin(engine)` validates the saved URL, fetches with the
      existing size/time limits, compares installed bytes, installs on change
      via the existing Nova import check, preserves enabled/installed_at, and
      returns a clear error for local-file plugins or fetch/import failures.
- [x] `update_all_from_sources()` iterates URL plugins only and returns
      updated names, up-to-date count, failed `(engine, error)` pairs and
      skipped local count.
- [x] Unit tests cover up-to-date, changed content + disabled-state
      preservation, local plugin error, and summary counts.

## Comments

Implemented in `src/search/manager.rs` (`PluginUpdateOutcome`,
`PluginUpdateSummary`, `update_plugin`, `update_all_from_sources`), exported
from `src/search/mod.rs`. Tests in `tests/search_plugins.rs` cover up-to-date,
changed bytes with disabled-state preservation, local-file errors, and mixed
update/up-to-date/404/local summaries.
