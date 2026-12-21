# 01 — Fix infinite-scroll reveal cascade and per-frame entry cloning

Status: done

## Scope

- Remove `SearchShowMoreResults` command execution from the `uniform_list` row
  render closure in `src/ui/search.rs` (side effect during render caused a
  per-frame reveal loop at the bottom).
- Keep wheel-at-bottom and `search.show_more` as reveal triggers.
- Avoid cloning up to `results_visible` `DiscoverEntry`s on every render; use
  the cached `Rc<DiscoverSummary>` entries directly with an entry count bound.
- Add a debug_ui regression test that a rendered grid/wheel at the bottom
  reveals pages gradually rather than all results at once.

## Comments

Removed `SearchShowMoreResults` execution from the `uniform_list` render callback; more results now reveal only via the wheel listener attached to the virtualized results list (`UniformListScrollHandle::track_scroll` + `on_scroll_wheel`) or the Show more button. Rendering shares the cached `Rc<DiscoverSummary>` directly and bounds row count by `results_visible` instead of cloning visible entries each frame. Added `discover_grid_render_never_auto_reveals_more_results` regression test; existing `discover_pages_results_and_reveals_more` passes.
