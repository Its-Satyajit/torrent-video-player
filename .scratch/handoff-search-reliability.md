# torrent-video-player — search streaming + plugin reliability (2026-12-19)

## What landed (uncommitted in the workspace)

### 1. Streaming, bounded-concurrency search (`src/search/manager.rs`)
- `SearchEngineFinished` streams each engine's rows to the UI as it exits;
  `SearchFinished` still delivers the merged, deduped, seed-sorted union.
- Bounded engine pool: `DEFAULT_MAX_CONCURRENT_ENGINES = 6`, rest queued.
- Search timeout 45 s → 30 s; per-engine reliability can lower it further.
- Silent engine failures: `log_engine_report` + one muted UI note
  (`search.sources_failed`); no per-engine error cards.
- Tests: `engine_concurrency_is_bounded`, `engines_stream_results_before_the_final_event`.

### 2. Paged Discover (`src/ui/search.rs`, state/coordinator)
- `RESULT_PAGE_SIZE = 20`, `SearchState.results_visible`, `Command::SearchShowMoreResults`,
  `AppCoordinator::reveal_more_results`.
- Only revealed results are queued for metadata inspection
  (`queue_inspections_for_results` gates on rank < results_visible, capped by
  `MAX_AUTO_INSPECTIONS = 120`).
- Infinite scroll: `ScrollHandle` on the Discover container; a wheel listener
  reveals the next page within 320 px of the bottom; a "Show more results
  (N left)" button covers keyboard/scrollbar users.
- Tests: `discover_pages_results_and_reveals_more` (real wheel events),
  `failing_engine_is_a_muted_note_not_an_error_card`.

### 3. Plugin reliability scoring (`src/search/reliability.rs`, persistence v7)
- Per `(engine, category)` EWMA score in [0,1]: outcome 50 %, relative speed
  30 %, yield 20 %. `ALPHA = 0.15`, latency EWMA 0.3, neutral prior 0.5.
- Queue order = score desc; untrusted (<3 samples) use the prior; every 5th
  request promotes the weakest engine (exploration).
- Adaptive timeout `clamp(3 × latency, 5 s, 30 s)` for trusted engines.
- Persisted in `engine_reliability` (migration v7); removed with the plugin.
- Exposed in the debug snapshot as `search.reliability`.
- Plugins screen shows each engine's score: bar + percentage + sample count +
  average latency (`plugins.<engine>.reliability`), plus **Reset score**
  (`plugins.<engine>.reset_score` → `Command::SearchResetReliability`) which
  clears the rows in memory and in `engine_reliability`.
- Tests: model unit tests, persistence round trip,
  `reliability_orders_the_engine_queue` (concurrency 1 proves order).

## Verification
- Plugins page live: site_97d 31 % (2 searches, 2.8 s), aio_free 70 % (2, 20.4 s),
  apachetorrent 32 % (2, 2.6 s), eztvx 0 % (2, 30.0 s) — from the persisted DB.
- Debug bridge cannot a11y-click off-screen cards (all four plugin cards sit
  below the 760 px fold), so reset is proven by
  `plugins_page_shows_and_resets_reliability_scores` rather than a live click.
- `cargo test --all-targets` green (16 binaries), clippy `-D warnings`, fmt.
- Live debug build: 779-result search in ~20 s, 20 cards, "757 more" button,
  51 inspections (not 779), EZTVX timeout surfaced only in the log + muted note.
- Scores persisted across a restart: aio_free 0.70, apachetorrent 0.32,
  site_97d 0.31, eztvx 0.00 (2 samples each).
- Screenshots unavailable on this Wayland session (bridge captures X11 only).

## Tickets
`.scratch/search-streaming/` and `.scratch/plugin-reliability/` — all issues
`implemented and verified`.

## Next steps (not done)
- Keyboard activation of focused buttons outside the player is not bound
  (`ActivateControl` exists only in the `PlayerControl` context), so Tab+Space
  does nothing on the Plugins screen — a general a11y gap, not specific to this
  change.
- Consider overlap-aware ordering (prefer the next engine with the least
  duplicate coverage) once there are more than six sources.

---

# Added later (2026-12-19): one-file backup and restore

- `src/backup.rs` (+ `Database::snapshot_to` via `VACUUM INTO`): `.tvpbackup`
  zip = `manifest.json`, `library.sqlite3`, `plugins/*.py`,
  `artwork/*`, `torrent-state/*`. Excludes thumbnails, `search/torrents` (12 MB
  fetch cache), `search/work`, `plugin-home`, logs, WAL/SHM and downloads.
- Settings → **Data** (`settings.category.data`, `settings.section.data`,
  `settings.backup.create`, `settings.backup.restore`) with save/open dialogs.
  Restore validates the manifest, writes `pre-restore-*.tvpbackup` next to the
  file, swaps files and asks for a restart.
- Commands `BackupCreate` / `BackupRestore`; coordinator methods
  `create_library_backup` / `restore_library_backup` (extension added when
  missing, plugin reload after restore).
- Zip dep: `zip 9.10` with `default-features = false, features = ["deflate"]`.
- Docs: `docs/BACKUP.md`, README. Tickets `.scratch/backup-restore/`.
- Verified: 5 unit tests, 2 coordinator tests, 1 UI test, and an end-to-end
  restore on a copy of the real data directory (plugins + 9 media items
  identical). Real profile backup = 662 KB.
- Not done: no live drive of the OS file dialogs (not automatable here);
  restore relies on a manual app restart rather than auto-restart.
