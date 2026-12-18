# 08 — Compatibility test suite

Fixture plugins: minimal valid, multiple categories, magnet result, direct
torrent URL, custom `download_torrent()`, missing optional metadata, Unicode
names, `|` in title, raising exception, unsupported import, timeout, malformed
file. Plus real community plugins from the qBittorrent wiki list.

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
