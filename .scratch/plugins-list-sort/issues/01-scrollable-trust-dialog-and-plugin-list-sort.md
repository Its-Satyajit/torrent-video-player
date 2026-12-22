# 01 — Scrollable trust URL list and sortable plugin list

Status: resolved

## Acceptance criteria

- [x] Large URL lists scroll inside a capped list panel in the trust dialog;
      dialog stays within the window and Cancel/Install remain reachable.
- [x] Installed plugins render as a full-width single-column list, not cards.
- [x] Sort control offers Name, Updated and Reliability; default Name.
- [x] Sort helper orders name ascending, updated newest first, reliability
      highest first with unscored last.
- [x] Existing stable plugin IDs remain valid; row id is `plugins.{engine}.row`
      and list is `plugins.list`.
- [x] Tests, registry, docs, fmt and clippy clean.

## Comments

Implemented in `src/app.rs` and `src/ui/search_plugins.rs`; added UI bounds
test for 60 URLs in the trust dialog, sort-control UI assertions and unit tests
for all three sort orders.
