# 01 — Install progress, helpers.headers alias and resilient fetching

Status: resolved

## Acceptance criteria

- [x] Clicking trust immediately shows a live progress panel with done/total,
      current URL and bar; install buttons are disabled while busy.
- [x] Progress state and snapshot expose `label`, `done`, `total`, `current`
      and clear when the batch finishes.
- [x] Plugins importing `from helpers import headers` load and search.
- [x] Plugin downloads retry transient errors and race DNS addresses so a
      blackholed CDN IP does not fail an install.
- [x] Tests cover legacy helper import, transient 503 retry, coordinator
      progress lifecycle and UI progress panel.
- [x] Docs, registry, fmt and clippy clean.

## Comments

Verified the four reported `helpers.headers` plugins (cpasbien, maxitorrent,
mikan, torrent9) import with the alias, and the reported GitHub release URL for
snowfl installs through the manager after resilient fetching.
