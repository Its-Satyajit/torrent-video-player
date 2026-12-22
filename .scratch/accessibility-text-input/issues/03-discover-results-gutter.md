# 03 — Discover results list keeps the page gutter and bottom padding

Status: resolved

## Acceptance criteria

- [x] Discover result rows use the same horizontal padding as the header
      (`CONTENT_PADDING_X` desktop, `CONTENT_PADDING_COMPACT` compact).
- [x] First result card's x matches `search.heading` x.
- [x] Each result row has bottom padding equal to the grid gap so rows do not touch.
- [x] The results/footer container keeps the page bottom padding.
- [x] Existing Discover layout and result tests still pass.

## Comments

`search.results_grid_wrap` now applies horizontal padding matching the header
(content) padding. Before the fix the first card rendered at x=0 on a 1100px
window while the heading was at x=36; after it the first card starts at x=36
and the grid fills the 1028px content width. `enter_submits_discover_search`
asserts the card/heading gutter match.

Result rows now carry `.pb(row_metrics.gap)` and the results column wrapping the
list plus the show-more footer uses the page's horizontal and bottom padding
(`CONTENT_PADDING_X`/`CONTENT_PADDING_Y`, compact equivalents). Tests assert
card/heading gutter match, grid right/bottom gutters, row vertical gap, and the
footer's bottom padding.
