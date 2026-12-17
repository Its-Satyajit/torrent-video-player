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
fixed media corpus plus design-token WCAG contrast, embedded-surface bounds, multi-file selection persistence, player-controls visibility state, failed-download resume recovery, software-renderer frame output, structured lifecycle logging/redaction, debug-bridge protocol/snapshot/registry units and automated GPUI interaction tests (`tests/debug_ui.rs`: navigation, text input/focus plus caret/selection/backspace/delete/navigation/clipboard-paste editing, settings toggles, overlay toggle/click-through, ID and coordinate clicks, torrent AwaitingSelection→Queued/Downloading→Paused→Resume UI transitions, player controls/shortcut/seek bar). `cargo test` currently runs 104 tests.

The full add-magnet → select → play-before-complete → restart UI journey above
is **not yet fully automated end-to-end**. The live X11 smoke pass in
`.scratch/gui-smoke-verification/` covers launching the window, local playback,
embedded video and keyboard controls, and the GPUI debug bridge
(`docs/DEBUG_BRIDGE.md`) provides scripted inspection/interactions/screenshots
for further automation; the restart journey remains a manual checklist against
this document. Live debug-bridge verification on 2026-12-17 (X11, 1100x760
window) covered UI tree/state/logs/errors, ID and coordinate clicks, typing,
keyboard toggle, redacted input values, 1100x760 PNG screenshot capture and a
`Ctrl+Shift+D` overlay screenshot; the release binary contained no bridge
strings and created no debug socket even with `TVP_DEBUG_SOCKET` set.

Release verification performed 2026-12-17 (packaged binary, isolated HOME/XDG):

- `./scripts/package-linux.sh` rebuilt the archive from the committed
  `Cargo.lock`; extraction/install to a temporary prefix matched the built
  binary, `desktop-file-validate` passed, `ldd` resolved system
  `libmpv.so.2`, and the packaged binary played video under X11.
- A seeded v2 SQLite database launched through the packaged binary migrated
  to schema v4 with settings and torrent rows preserved.
- Live X11 playback had an active PipeWire sink-input (`application.name =
  "mpv"`), window resize updated the embedded surface (1100x760 → 900x650),
  and `f`/Escape toggled fullscreen (1920x1080) and restored the window while
  playback continued.
- Native Wayland (`TVP_FORCE_WAYLAND=1`, KDE Plasma Wayland) now plays video
  through libmpv's software render API into GPUI images: a local MP4 opened
  with no backend error, animated test-pattern frames painted inside the GPUI
  window with no X11 child surface, and player controls auto-hid after 3 s of
  playback. Pointer motion inside the app window revealed the hidden controls
  and they hid again after 4 s stationary. Playing an H.264/AAC fixture produced
  an active PipeWire sink input (`application.name = mpv`, non-corked, unmuted,
  100% volume, `media.name = "tvp_wl_audio.mp4 - mpv"`). X11/XWayland remains
  preferred when `DISPLAY` is set.
- A/V lip-sync measured with a 60 s fixture embedding a per-frame barcode,
  white border flashes and 2 kHz beeps every second (screenshots decoded the
  frame timecode against an X11 wallclock overlay; audio capture used PipeWire
  monitor + `framecrc` PTS). Offset: **~+36 ms** (audio after video) under X11
  and **~−14 ms** (audio before video) under native Wayland software rendering,
  within the ~±20–30 ms measurement resolution and lip-sync tolerance.
- Library with a larger seeded list (100 history entries + 50 torrents)
  rendered, navigated to Library and scrolled through seeded entries under
  X11 without crash or visible stall.
- Project licence settled as GPL-2.0-or-later; `LICENSE` is included in the
  release archive and `cargo metadata` reports the licence.
- UI shell refresh verified under X11: sidebar labels/icons, palette pixel
  values, seeded History entries and Continue action opening the Player, plus
  fullscreen toggle; archive re-packed with font/icon licence notices under
  `share/licenses/`.
- Layout refinement verified under X11: embedded surface geometry 216,0 884x656
  windowed and 0,0 1920x976 fullscreen (controls remain visible), and Library
  renders seeded torrent/local entries as a wrapping media-card grid.
- Multi-file selection verified by manager and coordinator integration tests
  (two selected files downloaded with verified bytes, unselected file absent,
  restart restore, SQLite flags) and a live X11 Torrent Details check
  (two videos toggled to SELECTED/Deselect with updated totals).
- Player controls auto-hide verified under X11: playing collapses controls and
  expands the video child surface (656 -> 760 high), pointer movement over the
  embedded video or GPUI sidebar reveals them (760 -> 656), pause keeps them
  visible, and resume hides them after 3 s. Under forced native Wayland the
  X11 pointer poll is skipped and controls auto-hide after 3 s of software-
  rendered playback; moving the pointer inside the app window revealed the
  hidden controls and holding still for 4 s hid them again.
- True mid-transfer disk-full was fault-injected with an `LD_PRELOAD` shim
  returning `ENOSPC` on `pwritev`/`pwrite64` writes under the download
  directory after 1,000,000 bytes of a 2,508,269-byte torrent. The torrent
  entered Failed state with `ENOSPC: No space left on device`, 866,634 bytes of
  partial data remained on disk, and after disabling the shim the Resume
  action re-added the errored torrent and completed all 2,508,269 bytes
  identically. Resume previously left the torrent Failed; fixed in coordinator
  recovery and covered by `resume_recovers_failed_torrent_with_errored_handle`.

Manual/fault-injection checks still required:

- Full GPUI end-to-end torrent journey (add magnet -> select -> play before
  completion -> restart) remains a manual checklist against this document; the
  live X11 pass covers local playback and keyboard controls.
- None for storage: true mid-transfer `ENOSPC` and recovery were fault-injected
  (above), and the automated tests cover deterministic blocked-path and
  read-only-directory storage errors.
- None for licensing: project licence is now GPL-2.0-or-later (`LICENSE`),
  with the mpv decision recorded in `docs/LICENSE-AUDIT.md`.

---

[← Back to roadmap index](../ROADMAP.md)