# Discover clarity and result-card controls (F7, F8)

Implementation spec for findings F7 and F8 from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md).

## Problems

- **F7** — Discover's results summary reads like developer output:
  `2 confirmed video torrents from 0 sources in 0 ms`, which can contradict
  the toolbar's enabled-source count and does not say plainly whether the
  search worked. Toolbar copy `1 of 1 source enabled` is also stiff.
- **F8** — Result cards use an unexplained `×2` duplicate badge with no
  tooltip, poster icon buttons (`ⓘ`, `↗`) have no hover tooltips, button
  labels `Stream` and `Add` are ambiguous (`Add` starts downloading without
  playing), and `Seeds` / `Leech` are unexplained jargon.

## Scope / design

### F7: plain, consistent search status

- Add `discover_summary_line(search, summary)` in `src/ui/search.rs` and use it
  for `search.inspect_progress`:
  - Base phrase:
    - cancelled: `Search cancelled` (plus `· N video torrents found` when N > 0)
    - confirmed > 0: `N video torrent(s) found`
    - confirmed == 0 and checking > 0: `No video torrents yet`
    - otherwise: `No video torrents found`
  - Diagnostic clauses joined with ` · `: checking video contents (`done/total`),
    `N without video`, `N metadata unavailable`, `N adult results hidden`,
    `N not checked yet`.
  - Never include an engine/source count or elapsed milliseconds.
- Toolbar enabled-source count copy (`source_count_label`) becomes:
  - all enabled: `1 source enabled` / `N sources enabled`
  - partially enabled: `1 of 2 sources enabled`
  - Give the label a stable id `search.source_count` (`Role::Status`).
- Keep `search.inspect_more` ("Check next results") and existing filter
  behavior unchanged (F9 is a separate item).

### F8: clear card controls, badges and stats

- Duplicate badge shows visible text `N uploads` (e.g. `2 uploads`), keeps the
  copy icon, has hover tooltip and accessible label
  `N uploads — likely the same release as N-1 other result(s)`. Both duplicate
  cards remain separate and playable.
- Poster icon buttons (`View details`, `Open source page`) get hover tooltips
  matching their accessible labels; `image_action` always attaches
  `tooltip_text`.
- Result actions are renamed and explained:
  - `Stream` → **Play now** (`search.result.<i>.play`, aria label and visible
    label `Play now`), tooltip `Play now: start watching right away`.
  - `Add` → **Add to library** (`search.result.<i>.library`, aria label and
    visible label `Add to library`), tooltip
    `Add to library: download without playing`.
  - Add a visible muted hint under the results summary, id
    `search.results_hint`: `Play now starts playback right away · Add to
    library downloads without playing.`
- Stat labels `Seeds` / `Leech` become `Seeders` / `Leechers` with hover
  tooltips (`People sharing this torrent` / `People downloading this
  torrent`).

## Files

- `src/ui/discover_card.rs` — duplicate badge label/tooltip, image action
  tooltips, action labels + tooltips, stat labels/tooltips.
- `src/ui/search.rs` — summary helper, source count label, results hint,
  `search.source_count` component.
- `src/ui/component_registry.rs` — add `search.source_count`,
  `search.results_hint`; update play/library/desc descriptions.
- `tests/debug_ui.rs` — update duplicate badge label expectation; add
  regression tests for F7/F8 including narrow layout.
- `docs/UX_FIRST_TIME_AUDIT.md`, `docs/UI_DESIGN.md` — mark F7/F8 after
  verification.

## Acceptance criteria

1. Summary never contains `from N sources`, `ms`, or `confirmed video`;
   it states the plain count/status and any diagnostic clauses. It is not
   affected by `reports` being empty when sources are enabled.
2. Enabled-source label reads `1 source enabled` for one enabled source and
   `1 of 2 sources enabled` when one of two is disabled; it has id
   `search.source_count`.
3. Duplicate badge visibly reads `N uploads` and its label/tooltip says it is
   likely the same release as N-1 other result(s).
4. Poster `View details` / `Open source page` buttons have hover tooltips and
   accessible names.
5. Actions read `Play now` and `Add to library`; their tooltips and the
   `search.results_hint` line explain that Play starts playback and Add
   downloads without playing. Clicking/behaviour is unchanged.
6. Stat labels read `Seeders` / `Leechers` with explanatory tooltips.
7. Layout remains unclipped at desktop and 600×900 compact; existing Discover
   card actions/details/desc/check/state ids still work.

## Risks / regressions

- Longer `Add to library` button text must fit the narrowest grid columns; use
  compact horizontal padding and verify bounds at desktop + 600×900.
- Existing tests/assertions that rely on duplicate badge label or card sizes
  need updating; screenshot baselines `05-discover-duplicates` and
  `10-discover-compact` will change intentionally.
- Tooltips are hover-only and are not captured by the headless screenshot;
  source-level tooltip attachment is verified by code review and accessible
  labels are covered by tests.
