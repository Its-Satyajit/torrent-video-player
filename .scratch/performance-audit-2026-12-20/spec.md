# Performance audit — 2026-12-20

Status: done (first pass)

## How the numbers were taken

A throwaway `tests/perf_probe.rs` (deleted again) built a realistic worst case
and timed the hot functions with `cargo test --release`. Shapes: 600 search
results with 600 inspections, 200 torrents × 12 files, 600 media items in 60
series, 400 library rows. Numbers below are release-mode, single machine, load
average ~3–8 on 12 cores, so treat them as ratios rather than absolutes. Debug
builds are roughly an order of magnitude slower, which is what a developer
running `cargo run` feels.

## What was slow

| Hot path | Cost before | Why |
|---|---|---|
| Discover screen, per frame | **2.5–3.2 ms** | `discover_summary()` re-organised every result: it cloned all 600 `SearchResult`s, and the poster lookup scanned `media_items` per confirmed entry *and* called `Path::is_file()` — 600 `stat` syscalls per frame. |
| Home / Downloads / Torrent details, per frame | **0.9–1.2 ms** | `self.coordinator.state().clone()` cloned the entire app state (all torrents, media items, results) to satisfy the borrow checker. |
| Downloads rows | 3 clones per torrent | `torrents.clone()` → filter → `.cloned()` again for active and completed. |
| Library sort, per frame | **0.30 ms** (name) | `sort_by` lowercased both names on every comparison. |
| Media grouping, per frame | **0.55 ms** | O(series × items) linear scans in `group_media_items`; stable output order had to be kept. |
| Playlist scan (player) | 0.37 ms per call | `series_playlist` built a normalised series key (two allocations) for every media item, on every call, several times per frame. |

## What changed

- `AppView::discover_summary_cached` keeps the organised view in an `Rc` and
  compares `AppCoordinator::discover_summary_fingerprint()` — a hash of results,
  inspection states, filters, the adult setting and cached poster paths — before
  reusing it. **Per-frame cost 2.5 ms → 0.08–0.2 ms**, and a recompute (only
  when something changed) dropped to ~0.9 ms because the poster lookup is now a
  single `HashMap` build instead of an O(n²) scan with filesystem checks.
  `coordinator::discover::tests::discover_fingerprint_tracks_every_input` pins
  the invalidation.
- `render_home` borrows the state instead of cloning it;
  `render_downloads` builds its status counts from the state and clones each
  torrent once instead of three times; `render_torrent_details` clones only the
  selected torrent.
- `filter_and_sort` builds each sort key once (`sort_by_cached_key`) for the
  name and size orders. **0.30 → 0.14–0.19 ms.**
- `group_media_items` indexes series and seasons in hash maps instead of
  scanning, keeping first-seen order. **0.55 → 0.49 ms** — the remainder is the
  unavoidable `MediaItem` clones.
- `series_playlist` compares series keys without allocating. **0.37 → 0.32 ms.**
- The player's episode context is cached in `AppView::episode_context_cached`,
  keyed by `AppCoordinator::media_items_fingerprint` plus the playing
  torrent/file. It used to be rebuilt from a full library scan at four call
  sites per frame (overlays, transport, episodes menu, up-next arming): ~0.32 ms
  each at 600 episodes, so up to ~1.3 ms per frame, now ~0.1 ms of hashing.
- `persist_torrent` asks the database `EXISTS(SELECT 1 …)` instead of loading
  and cloning the whole `torrents` table on every status save.
- `AppView::media_library_cached` keeps the grouped media library behind an
  `Rc` keyed by the media-library fingerprint. Home used to group the whole
  library twice per redraw (~0.5 ms each with 600 items); `filtered_media_view`
  now borrows the cached view and clones only the rows a filter keeps.

## Known remaining costs (not worth it yet)

- The Library screen still clones every row it keeps (the filtered view owns its
  entries, ~0.4 ms for 600 items). Rendering from references — `filtered_media_view`
  returning `Vec<&MediaItem>`/`&SeriesGroup`, with per-episode query filtering
  expressed as index lists — would remove it.
- `render_search` still clones `SearchState` (0.24 ms for 600 results) because
  the card/filter helpers take `&SearchState`. Passing scalars or the borrow
  would remove it.
- `series_playlist` still clones the whole playlist whenever the cache misses
  (media library changed or the episode changed). Fine: it is no longer per
  frame.
- No allocation-free formatting anywhere in the UI, but formatting happens per
  row, not per frame per row, so it does not show up in the profile.

## Follow-up (same day): library rows and page rendering

- `render_search`: results are a `uniform_list` of card rows; the page renders
  the visible rows only (300 revealed results build under 40 cards).
- `render_library`: sections became a `list` over a flattened row model with the
  same bound (240 entries build under 40 cards); the list keeps its scroll
  position because it is only reset when the rows change.
- `AppView::library_data_cached` keeps the filtered, sorted and searched
  `LibraryData` in an `Rc` keyed by `AppCoordinator::library_view_fingerprint`
  (torrents, progress, status, history, media items) plus filter, sort and
  query, so `filter_and_sort`, `retain` and `filtered_media_view` no longer run
  every frame and the rows share one allocation.
- Discover chrome was compacted: results now start about a third of the way down
  the window instead of halfway.
