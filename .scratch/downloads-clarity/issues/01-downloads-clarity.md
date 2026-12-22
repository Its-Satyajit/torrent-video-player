# Downloads clarity: technical details, priority, labels and filters (F14, F15)

Status: Done

Source: `docs/UX_FIRST_TIME_AUDIT.md` findings F14, F15.
Spec: `../spec.md`.

## Scope

- Fix the `uploaded` → `downloaded` mislabel and move raw stats behind a
  Technical details disclosure.
- Explain queue priority visibly, add chevrons to More/Hide options, add a
  tooltip to the plugin source pill.
- Fix the concurrency counter to count only downloading torrents and use
  `Max N at once` / `K of N slots used`.
- Make the Queued filter match only `Queued` rows.
- Update registry, tests, docs and screenshot baselines.

## Acceptance

See `../spec.md` criteria 1–7.

## Comments

Implemented (2026-12-22):
- `src/ui/downloads.rs`: `DownloadsFilter::Queued` matches only
  `TorrentStatus::Queued`; `slots_label` + `downloads.slots` status show
  `Max N at once` / `K of N slots used` counting only downloading torrents;
  `More`/`Hide options` uses a chevron; advanced panel explains queue priority,
  moves raw stats behind `Technical details` (`downloads.torrent.<id>.technical`,
  `downloads.torrent.<id>.technical_stats`) with `downloaded` instead of
  `uploaded`; plugin source pill gets a tooltip; row-height hash includes the
  technical set; unit test for filter and slots label.
- `src/app.rs`: `downloads_technical` set.
- `src/ui/component_registry.rs`: `downloads.slots`, dynamic `.technical` /
  `.technical_stats`, updated `.advanced` description.
- Tests (`tests/debug_ui.rs`): slots label, chevron labels, collapsed technical
  stats, downloaded wording, source aria label, Queued filter exactness.
- Docs updated (`UI_DESIGN.md`, audit status).
- Verified: `cargo fmt --check`, `cargo clippy --tests`, full `cargo test`,
  `cargo test --test ui_screenshots -- --ignored --nocapture`.
