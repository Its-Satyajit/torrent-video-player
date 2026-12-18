# 07 — Security documentation

- `docs/SEARCH_PLUGINS.md`: trust model, what the process isolation does and
  does not provide, per-OS isolation options (Linux bwrap/Landlock/seccomp,
  macOS sandbox-exec, Windows AppContainer/job objects) and their status.
- README/DEBUG_BRIDGE ids and docs updates.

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
