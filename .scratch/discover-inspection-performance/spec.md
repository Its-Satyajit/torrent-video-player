# Discover inspection performance and confirmed-first ordering

Status: done (2026-12-21)

## Problem

Discover slows down during streaming searches and content inspection:

- `uniform_list` row rendering in `src/ui/search.rs` executes
  `Command::SearchShowMoreResults` as a side effect whenever the last revealed
  row is built. Once the list is scrolled to the bottom this cascades every
  frame, revealing all results in one burst (observed in `app.log`: 733 results
  revealed in ~0.6 s, ~36 reveal commands at 16–50 ms intervals).
- The reveal cascade queues up to the 120-result auto-inspection cap at once.
  Inspection workers then block for 25 s on dead magnets (FIFO queue, 4
  workers), making healthy later results wait minutes for "checking video
  contents".
- The Discover default `Seeds` sort mixes checked pending rows with confirmed
  video rows by seeds alone, so newly arrived unchecked results push already
  confirmed video results down the page.

## Design

1. Remove render-time side effects from the Discover grid; reveal more only on
   explicit wheel-at-bottom or the Show more button. Keep confirmed order stable
   and stop cloning the visible entry list every frame (use the cached summary).
2. In default `Seeds` sorting, group confirmed video results first (sorted by
   seeds), then checking/pending results (sorted by seeds), then checked
   non-video/unavailable/deferred results when shown.
3. Speed up inspection:
   - priority queue (highest seeds first; user-requested inspection first) so
     later high-seed results jump ahead of queued low-seed jobs;
   - raise inspection workers from 4 to 8;
   - lower inspection timeout from 25 s to 12 s so dead magnets do not hold
     workers for the full 25 s.

## Tests

- UI regression test: scrolling to the bottom reveals at most one page per
  wheel/render; rendering the grid never cascades `SearchShowMoreResults`.
- Sorting unit tests: confirmed entries stay above higher-seeded pending rows;
  confirmed entries remain seed-ordered; pending before non-video when shown.
- Coordinator queue tests: priority ordering (seeds, on-demand first), worker
  count and timeout constants; existing inspector tests still pass.

## Tickets

- [x] `issues/01-infinite-scroll-and-render.md`
- [x] `issues/02-confirmed-first-seeds-sort.md`
- [x] `issues/03-inspection-queue-speed.md`
