# Plugin page bulk actions and persistent selection

## Goal

Let users manage many search plugins at once from the Plugins page without
losing their selection while searching or filtering.

## Rules

- Each installed plugin row has a selection checkbox (`plugins.{engine}.select`).
- Selection is stored independently of the current search query and filter, so
  changing the query preserves all selected plugins.
- `Select all results` adds every plugin currently displayed (matching search
  and filter) to the existing selection; it never clears earlier selections.
- Earlier selected plugins can be deselected individually when displayed or
  cleared together with `Clear selection`.
- Bulk Enable, Disable and Remove apply to every currently selected plugin,
  including plugins hidden by the current query/filter. Removing plugins uses
  the destructive-action confirmation.
- Each plugin row keeps the existing reliability `Reset score` control.
- Selected state is pruned when plugins are removed.

## Out of scope

- Selecting results across app restarts.
- Bulk reliability-score reset or bulk plugin test actions.
