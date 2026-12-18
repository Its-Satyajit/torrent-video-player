# 04 — Search execution and result parsing

- Run enabled engines (or one) for a query and category through `nova2.py`.
- Parse `link|name|size|seeds|leech|engine_url|desc_link|pub_date`:
  percent-decoding, Unicode, `-1`/missing/invalid values, empty desc_link,
  malformed records, duplicates.
- Per-engine errors, cancellation, elapsed time.

Status: done (2026-12-18)

## Verification

- `cargo test --test search_plugins` (18 tests, real Nova/Python processes) and
  `cargo test --test search_handoff` (search result -> torrent engine ->
  playback; Add to Library without autoplay).
- Live debug-bridge run: install from URL through the trust dialog, search
  with the real AcademicTorrents plugin (3 results), Play/Stream on a
  non-magnet result through `nova2dl.py` -> validated `.torrent` -> engine
  (4-file torrent), pause + remove, remove plugin.
- Community plugin smoke test results and limits: `docs/SEARCH_PLUGINS.md`.
