# Paged result grid with infinite scroll

Status: implemented and verified

## Requirement

Render at most `RESULT_PAGE_SIZE` (20) result cards at a time. Scrolling near
the bottom of the Discover list reveals the next page; a visible
"Show more results (N left)" button does the same for keyboard/scrollbar users.
Only results inside the revealed window are queued for metadata inspection.

## Implementation

- `src/core/state.rs`: `RESULT_PAGE_SIZE = 20`, `SearchState.results_visible`
  (reset to 20 on every new search).
- `src/core/commands.rs`: `Command::SearchShowMoreResults`.
- `src/coordinator.rs`: dispatch the command to
  `AppCoordinator::reveal_more_results`.
- `src/coordinator/discover.rs`: `reveal_more_results` grows the window by one
  page (capped at `results.len()`) and re-runs
  `queue_inspections_for_results`; that function only inspects results ranked
  inside `results_visible` (still capped by `MAX_AUTO_INSPECTIONS`).
- `src/ui/search.rs`: slice the rendered entries to `results_visible`; attach a
  `ScrollHandle` to the Discover scroll container and, on wheel scrolling
  within 320 px of the bottom, reveal the next page; render the "Show more"
  button with the remaining count when more results exist.

## Acceptance

- A 500-result search renders 20 cards and stays responsive.
- Scrolling down appends the next 20 without re-running the search.
- The inspector queue grows with revealed pages, not with the whole result set.

## Comments

2026-12-19: 779-result live search rendered 20 cards, `search.show_more`
showed "757 more"; inspections stayed bounded (51 queued across three engine
stream events, not 779). `discover_pages_results_and_reveals_more` dispatches
real scroll-wheel events and asserts the grid grows 20 → more, then caps at the
result count with no button left.
