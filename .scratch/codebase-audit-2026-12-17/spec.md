# Codebase audit remediation — 2026-12-17

## Goal

Close the missing, partial and broken behaviour found in the whole-codebase audit
against the roadmap, slice specs and ADRs, and keep the docs honest about the
remaining work.

Full findings: [docs/roadmap/audits/2026-12-17-codebase-audit.md](../../docs/roadmap/audits/2026-12-17-codebase-audit.md).

## User journeys fixed

1. A fresh clone builds a reproducible locked release archive.
2. Adding a torrent does not touch, preallocate or truncate unrelated files, and
   invalid torrent paths fail before any filesystem side effect.
3. A user who disabled resume-on-start can reopen the app without downloads
   starting; queued or downloading torrents restore paused.
4. Resume/Retry on a failed torrent recovers its source instead of leaving it
   stuck Queued.
5. Removing a torrent with files kept, or failing to re-resolve its source on
   restart, does not strand completed videos: History can still play the file.
6. Closing the window performs orderly shutdown and saves playback position.
7. Removing a torrent while metadata is still resolving cancels it cleanly.

## Scope

P1 tickets 01–06 and cancellation ticket 07. P2/P3 tickets 08–11 record the
remaining UX, testing, lint and documentation debt for follow-up.

## Acceptance criteria

- [x] Each P1 ticket's acceptance criteria pass with automated tests.
- [x] `cargo test` and `cargo build` stay warning-free.
- [x] Roadmap/slice docs and the audit report show accurate status.

## Comments

P1 tickets 01–06, cancellation 07, UX/clippy tickets 08, 09, 11 and test/docs ticket 10 are resolved. Full `cargo test` (76 tests), `cargo build` and clippy pass; full GPUI E2E and future Render API Wayland support remain documented manual/future items; disk-full was later fault-injected and fixed in `.scratch/disk-full-recovery/`.
