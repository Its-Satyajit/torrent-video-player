# Downloads clarity: technical details, priority, labels and filters (F14, F15)

Implementation spec for findings F14 and F15 from
[`docs/UX_FIRST_TIME_AUDIT.md`](../../docs/UX_FIRST_TIME_AUDIT.md). This is P2
item 13 of the audit's prioritized improvement plan.

## Problems

- **F14** — Downloads row → `More` opens a raw developer panel:
  `uploaded 1.0 GB` is mislabeled (`progress_bytes` is downloaded bytes),
  `state downloading`, `peers 0`, `priority 0/9` are unexplained, the 0–9
  priority stepper is only explained in tooltips, the plugin source pill
  (`Demo Engine`) has no explanation, and `More` has no chevron.
- **F15** — Toolbar `0 / 3 downloading at once` counts queued torrents as if
  they were downloading; the `Queued` filter also matches `Resolving metadata`
  and `Awaiting selection` rows whose visible badges say something else.

## Design

### F14: readable options panel with Technical disclosure

- Row `More` / `Hide options` button keeps id
  `downloads.torrent.<id>.advanced`, gets a chevron icon (down when closed, up
  when open).
- Advanced panel:
  - Priority row keeps the stepper id/labels and adds a visible one-line
    explanation: "Queue priority decides which waiting download starts first;
    it does not change bandwidth." (The existing aria label stays.)
  - Raw stats move behind a nested `Technical details` /
    `Hide technical details` toggle
    (`downloads.torrent.<id>.technical`, chevron icon), collapsed by default.
    Open state is tracked per torrent in `AppView::downloads_technical` and
    included in the row-height hash so the virtual list remeasures.
  - Technical stats panel id `downloads.torrent.<id>.technical_stats` exposes a
    single accessible label and text: `state <state> · downloaded <bytes> ·
    peers <n> · priority <p>/9`. The mislabeled `uploaded` wording is gone
    (`progress_bytes` is labelled `downloaded`).
  - Remove / Remove + delete files actions stay in the options panel.
- Plugin source pill on the row gets a tooltip: "Added from the <engine>
  search plugin" (its aria label already reads `Added from <engine>`).

### F15: toolbar counter and Queued filter

- Toolbar concurrency status becomes a registered status
  `downloads.slots`:
  - no download actively running: `Max <max> at once`;
  - otherwise: `<active> of <max> slots used`, counting only
    `TorrentStatus::Downloading` (queued downloads are not downloading).
- `DownloadsFilter::Queued` matches only `TorrentStatus::Queued`, so the filter
  matches the visible `Queued` badge; `Resolving metadata` and `Awaiting
  selection` rows stay under `All` (their own badges identify them).
- Filter tab counts follow the same exact match.

## Files

- `src/ui/downloads.rs` — filter match, slots label/status, chevron, priority
  explanation, technical toggle/panel, source tooltip, row-height hash, tests.
- `src/app.rs` — `downloads_technical` set.
- `src/ui/component_registry.rs` — `downloads.slots`, dynamic `.technical` and
  `.technical_stats`, `.advanced` description.
- `tests/debug_ui.rs` — assert slots label, technical disclosure, downloaded
  wording, source tooltip/aria and Queued filter exactness.
- `docs/UI_DESIGN.md` / audit status; re-seed any moved screenshot baselines.

## Acceptance criteria

1. Row options button is `More` with a down chevron and `Hide options` with an
   up chevron; ids unchanged.
2. Advanced panel shows a visible queue-priority explanation next to the
   stepper; priority stepper behaviour and aria labels are unchanged.
3. Technical details are collapsed by default; toggling
   `downloads.torrent.<id>.technical` reveals `downloads.torrent.<id>.technical_stats`
   reading `downloaded …` (never `uploaded`) plus state, peers and priority.
4. Source pill is explained by a tooltip naming the plugin.
5. Toolbar status reads `Max N at once` when nothing is downloading and
   `K of N slots used` when K torrents are downloading (queued torrents do not
   count).
6. `Queued` tab shows only rows whose badge is `Queued`; `Resolving metadata`
   and `Awaiting selection` rows do not appear there.
7. Existing priority, pause/resume, remove/delete and filter tests pass; fmt,
   clippy, full test suite and screenshot gate pass.
