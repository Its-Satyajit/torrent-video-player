# Open plugin folder from an installed plugin row

Small usability feature requested before the next P1 item: some plugins need
their downloaded `.py` file edited or a JSON file created alongside it, so
each installed plugin row needs a button to open its folder in the system file
manager.

## Behaviour

- Add a ghost **Open folder** button (`plugins.<engine>.folder`,
  `LucideIcon::FolderOpen`) to each plugin row's action strip.
- The accessible label names the plugin (`Open plugin folder for <name>`) and
  the hover tooltip explains the purpose (`Open the plugin folder to edit
  files or add a JSON config`).
- Clicking opens the app's `search/nova3/engines/` directory (where installed
  plugin `.py` files live) using the platform file manager:
  - Linux: `xdg-open <dir>`
  - macOS: `open <dir>`
  - Windows: `explorer <dir>`
- The helper validates the path is an existing directory and returns a clear
  error; failures are reported through the existing error notification banner.
- No new assets, network calls, plugin links or plugin-bundling behavior.

## Files

- `src/ui/search.rs`: `open_in_file_manager(&Path)` helper beside
  `open_in_browser`, and unit test rejecting a missing directory.
- `src/coordinator.rs`: `search_plugins_dir()` exposing the manager's engines
  directory.
- `src/ui/search_plugins.rs`: Open folder button in the row actions.
- `src/ui/component_registry.rs`: dynamic `plugins.<engine>.folder` entry.
- `tests/debug_ui.rs`: button presence/label/bounds and missing-folder error
  notification test.
- `docs/SEARCH_PLUGINS.md`: mention the row action and engines path.

## Acceptance

1. Every installed plugin row has `plugins.<engine>.folder` with label
   `Open plugin folder for <name>` and visible text `Open folder`.
2. Clicking with an existing folder invokes the platform opener with the
   engines directory; the folder containing the plugin `.py` files is opened.
3. Clicking when the folder is missing reports an error notification and does
   not panic.
4. Button stays visible and inside the row at desktop and 600×900 compact.
