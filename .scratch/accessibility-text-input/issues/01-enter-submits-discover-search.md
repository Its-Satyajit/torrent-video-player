# 01 — Enter submits the Discover search

Status: resolved

## Acceptance criteria

- [x] `enter` bound to `SearchSubmit` in the `DiscoverSearch` context.
- [x] Discover query row carries the `DiscoverSearch` context and handles
      `SearchSubmit` by calling `run_discover_search`.
- [x] Pressing Enter after typing a query in `search.query_input` sets
      `search.query`/`last_query` and runs the search (tested in `tests/debug_ui.rs`).

## Comments

Added `SearchSubmit` action (`src/app.rs`), bound `enter` in the
`DiscoverSearch` context, and put the Discover query row in that context with
an `on_action` handler calling `run_discover_search` (`src/ui/search.rs`).
`tests/debug_ui.rs::enter_submits_discover_search` types a query into
`search.query_input`, presses Enter, and verifies `last_query`/`query` and
results arrive.
