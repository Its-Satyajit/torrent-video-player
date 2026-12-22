# 02 — Coordinator: manual update commands and automatic update schedule

Status: resolved

## Acceptance criteria

- [x] Commands `SearchUpdatePlugin { engine }` and `SearchCheckPluginUpdates`
      spawn background work and report through `AppEvent::SearchPluginsChanged`.
- [x] Plugins screen status message updates for in-progress/success/error.
- [x] `AppSettings.plugin_auto_update` (default true) loads/saves via
      `LibraryManager`.
- [x] Startup refresh performs an automatic update pass when enabled; changes
      notify, unchanged/failures are quiet (failures logged).
- [x] Coordinator re-checks every 24 hours while running (single in-flight
      pass) and triggers an immediate pass when the setting is turned on.
- [x] Coordinator-level test verifies manual command updates a URL plugin and
      startup auto-update updates a stale plugin.

## Comments

Added `SearchUpdatePlugin` / `SearchCheckPluginUpdates` commands and
background workers in `src/coordinator.rs`, persisted `plugin_auto_update`
(default true) via `LibraryManager`, startup auto pass, and a 24-hour periodic
pass guarded by `auto_plugin_update_running`; enabling the setting triggers an
immediate pass. `tests/search_plugins.rs::coordinator_auto_updates_on_startup_and_manual_command_updates`
verifies startup update and the manual command.
