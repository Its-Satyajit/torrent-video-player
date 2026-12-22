# One Discover reveal model and matching filter wording (P2 item 18, F9)

Implementation spec for F9 from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md).

## Problems

- Discover has two different ways to show more: the summary's
  `Check next results` button (inspects a batch of deferred results) and the
  footer's `Show more results (N left)` button (reveals the next page of raw
  results).
- The default `Video torrents only` filter says it hides "not-yet-checked
  results", while the summary counts those results as `N not checked yet` and
  offers a separate `Check next results` action next to the footer's
  `Show more results`. A search with only unchecked results can read
  `No supported video found` even though most results were never checked.

## Design

### One reveal flow

- Results are shown and checked one page at a time. The first page
  (`RESULT_PAGE_SIZE`) is revealed automatically; the footer's single
  `Show more results (N results left)` action reveals the next page and queues
  metadata checks for every newly visible result (without the automatic
  inspection cap, because the user explicitly asked for that page).
- The search-time automatic inspection cap (`MAX_AUTO_INSPECTIONS`) keeps
  protecting streamed searches from flooding the inspector; it no longer
  leaves a user-requested page unchecked.
- Remove the separate `Check next results` button, the `search.inspect_more`
  component, the `SearchInspectMore` command and `inspect_more` handler.
- Results past the revealed page stay `Deferred`; they are reported as
  `N more results not checked yet`.

### Filter wording matches behaviour

- `Video torrents only` keeps hiding confirmed non-video, unavailable-metadata
  and not-yet-checked results, and the toggle description says exactly that:
  "Hide results without video, unavailable metadata and results not checked
  yet."
- The footer's single reveal action is what moves those results out of the
  hidden/unchecked state, so the filter and summary agree instead of competing.

### Honest summary and empty state

- While anything is still checking or not checked yet and nothing confirmed is
  on screen, the summary starts `No video torrents yet` instead of
  `No video torrents found`.
- When no cards are visible but unchecked results remain, the summary row and
  the footer's `Show more results` action stay visible, and the empty state says
  the remaining results are not checked yet instead of claiming all results
  were checked with no video.

## Files

- `src/core/commands.rs`, `src/coordinator.rs`,
  `src/coordinator/discover.rs` — remove `SearchInspectMore`, page-scoped
  inspection queue.
- `src/ui/search.rs` — single footer action, copy, summary/empty-state logic,
  `search.video_only_note`, `search.not_checked`.
- `src/ui/component_registry.rs` — remove `search.inspect_more`, register
  `search.show_more`, `search.video_only_note` and `search.not_checked`.
- `tests/debug_ui.rs` — reveal/filters UI test and copy assertions.
- `docs/UI_DESIGN.md`, audit implementation status.

## Acceptance criteria

1. Only one "more results" action is rendered (`search.show_more`); there is no
   `search.inspect_more` and no `SearchInspectMore` command.
2. `Video torrents only` keeps hiding results without video, unavailable
   metadata and not-yet-checked results, and its description reads exactly
   "Hide results without video, unavailable metadata and results not checked
   yet."
3. With zero confirmed results and results still checking or deferred, the
   summary starts `No video torrents yet`, deferred results are counted as
   `N more results not checked yet`, the summary row and footer action remain
   visible when available, and the empty state does not claim all results were
   checked.
4. Revealing the next page queues checks for the newly visible results even
   after the automatic inspection cap.
5. `cargo fmt --check`, `cargo clippy --tests`, full `cargo test` and the
   screenshot gate pass.
