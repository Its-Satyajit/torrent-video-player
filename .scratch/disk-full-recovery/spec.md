# Disk-full fault injection and recovery

## Goal

Verify true mid-transfer `ENOSPC` behaviour and user recovery, closing the
remaining manual fault-injection item in `docs/roadmap/testing.md`.

## Scope

- Fault-inject `ENOSPC` on writes into the download directory after partial
  progress, without modifying production code.
- Confirm the torrent surfaces a clear failure state/error and partial data is
  preserved.
- Free the simulated space and verify the app's recovery action completes the
  download with byte-identical output.
- Fix and regression-test any recovery defect found; record evidence in docs.

## Acceptance criteria

- [x] Mid-transfer `ENOSPC` leaves the torrent in Failed state with a readable
      disk-full error and partial progress preserved.
- [x] Removing the fault and using the app's recovery action completes the
      download with verified bytes.
- [x] Any defect found is fixed and covered by an automated test.
- [x] Verification evidence recorded in the roadmap/audit docs.
