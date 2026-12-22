# 01 — Category-aware auto-disable after reliability training

Status: implemented and verified

## Acceptance criteria

- [x] Manager returns auto-disabled candidates using per-category rules and
      persists `enabled = false`.
- [x] Coordinator applies auto-disable after finished, non-cancelled searches
      when the setting is on, and reports a clear message.
- [x] Settings adds `Auto-disable unreliable plugins` (default on), persisted.
- [x] Tests cover reliability thresholds, category-specific protection,
      undeclared category rows ignored, legacy rows ignored, coordinator search
      end-to-end and settings round-trip/UI.
- [x] Docs, registry, fmt, clippy and tests updated.

## Comments

Implemented: `Reliability::protects_from_auto_disable`,
`SearchPluginManager::auto_disable_unreliable_plugins` (evaluate only `all` +
declared categories, ignore legacy/undeclared rows, require 5 samples and
<30% aggregate, let any supported category with 3+ samples and 30%+ protect),
coordinator hook after finished non-cancelled searches when
`plugin_auto_disable` is on, persisted setting/UI toggle/registry/debug
snapshot, and docs/README updates. Verified with unit + integration tests in
`src/search/reliability.rs`, `tests/search_plugins.rs` (thresholds,
persistence, category protection, ignored rows, coordinator end-to-end,
setting off, cancelled search) and `tests/media_pipeline.rs` /
`tests/debug_ui.rs` settings round-trip and UI.
