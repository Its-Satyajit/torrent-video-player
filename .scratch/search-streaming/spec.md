# Streaming search: fast sources first, silent failures, paged results

Status: implemented and verified (2026-12-20)

Verified: `src/search/`; `tests/search_plugins.rs` — `engines_stream_results_before_the_final_event`, `engine_concurrency_is_bounded`, `running_search_can_be_cancelled`; `tests/search_handoff.rs`.

## Problem

A Discover search fans out to every enabled qBittorrent Nova plugin. Two things
made the page feel unresponsive and made the app do far too much work:

1. **All-or-nothing search.** Every engine ran in one parallel burst, the UI
   waited for the slowest one, and only then rendered anything. 30+ enabled
   plugins meant 30+ Python processes at once — heavy on memory and the
   per-plugin timeouts compounded.
2. **Every result inspected.** Once the search finished, the metadata inspector
   was asked to resolve up to 120 torrents regardless of what the user could
   actually see, and the result grid rendered 1000+ cards in one go.

## Behaviour

- **Bounded engine pool.** At most `DEFAULT_MAX_CONCURRENT_ENGINES` (6) plugin
  processes run at once; remaining engines are queued and start as slots free
  up. A slow or hung engine never blocks the others.
- **Streamed engines.** Each engine result set is delivered to the UI the moment
  that engine finishes (`AppEvent::SearchEngineFinished`), merged with the
  already-arrived results, seed-sorted, and rendered. The fastest sources are
  visible first; the slow ones append later.
- **Silent engine failures.** An engine that errors, times out or returns
  nothing is not surfaced as an error card. It is logged (`engine=… failed …`
  and `returned 0 results`) and mentioned in a single muted note under the
  results, e.g. "2 sources didn't respond (see the app log)". The rest of the
  search is unaffected.
- **Paged results + infinite scroll.** Results render in pages of
  `RESULT_PAGE_SIZE` (20). Scrolling near the bottom (or activating the
  "Show more results" button) reveals the next 20.
- **Inspection follows visibility.** Only results inside the visible window are
  queued for metadata inspection, up to the absolute `MAX_AUTO_INSPECTIONS`
  ceiling. Revealing another page extends the window, so the inspector never
  has 1000+ torrents queued for a page showing 20 cards.

## Non-goals

- Changing the Nova plugin protocol or how plugins are installed.
- Persisting partial search results across restarts.
- Reworking the torrent inspector itself (`src/torrent/inspect.rs`).
