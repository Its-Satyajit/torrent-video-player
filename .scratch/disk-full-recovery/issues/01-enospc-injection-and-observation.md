# 01 — Inject mid-transfer ENOSPC and observe recovery

Status: resolved

## Acceptance criteria

- [x] Run a coordinator/torrent session under an `LD_PRELOAD` ENOSPC shim on
      writes into the download directory.
- [x] Capture the Failed state, error message, and preserved partial progress.
- [x] Attempt the UI recovery action after disabling the shim and record
      whether it recovers.
- [x] Record any defect found as a follow-up ticket.

## Comments

Verified 2026-12-17 on the debug build with a temporary coordinator probe and an
`LD_PRELOAD` shim intercepting `pwritev`/`pwrite64` for file descriptors under
the download directory, returning `ENOSPC` after 1,000,000 bytes written.

- Fixture: 2,508,269-byte MP4, 32 KiB pieces, local seeder through
  `AppCoordinator::new_local_test`.
- Failure state: `Failed` with error `error writing to file 0
  ("movie.mp4"): error calling pwritev: ENOSPC: No space left on device`.
- Partial data preserved on disk: output length 2,508,269 bytes, 866,634
  non-zero bytes written before failure.
- Recovery before fix: `Command::ResumeDownload` returned to `Failed` with the
  same ENOSPC error (librqbit refuses to unpause an error-state handle).
  `Command::RetryTorrent` completed and produced byte-identical output.
- Defect recorded for ticket 02: Resume from the Home/Details screen must
  recover an errored torrent handle.
