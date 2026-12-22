# Plugins page list, sorting and scrollable trust dialog

## Goal

- Keep large plugin URL lists usable in the install trust confirmation dialog:
  constrain the dialog height and put the source list in its own vertical
  scroll panel so title and confirm/cancel actions remain reachable.
- Replace installed plugin cards with a single-column list of rows so details
  are easier to scan at full width.
- Add sorting for installed plugins: Name, Updated, Reliability.

## Scope

- Constrain `plugin_trust.dialog` to the viewport and add scrollable
  `plugin_trust.urls` with truncated single-line rows.
- Add `PluginsSort` state in `AppView`, sort controls
  `plugins.sort.{name,updated,reliability}` and pure `sort_plugins` helper.
- Render installed plugins as `plugins.list` with `plugins.{engine}.row` rows
  keeping all existing plugin metadata/action IDs.
- Registry, docs, debug bridge docs and tests updated.

## Out of scope

- Changing plugin installation, update, trust or persistence behaviour.
- Search result sorting or Library sorting.
