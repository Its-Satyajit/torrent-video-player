# 05 — Torrent handoff

- Magnet results go to the existing torrent engine.
- Other links go through `nova2dl.py` (plugin `download_torrent()` or
  `helpers.download_file()`), then validate the `.torrent` before ingestion.
- Play/Stream forces playback; Add to Library ingests without autoplay.
- Existing resolve → video detection → streaming pipeline unchanged.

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
