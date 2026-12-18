# 01 — Vendor Nova 3 runtime and process runner

- Pin upstream release-5.3.1 files under `assets/nova3/` with licence headers
  and `UPSTREAM.md` (tag, commit, versions, Python requirement).
- Materialise the runtime into `<data_dir>/search/nova3/` on startup.
- Detect Python >= 3.13 (`TVP_PYTHON`, `python3`, `python3.13`, `python3.14`).
- Run scripts with separate args, isolated mode, restricted cwd/env, process
  group, timeout, cancellation, memory and output caps.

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
