# Virtual scrolling for Discover and Library

Status: in progress (Discover done, Library open)

## Symptom

With a few hundred results or library entries both pages drop frames. Every
revealed card is built, laid out and painted each frame: Discover reveals more
results as you scroll (`results_visible` grows without bound), and the Library
renders its whole collection in one `overflow_y_scroll` column.

## Approach

Let the list own its scroll and render only the rows in view, using gpui-ce 0.3's
lazy list elements:

- Discover: `uniform_list` over card rows (every card is the same height because
  the title and meta lines truncate), results area `flex_1 min_h_0` under the
  fixed header block.
- Library: `list` (`ListState`, variable row heights) over a flattened row model
  — section headers and card rows — under the fixed header block.

Both keep the page chrome (heading, toolbar, filters, summary) fixed above the
scrolling rows, and both build rows on demand from data held on the view.

## Decisions

- Card rows are built inside the lazy-list closure through
  `WeakEntity::update`, because the closure is `'static` while card builders
  need `&mut AppView` (`cx.listener` for clicks).
- Discover paging moves from "wheel near the bottom of the page" to "the
  rendered range reaches the last rows", so it works with the inner scroll.
- Rows are identified `search.results.row.<row>` / `library.row.<row>` so tests
  can assert what is on screen; card ids are unchanged.

## Tests

- Discover: seed 300 results, draw, and assert far fewer than 300
  `search.result.*` components exist; scrolling to the end still reveals the
  next page.
- Library: same shape over a large seeded library.
- Existing screenshots must keep matching (first rows visible at the same
  positions), so no baseline re-seed unless the layout legitimately moves.
