# 02 — Instrument app lifecycle and document log path

Status: resolved

## Acceptance criteria

- [x] Main/AppView log boot, platform/window mode, backend init, auto-open,
      startup restore and shutdown/panics.
- [x] Coordinator logs commands, events, torrent actions/transitions/progress,
      playback transitions, restores, errors/notices and shutdown.
- [x] README/docs describe `<data_dir>/app.log` and truncation per boot.
- [x] Full checks pass and live journey log is verified.

## Comments

Instrumented main/AppView boot, platform, backend, auto-open/restore, tick/quit;
coordinator commands, events, torrent lifecycle/progress, playback transitions,
restores, queue, errors/notices and shutdown; bridge actions and screenshots.
Docs updated (`README.md`, `docs/PACKAGING.md`, `docs/DEBUG_BRIDGE.md`). Live
debug X11 session app.log verified structured entries with `cmd-N`/`ui-N` cids
and redacted secrets; full checks passed.

### Follow-up (2026-12-17)

Window close (Alt+F4) now calls `AppCoordinator::shutdown()` from
`Window::on_window_should_close` before the platform window is destroyed, so
`app.log` records `window close requested; shutting down`, shutdown start,
position save, player/session stop and `AppCoordinator shutdown complete`
before `GPUI event loop exited`. Verified during the live GPUI torrent
journey (`.scratch/gpui-torrent-journey/`).
