# Open plugin folder in file manager

Status: Done

Spec: `../spec.md`.

## Comments

Implemented:
- `src/ui/search.rs`: `open_in_file_manager(&Path)` (checks the directory
  exists, uses `xdg-open` / `open` / `explorer`) plus missing-path unit test.
- `src/coordinator.rs`: `search_plugins_dir()` returns the manager's
  `search/nova3/engines/` directory.
- `src/ui/search_plugins.rs`: `Open folder` ghost button
  (`plugins.<engine>.folder`) with plugin-specific aria label and tooltip;
  errors go to the existing error notification.
- `src/ui/component_registry.rs`: dynamic `plugins.<engine>.folder` button.
- `tests/debug_ui.rs`: `plugin_row_opens_its_folder_and_reports_missing_folder`
  verifies presence, label, compact bounds, missing-folder error notification;
  existing plugin row test asserts the button stays inside the row.
- `docs/SEARCH_PLUGINS.md`: documents the button and engines directory path.
