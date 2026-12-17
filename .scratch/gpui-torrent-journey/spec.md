# Full GPUI torrent journey (X11 live)

## Goal

Verify the defining end-to-end manual journey against the real GPUI
application on X11 with a locally seeded torrent and throttled download,
closing the last manual checklist item in `docs/roadmap/testing.md`.

## Scope

- Start a local seeder and HTTP tracker with a generated MP4 fixture.
- Drive the real GPUI application on X11 through add magnet → resolve
  metadata → select video → start download → play before completion → seek
  into an unavailable region → buffering → playback resumes → close → restart
  → download recovery (debug build instrumented through the development-only
  debug bridge; release packaging/playback verified separately).
- Capture screenshots/OCR and state evidence at each stage, fix or document
  defects, and update roadmap/audit docs.

## Acceptance criteria

- [x] Magnet resolves in the live UI and selecting the video starts a
      throttled download.
- [x] Play before download completion shows decoded video frames while
      progress remains below 100%.
- [x] Seeking into an unavailable region shows Buffering and playback resumes
      once the data arrives.
- [x] Closing and restarting restores the torrent, selected file and playback
      state, and the download completes with verified output.
- [x] Any defect found is fixed and regression-tested or documented.
