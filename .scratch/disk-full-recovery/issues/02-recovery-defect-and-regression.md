# 02 — Fix recovery defect and add regression test

Status: resolved

## Acceptance criteria

- [x] Fix the recovery defect found by ticket 01.
- [x] Add an automated regression test covering failure then recovery.
- [x] Record manual ENOSPC evidence in roadmap/testing/audit docs.

## Comments

- Fixed `AppCoordinator::resume_download` in `src/coordinator.rs`: when the
  engine maps to `TorrentStatus::Failed` (fatal error state) or no handle
  exists, it delegates to `retry_torrent` to re-add from the source reference
  and resume. `enforce_queue` can no longer try to unpause an error-state
  handle.
- Re-ran the manual ENOSPC probe with `Command::ResumeDownload`: after
  disabling the shim it reached `Completed` with 2,508,269 / 2,508,269 bytes
  and byte-identical output; the Retry path also remains verified.
- Added automated regression test
  `resume_recovers_failed_torrent_with_errored_handle` in
  `tests/failure_flows.rs`: a directory blocking the output path puts the
  engine in Failed/Error state; removing it and sending `ResumeDownload`
  completes with exact bytes.
- Full suite: 91 tests passing; `cargo fmt --check`, `cargo clippy
  --all-targets -- -D warnings` clean.
- Docs updated: `docs/roadmap/testing.md`,
  `docs/roadmap/slices/slice-07-release.md`, `docs/ROADMAP.md`, and the
  codebase-audit / master-prompt-reconciliation audits.
