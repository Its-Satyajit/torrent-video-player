# Concise Discover list and status strip

Status: Done

Spec: `../spec.md`.

## Scope

- Compact list rows and skeleton rows replacing spacious cards.
- One compact status strip for summary, failed sources, and the action hint.
- Update tests and screenshot baseline for Discover.

## Comments

- Replaced the 16:9 card grid with fixed-height concise list rows and matching
  skeleton rows while keeping all existing result action/state ids.
- Collapsed failed sources, summary and action hint into one compact status
  row; details stay in tooltips/accessible labels.
- Added `discover_list_and_status_strip_are_compact_with_details_in_tooltips`;
  re-seeded 05-discover-duplicates and 10-discover-compact baselines.

- Replaced the separate footer `Show more results` bar with a compact `Show N more` action in the status strip (full remaining count stays in its tooltip/accessible label).
