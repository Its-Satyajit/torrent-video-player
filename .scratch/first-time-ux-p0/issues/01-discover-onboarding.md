# Discover onboarding: plugin-free explanation and actionable Python panel

Status: Done

Findings: F5, F6. Plan: `../spec.md` section 1.
Constraint: no bundled/preconfigured plugins, no plugin directory links and no
example plugin URLs. Users find and supply their own plugins.

## Acceptance
- Discover "No sources connected" and the Plugins install panel/empty state
  explain that plugins are user-supplied and nothing is bundled or recommended;
  no plugin link or example URL exists in the UI.
- No plugin is installed by default and installs still require the trust
  dialog.
- Missing Python shows friendly guidance, technical detail and
  `Get Python` / `Re-check` actions on both Discover and Plugins;
  `Command::SearchRecheckRuntime` re-detects Python and updates the status.

## Comments

Implemented: plugin-free explanation copy in Discover empty state and Plugins install panel/empty state (no plugin links, example URLs or bundled engines); actionable Python panel with Get Python + Re-check on both screens; `SearchPluginManager::recheck_python`, `Command::SearchRecheckRuntime`. Tests: `search_plugins::recheck_python_redetects_the_runtime`, `debug_ui::discover_and_plugins_stay_plugin_free_and_explain_where_plugins_come_from`, `debug_ui::search_recheck_runtime_command_reports_python_status`. Note: Python recheck failure panel rendered by same component path; the missing-Python state itself was verified by copy/unit assertions and code, not by removing Python from the test machine.
