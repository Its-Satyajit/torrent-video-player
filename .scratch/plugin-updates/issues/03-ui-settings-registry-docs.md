# 03 — UI, settings toggle, registry and docs

Status: resolved

## Acceptance criteria

- [x] Plugins screen: per-card Update button (`plugins.{engine}.update`) for
      plugins with a source URL, and header Check for updates
      (`plugins.check_updates`).
- [x] Settings → Search: Auto-update plugins toggle
      (`settings.plugin_auto_update_toggle`).
- [x] Component registry lists new static/dynamic IDs with lookup tests.
- [x] README, docs/SEARCH_PLUGINS.md and docs/UI_DESIGN.md reflect manual and
      automatic updates; DEBUG_BRIDGE dynamic IDs updated.

## Comments

Plugins screen now shows per-card **Update** for URL plugins and a **Check for
updates** header button; Settings → Search has the **Auto-update plugins**
toggle. Registry, docs (`README.md`, `docs/SEARCH_PLUGINS.md`,
`docs/UI_DESIGN.md`, `docs/DEBUG_BRIDGE.md`) and `tests/debug_ui.rs` updated.
