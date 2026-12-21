# 03 — Virtualize the Downloads list

Status: done

## Problem

`AppView::render_downloads` (`src/ui/downloads.rs`) clones every torrent and
renders every active and completed row with `.children(rows.into_iter().map(|t|
self.render_download_row(...)))` — no list virtualization.

`tests/frame_budget.rs` with 500 completed torrents: **103.88 ms p50 draw per
frame** (~0.2 ms/row); 30 rows ≈ 6 ms. Every hover/scroll/redraw on Downloads
pays it. See `../spec.md`.

## Fix direction

- Reuse the `list` / flattened-row pattern already used by Library and
  Discover (`render_library` / `render_search`): build a flat `DownloadsRow`
  model (section headers + active/completed rows) and render only the visible
  range; keep the filter tabs and density toggle behaviour.
- Stop cloning every torrent up front: derive the visible row list from
  `&TorrentView` references (or cache it behind a fingerprint like
  `library_data_cached` if needed).

## Acceptance

- `tests/frame_budget.rs` static downloads with 500 torrents: draw p95 ≤ 3 ms
  (was 106 ms); a screenful renders < 40 rows in the a11y snapshot (add a
  debug_ui assertion like `library_renders_only_the_visible_rows_of_a_large_collection`).
- Existing downloads debug_ui tests and screenshot baselines still pass.

## Comments

Implemented a flat `DownloadsRow` model (section headings + torrent rows) and a virtualized `gpui::List` backed by `ListState`. Filtered/sorted torrents are cached in `AppView::downloads_view_cache` keyed by a new `AppCoordinator::downloads_fingerprint()` + status filter, avoiding per-frame clones; expanded options/errors/density changes remeasure the list. Row wrappers preserve the existing bordered/rounded section styling (03-downloads screenshot matches baseline 0.000%). Added `downloads_list_renders_only_visible_rows_of_a_large_collection` (240 torrents renders <40 rows and scrolls) and `row_model_puts_section_headings_around_torrent_rows`. `frame_budget` static downloads (500 torrents) went from 103.88/106.09 ms p50/p95 to ~2.7–3.0 / 3.0–3.5 ms (dev and release); this is on par with Home/Library on the test platform.
