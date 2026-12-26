# Testing

How the project is tested and which suite proves what. This document owns the
test strategy, the command list and the media pipeline suite; broader roadmap
process lives in [`../roadmap/testing.md`](../roadmap/testing.md), screenshots
and the debug bridge in [`DEBUG_BRIDGE.md`](../DEBUG_BRIDGE.md) and
[`CI.md`](../CI.md).

<!-- migrated from docs/MEDIA.md "Testing" -->
## Testing

- Unit tests: `media::*` (including provider adapters, availability parsing,
  candidate scoring/evidence), `search::organize`, `media::external`,
  `search::results` (dedupe), `coordinator::discover` (subtitle validation,
  unavailable magnet, provenance/user corrections, episode-title scoping,
  availability state).
- Integration: `tests/media_pipeline.rs` (6 tests, real torrent engine,
  seeder, headless mpv): mixed-content torrent confirmed → played → poster
  fetched/validated → external subtitle fetched/selected → delay/font size;
  software-only torrent excluded and refused; preferred-language auto
  selection and disabled subtitles; embedded subtitle track auto selection;
  category/poster corrections surviving restart and torrent removal; settings
  round trip. Plus an ignored real-VobSub smoke test
  (`real_vobsub_pair_is_detected_fetched_with_companion_and_selected`): given
  `SWARMIO_VOBSUB_SAMPLE_IDX` pointing at a real `.idx` with sibling `.sub`, it
  verifies the pair folds into one asset, both files are fetched byte-exact to
  `<data_dir>/subtitles/` with matching base names, and mpv selects the
  external VobSub track. Verified against the FFmpeg sample
  `sub/VOB/X.The.Movie.DVDivX-SChiZO.idx/.sub` (sample not committed).
- External metadata integration:
  `tests/external_metadata.rs::external_metadata_enriches_movie_and_uses_validated_external_poster`
  runs the coordinator against a local TMDB-compatible mock server: disabled
  by default; enabling via `Command::SaveSettings`; lookup request carries the
  key/title/year; weak candidate ignored and confident match accepted; title,
  genres, overview, provider/id persisted; configured external poster
  downloaded, validated (300×450) and chosen as the automatic poster.
- Provider expansion integration (`tests/providers.rs`): mock TMDB/TVmaze/
  AniList/OMDb server covering cache reuse, fallback order, quota/retry
  accounting, 429 `Retry-After`, malformed/provider error classification,
  GraphQL errors, keyless opt-in and disable-clears-cache, legacy
  `providers.json` compatibility, redaction/0600 permissions, backup exclusion,
  alternate-title/season/absolute-numbering matching, and streaming
  availability (region caching, key requirement, attribution).
- GPUI interaction test: `discover_filters_media_library_and_content_settings_ui`
  in `tests/debug_ui.rs`.
- Live verification: local fixture torrent served over HTTP + a local seeder
  and tracker, installed through the real plugin URL/trust flow and inspected
  (`Movie · Feature film · 2023 · 1080p · confidence 70% · Subtitles: English ·
  poster.jpg · 2 other files not selected`). Played in the real player
  (`Adventure.Movie.2023.1080p.mkv`, 5 s, Completed download), clicked the
  external subtitle chip to fetch and select `English` (file written under
  `<data_dir>/subtitles/`, mpv external track selected), adjusted subtitle
  delay to 1.0 s and font size to 52, opened the Info panel (validated 300×450
  poster, classification and technical lines fully visible), opened the media
  details dialog (fits the window, Escape closes), category filter, Settings
  content section and Library poster card. Screenshots in
  an internal note: `d1-discover-confirmed.png`,
  `d2-discover-details-dialog.png`, `d3-discover-movies-filter.png`,
  `d4-library-media.png`, `d5-settings-content.png`, `d6-player-info.png`,
  `d7-library-poster.png`, `d8-media-details.png`. The fixture poster is a
  solid-colour JPEG, so the poster areas show that real blue image rather than
  a placeholder.
- Not covered end to end: VobSub `.idx/.sub` retrieval against a real VobSub
  torrent (pairing/validation unit-tested only), AVIF decoding (unsupported),
  live TMDB/OMDb/TVmaze/AniList lookups and live streaming availability.


## GPUI interaction tests

<!-- migrated from docs/DEBUG_BRIDGE.md "Running the GPUI interaction tests" -->
## Running the GPUI interaction tests

GPUI's `test-support` feature is enabled only as a dev-dependency. Tests use
the real GPUI test platform (`TestAppContext`, `VisualTestContext`,
`Window::set_a11y_forced`) rather than mocks of the UI:

```sh
cargo test --test debug_ui
```

`tests/debug_ui.rs` covers:

- structured UI tree: stable IDs, roles, labels, bounds, parent-child links,
  focus and navigation clicks;
- text input focus/value, caret/selection editing, Backspace/Delete,
  navigation, shift-selection and clipboard paste, settings toggle
  `aria_toggled` state;
- `Ctrl+Shift+D` overlay toggling, a11y-tree exclusion and click-through;
- click by stable ID and coordinate click (notification dismiss);
- real torrent metadata resolution → file select → Start → Pause → Resume
  transitions through UI buttons and Downloads screen;
- local playback in a headless mpv backend → player controls/seek bar
  `ProgressIndicator`, `space` shortcut pause, Play/Pause click resume.

Other tests: `cargo test` (search plugin compatibility suites included), protocol unit tests, logging
truncation/redaction/scoping tests, component registry tests and overlay
overflow detection.

## Running the suites

<!-- migrated from README.md "Tests" -->

```sh
cargo test
cargo test --test debug_ui        # GPUI interaction tests (debug bridge/overlay)
cargo test --test search_plugins  # qBittorrent Nova plugin compatibility
cargo test --test search_handoff  # search result -> torrent engine -> playback
cargo test --test media_pipeline   # video-only Discover, classification, subtitles, artwork
cargo test --test external_metadata # optional external metadata flow against a mock TMDB server
cargo test --test providers          # TVmaze, AniList, availability, caching/quota, redaction (mock servers)
SWARMIO_VOBSUB_SAMPLE_IDX=/path/to/sample.idx cargo test --test media_pipeline real_vobsub -- --ignored
cargo test --test ui_screenshots -- --ignored --nocapture  # render real UI pixels to target/ui-screens/
```

Community plugin smoke test (needs network and downloaded plugin `.py` files):

```sh
SWARMIO_REAL_PLUGIN_DIR=/path/to/plugins SWARMIO_REAL_PLUGIN_QUERY=ubuntu \
  cargo test --test search_plugins real_community_plugins -- --ignored --nocapture
```

Tests generate small MP4/MKV/WebM fixtures with `ffmpeg` and seed torrents on
loopback. Codec-specific tests (HEVC, AV1) skip with a message when the local
`ffmpeg` lacks the encoder. `tests/debug_ui.rs` uses GPUI's `test-support`
dev-dependency to drive the real layout/accessibility tree and input dispatch.

`tests/debug_ui.rs` proves structure, not looks. For the pixels,
`tests/ui_screenshots.rs` renders the real windows offscreen through GPUI's
headless WGPU renderer and writes PNGs to `target/ui-screens/` (home, library,
downloads, torrent details, Discover duplicates, player episodes, episode menu,
end card, plus library and Discover at 600x900 for the compact layouts). The
player shots need `ffmpeg`.

Each shot is compared with a stored baseline, so a visual change fails the run
with the changed share of pixels and the box that moved, plus a magenta mask in
`target/ui-screens/diff/`. The first run seeds the baseline; `SWARMIO_UPDATE_SCREENSHOTS=1`
accepts new pixels, and `SWARMIO_UI_BASELINE_DIR=<dir>` keeps baselines somewhere
that survives `cargo clean` (or in version control). Up to 0.2% of pixels may
differ, ignoring per-channel steps of 8/255, because anti-aliasing is not stable
across machines. A pure accent-colour change trips it at ~0.7%.

A GitHub Actions workflow exists with the same checks plus the screenshot gate,
but it is **disabled** until there is a release or the repository goes public
(`docs/CI.md` says why and when to re-enable it). Run the commands above locally
in the meantime.

## Test strategy

<!-- migrated from docs/roadmap/testing.md -->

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
an internal note and `/tmp/swarmio_journey3/`: clipboard-pasted
magnet resolved metadata; selection and throttled download started; playback
began with 205,592 / 2,925,336 bytes downloaded and animated composited frames
(frame diff 9.40, 98.9% non-black); seeking +20 s into a missing region showed
`Seeking` → `Playing` → `Buffering - waiting for torrent pieces...` → `Playing`
and resumed animated frames; partial disk data was present; Alt+F4 performed
explicit orderly shutdown; restart restored torrent/selection/playback at
27.08 s, resumed the download and completed 2,925,336 bytes with SHA-256
matching the source (`a3cdf3ae…`); a follow-up launch autoplayed from the
restored position to `Ended`. The live X11 smoke pass in
an internal note additionally covers the window, local
playback, embedded video and keyboard controls. Live debug-bridge verification
on 2026-12-17 (X11, 1100x760 window) also covered UI tree/state/logs/errors, ID
and coordinate clicks, typing, keyboard toggle, redacted input values,
1100x760 PNG screenshot capture and a `Ctrl+Shift+D` overlay screenshot; the
release binary contained no bridge strings and created no debug socket even
with `SWARMIO_DEBUG_SOCKET` set.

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
- Native Wayland (`SWARMIO_FORCE_WAYLAND=1`, KDE Plasma Wayland) now plays video
  through libmpv's software render API into GPUI images: a local MP4 opened
  with no backend error, animated test-pattern frames painted inside the GPUI
  window with no X11 child surface, and player controls auto-hid after 3 s of
  playback. Pointer motion inside the app window revealed the hidden controls
  and they hid again after 4 s stationary. Playing an H.264/AAC fixture produced
  an active PipeWire sink input (`application.name = mpv`, non-corked, unmuted,
  100% volume, `media.name = "swarmio_wl_audio.mp4 - mpv"`). X11/XWayland remains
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
