# 06 — Search UI

- Sidebar Search entry; query field, category chips, provider chips, progress,
  unified results with engine attribution, size, seeds/leech, date and
  Play/Stream, Add to Library, Description actions.
- Loading, no-results, no-plugins, engine-error and network-error states.
- Settings: default category + link to plugin management.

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
