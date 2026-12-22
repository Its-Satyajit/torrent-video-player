# One Discover reveal model and matching filter wording (P2 item 18, F9)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` finding F9.
Spec: `../spec.md`.

## Scope

- Unify "Check next results" and "Show more results" into the footer reveal.
- Check newly revealed pages regardless of the auto-inspection budget.
- Make "Video torrents only" wording and behaviour agree: hide non-video,
  unavailable-metadata and not-yet-checked results, with one reveal action
  moving unchecked results out of that state.
- Keep summary and empty state truthful while results are unchecked.

## Acceptance

See `../spec.md` criteria 1–5.

## Comments

Implemented (2026-12-22):
- Unified Discover's reveal flow: removed the `Check next results` button,
  `search.inspect_more`, `SearchInspectMore` command and `inspect_more`
  handler; kept the single footer `Show more results (N results left)` action,
  which now reveals the next page and queues its checks even after the
  streaming `MAX_AUTO_INSPECTIONS` budget.
- Kept `Video torrents only` hiding non-video, unavailable and not-yet-checked
  results, with matching description `Hide results without video, unavailable
  metadata and results not checked yet.`
- Made the summary honest: `N more results not checked yet`, base
  `No video torrents yet` while checking or deferred, summary row and footer
  stay visible when unchecked results remain, and a `Results not checked yet`
  empty state replaces the false `No supported video found` claim.
- Registered `search.show_more`, `search.video_only_note` and
  `search.not_checked`; removed `search.inspect_more`.
- Tests: new `discover_filters_and_one_reveal_action_stay_truthful_while_unchecked`
  UI test plus updated summary-line unit test.
- Docs updated (`UI_DESIGN.md`, audit status).
- Verified: `cargo fmt --check`, `cargo clippy --tests`, full `cargo test`,
  screenshot gate (all 10 baselines unchanged).
