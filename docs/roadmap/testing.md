# Testing strategy

Every vertical slice must have tests.

Do not leave all testing until the end.

## Test levels

### Unit tests

Test:

- Magnet validation.
- Torrent input validation.
- Video file classification.
- State transitions.
- Filesystem path validation.
- Database operations.
- HTTP Range parsing if the fallback is implemented.
- Player event conversion.

### Integration tests

Test:

- Torrent metadata resolution.
- File selection.
- Download lifecycle.
- Pause and resume.
- Stream reads.
- Arbitrary seeking.
- Cancellation.
- Missing-piece waiting.
- Playback event delivery.
- Application restart.

### End-to-end tests

Use a locally seeded torrent rather than depending on public trackers.

Build test fixtures from generated short video files.

The most important end-to-end test:

```text
Start local torrent seeder
       |
       v
Launch GPUI application
       |
       v
Add magnet
       |
       v
Resolve metadata
       |
       v
Select video
       |
       v
Start download
       |
       v
Click Play before completion
       |
       v
Verify first video frame
       |
       v
Seek to an unavailable region
       |
       v
Verify buffering
       |
       v
Make the missing piece available
       |
       v
Verify playback resumes
       |
       v
Close application
       |
       v
Restart application
       |
       v
Verify download recovery
```

Test both files with indexes near the beginning and files with metadata/indexes near the end.

The latter helps expose assumptions about sequential reads.

## Current automation status

Automated integration/unit coverage includes metadata resolution, file
selection, active-transfer pause/resume (`active_download_pause_stops_progress_and_resume_completes`),
corrupted-piece rejection, blocked/read-only storage errors, peer loss,
moov-at-end streaming, cancellation, restart recovery, playback restore,
history fallback, lazy storage/validation, queue priority, thumbnails and the
fixed media corpus. `cargo test` currently runs 75 tests.

The GPUI application journey above is **not yet automated**. The live X11 smoke
pass in `.scratch/gui-smoke-verification/` covers launching the window, local
playback, embedded video and keyboard controls; the full
add-magnet → select → play-before-complete → restart UI journey remains a
manual checklist against `docs/roadmap/testing.md`.

Manual/fault-injection checks still required:

- Audio output/synchronization, window resizing and fullscreen.
- UI responsiveness with a larger library list.
- Wayland embedding (`TVP_FORCE_WAYLAND=1`) on a native Wayland session.
- True mid-transfer `ENOSPC`/disk-full failure and recovery (the automated tests
  cover deterministic blocked-path and read-only-directory storage errors).
- Extracting/installing the release archive and upgrading over an older install;
  licence decision tracked in `docs/LICENSE-AUDIT.md`.

---

[← Back to roadmap index](../ROADMAP.md)