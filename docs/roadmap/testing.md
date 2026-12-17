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
fixed media corpus plus design-token WCAG contrast, embedded-surface bounds, multi-file selection persistence, player-controls visibility state, failed-download resume recovery, software-renderer frame output, structured lifecycle logging/redaction, debug-bridge protocol/snapshot/registry units and automated GPUI interaction tests (`tests/debug_ui.rs`: navigation, text input/focus plus caret/selection/backspace/delete/navigation/clipboard-paste editing, settings toggles, overlay toggle/click-through, ID and coordinate clicks, torrent AwaitingSelection→Queued/Downloading→Paused→Resume UI transitions, player controls/shortcut/seek bar). `cargo test` currently runs 106 tests.

The full add-magnet → select → play-before-complete → seek/buffer → close →
restart UI journey was verified live on X11 on 2026-12-17 using the GPUI debug
bridge (`docs/DEBUG_BRIDGE.md`) in the debug build against a local tracker and
throttled seeded torrent (120,000 B/s, 45 s H.264/AAC fixture). Evidence in
`.scratch/gpui-torrent-journey/` and `/tmp/tvp_journey3/`: clipboard-pasted
magnet resolved metadata; selection and throttled download started; playback
began with 205,592 / 2,925,336 bytes downloaded and animated composited frames
(frame diff 9.40, 98.9% non-black); seeking +20 s into a missing region showed
`Seeking` → `Playing` → `Buffering — waiting for torrent pieces...` → `Playing`
and resumed animated frames; partial disk data was present; Alt+F4 performed
explicit orderly shutdown; restart restored torrent/selection/playback at
27.08 s, resumed the download and completed 2,925,336 bytes with SHA-256
matching the source (`a3cdf3ae…`); a follow-up launch autoplayed from the
restored position to `Ended`. The live X11 smoke pass in
`.scratch/gui-smoke-verification/` additionally covers the window, local
playback, embedded video and keyboard controls. Live debug-bridge verification
on 2026-12-17 (X11, 1100x760 window) also covered UI tree/state/logs/errors, ID
and coordinate clicks, typing, keyboard toggle, redacted input values,
1100x760 PNG screenshot capture and a `Ctrl+Shift+D` overlay screenshot; the
release binary contained no bridge strings and created no debug socket even
with `TVP_DEBUG_SOCKET` set.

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
- Full GPUI end-to-end torrent journey verified live on 2026-12-17 under X11
  (debug build via debug bridge, local tracker + throttled seeder): magnet
  clipboard paste → metadata resolve → select video → throttled download →
  play before completion with animated frames → seek into missing region
  showing `Seeking`/`Buffering` → resume → clean Alt+F4 shutdown → restart
  restoring torrent/selection/playback at 27.08 s → byte-identical completion
  (SHA-256 `a3cdf3aec130171bcbe020a7fcdff88b9aa10e0f938c9a819561d0c9a833f99d`)
  and clean exit. Defects found and fixed: window close now runs explicit
  coordinator shutdown via `Window::on_window_should_close`; non-fatal mpv
  error logs (such as an unavailable audio device while video plays) no longer
  set `player.error`, with unit tests.

Manual/fault-injection checks still required:

- None for the Linux release path. Optional future work: GPU-accelerated
  Wayland Render API and Windows/macOS packaging are tracked in
  `docs/ROADMAP.md`; WebTorrent support remains deferred after the prototype
  recorded in ADR 0005.
- None for storage: true mid-transfer `ENOSPC` and recovery were fault-injected
  (above), and the automated tests cover deterministic blocked-path and
  read-only-directory storage errors.
- None for licensing: project licence is now GPL-2.0-or-later (`LICENSE`),
  with the mpv decision recorded in `docs/LICENSE-AUDIT.md`.

---

[← Back to roadmap index](../ROADMAP.md)