# 02 — Restart recovery and close-out

Status: resolved

## Acceptance criteria

- [x] Close the app with the download incomplete and restart against the same
      data directory.
- [x] Verify restored torrent/selection/playback state and download recovery
      to byte-identical completion.
- [x] Fix or document defects found with regression coverage where practical.
- [x] Record evidence in `docs/roadmap/testing.md`, roadmap/audits and close
      the spec.

## Comments

Live restart recovery on 2026-12-17 against the same data/config/home
directories:

- Closing the Player at 25.92 s with 2,007,832 / 2,925,336 bytes downloaded
  via Alt+F4 now logs `window close requested; shutting down` →
  `AppCoordinator shutdown starting` → `save playback position` (27.08 s) →
  `player stopped; stopping torrent session` → `AppCoordinator shutdown
  complete` → `GPUI event loop exited`, exits cleanly, and avoids the previous
  Drop/X11 BadWindow path. Fixed by registering
  `Window::on_window_should_close` in `AppView::new` to run coordinator
  shutdown while the window is alive.
- Relaunch restored the saved torrent (`saved_status=Downloading`,
  selected_file 0, selected_files [0], magnet redacted), restored playback
  history (`position=27.08`) and opened `source — movie.mp4` at 27.08 s
  (`[restore] ... restoring at 27.08`, `Seeking -> Playing` near 27 s).
  Download progress resumed from ~69% (2,007,832 + restored partial data) and
  reached Completed at 2,925,336 bytes. Destination SHA-256 equals source:
  `a3cdf3aec130171bcbe020a7fcdff88b9aa10e0f938c9a819561d0c9a833f99d`.
- A second launch from the completed data dir verified autoplay restore:
  `Playing` at 27.25 s → `Ended` at 44.92 s with no error; both restarts
  exited cleanly through the explicit window-close shutdown path.
- Note: one restart run received an external Space `PlaybackToggle` from the
  live desktop during buffering and paused at 27.08 s; it still verified
  restored torrent/selection/position and byte-identical completion. The
  clean follow-up restart verified autoplay through `Ended`.
- Screenshots: `/tmp/tvp_journey3/shots/09-restored_app.png`,
  `10-completed_app.png`, `10-completed-bridge.png`,
  `11-restored-playing_app.png`; data in `/tmp/tvp_journey3/part1-info.json`
  and `part2-info.json`.
- Docs updated: `docs/roadmap/testing.md`, `docs/ROADMAP.md`,
  `docs/roadmap/slices/slice-07-release.md`,
  `docs/roadmap/audits/2026-12-17-codebase-audit.md`,
  `docs/roadmap/audits/2026-12-17-master-prompt-reconciliation.md`,
  `docs/DEBUG_BRIDGE.md`.
