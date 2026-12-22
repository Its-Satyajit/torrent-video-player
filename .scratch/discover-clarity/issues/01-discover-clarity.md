# Discover summary and result-card clarity (F7, F8)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` findings F7 and F8.
Spec: `../spec.md`.

## Scope

- Replace developer-flavoured summary line (no source count/ms, plain status
  and diagnostic clauses) and simplify source-count copy.
- Label and tooltip duplicate badge; tooltips on poster actions.
- Rename Stream/Add to Play now/Add to library with tooltips and a results
  hint; rename Seeds/Leech to Seeders/Leechers with tooltips.
- Update registry, tests, docs and Discover screenshot baselines.

## Acceptance

See `../spec.md` criteria 1–7. Verify desktop and 600×900 layouts and run
fmt, clippy, tests and screenshot gate.

## Comments

Implemented (2026-12-22):
- `src/ui/search.rs`: `discover_summary_line` renders plain status (`N video
  torrents found`, checking/no-video/metadata/adult/not-checked clauses) with
  no engine count or elapsed milliseconds; `source_count_label` now reads
  `1 source enabled` / `N sources enabled` / `1 of 2 sources enabled` and is
  exposed as `search.source_count`; added the permanent results hint
  `search.results_hint` explaining Play now vs Add to library.
- `src/ui/discover_card.rs`: duplicate badge visibly reads `N uploads` with a
  matching tooltip/accessible label; poster icon actions get tooltips; actions
  are renamed `Play now` / `Add to library` with tooltips; Seeds/Leech become
  `Seeders`/`Leechers` with explanatory tooltips; Add padding adjusted for
  narrow cards.
- `src/ui/component_registry.rs`: registered `search.source_count` and
  `search.results_hint`; updated Play/Add/Open-source descriptions.
- Tests: `discover_summary_actions_and_duplicate_badges_are_plain_and_explained`
  (desktop + 600x900 bounds), unit tests for source-count and summary copy;
  updated duplicate badge label expectation.
- Visual verification: inspected `10-discover-compact.png` (plain summary,
  `1 source enabled`, hint, Seeders/Leechers, Play now / Add to library all
  unclipped at 600px logical width). Desktop `05-discover-duplicates.png`
  duplicate badge is covered by automated label assertions; its updated
  screenshot baseline was accepted.
- Verification: full `cargo test` (57 UI tests, 207 library unit tests, all
  suites green), `cargo clippy --locked --tests -- -D warnings`,
  `cargo fmt --check`, screenshot gate. Unverified: real Wayland/X11 hover
  tooltips (hover-only popup not captured in headless screenshots).
