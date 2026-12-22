# Search plugin manual and automatic updates

## Goal

Let installed search plugins that were installed from a URL be updated from
their saved `source_url`:

- Manually, one plugin at a time from its card, or all URL-installed plugins
  from the Plugins screen.
- Automatically on startup and every 24 hours while the app runs, controlled
  by a persisted Settings → Search toggle.

## Problem

Plugins store `source_url` but nothing ever re-fetches it. Users must remove
and reinstall a plugin to pick up a fixed or changed upstream `.py` file, and
there is no auto-update setting.

## Scope

- `SearchPluginManager::update_plugin(engine)` downloads the saved source URL,
  compares bytes with the installed file, and installs through the existing
  Nova capabilities/import check when changed. Existing bytes are restored if
  the new file fails to import. `enabled`, `installed_at` and the source URL
  are preserved.
- `SearchPluginManager::update_all_from_sources()` checks all URL-installed
  plugins, skips local-file plugins, and returns a summary (updated names,
  up-to-date count, per-engine failures).
- Commands `SearchUpdatePlugin { engine }` and `SearchCheckPluginUpdates`.
- Plugins screen: per-card **Update** button for URL plugins, and a
  **Check for updates** header action. Results/errors show in the existing
  plugin status message.
- Settings: `plugin_auto_update` (default on), persisted in SQLite, toggle in
  Settings → Search. Startup refresh runs an automatic update pass after
  loading plugins; while running, the coordinator triggers another pass every
  24 hours.
- Automatic update failures are logged rather than shown as startup errors;
  successful automatic updates send a normal notification.
- The install field accepts multiple plugin `.py` URLs separated by commas or
  new lines (pasted multi-line lists convert line breaks to commas), shows
  one trust confirmation for the list, deduplicates repeated URLs, skips
  URLs already installed from the same source as "already installed",
  installs each remaining URL independently and reports successes and
  failures together.
- Tests, component registry and docs.

## Out of scope

- Plugin catalogs/marketplaces, version pinning, rollback UI, update channels,
  or updating plugins installed from a local file (no source URL).
- Background updates while the app is closed.

## Acceptance criteria

- [x] Manual `update_plugin` updates changed source bytes and reports up to
      date for identical bytes; local-file plugins return a clear error.
- [x] `update_all_from_sources` checks every URL plugin, skips local ones and
      reports updated/up-to-date/failed counts.
- [x] Plugins page exposes per-card Update for URL plugins and a global
      Check for updates action; status message reports the outcome.
- [x] Auto-update toggle defaults on, persists across restarts, and startup
      auto-updates URL plugins when enabled (silent when nothing changed).
- [x] Coordinator re-checks every 24 hours while running and does not run two
      automatic passes at once.
- [x] Tests, clippy, fmt, README/docs and component registry updated.
