# Slice 7 - Reliability, security and distribution

**Depends on:** slices 0–6 · **Next:** -

**Implementation status:** Implemented for Linux and Windows - hardening, failure tests, packaging script and licence audit (`docs/PACKAGING.md`, `docs/LICENSE-AUDIT.md`); coverage in `tests/failure_flows.rs`, `tests/local_playback.rs`, `tests/persistence_and_coordinator.rs`. Audit fixes landed: committed Cargo.lock and lazy storage/path validation before filesystem side effects; release verification covered archive install/upgrade, X11 audio output, resize/fullscreen, native Wayland playback now uses libmpv software-rendered frames into GPUI with live-verified audio output and pointer-reveal controls, and A/V sync was measured at ~+36 ms under X11 and ~−14 ms under native Wayland software rendering (X11/XWayland remains preferred); project licence settled as GPL-2.0-or-later; true mid-transfer ENOSPC and Resume recovery were fault-injected and fixed with regression coverage (`resume_recovers_failed_torrent_with_errored_handle`); full GPUI end-to-end torrent journey verified live on X11 2026-12-17 (magnet clipboard paste → select → play before complete → seek/buffering/resume → clean Alt+F4 shutdown → restart recovery → byte-identical completion; see `docs/roadmap/testing.md` and an internal note). Window close now performs explicit orderly shutdown and non-fatal mpv log errors no longer mark playback failed. Windows is now a supported target too (2026-12-23): `scripts/fetch-mpv-windows.ps1` provisions the MSVC `mpv.lib` and `libmpv-2.dll`, `build.rs` links it and stages the DLL, `scripts/package-windows.ps1` builds the zip with the mpv licence notice, and the suite runs natively on Windows. macOS remains future work.

**User story**

As a user, I can install and use the application reliably without worrying about ordinary network, disk, and media failures.

## 1. Torrent security

Treat torrent metadata as untrusted input.

Protect against:

- Path traversal.
- Invalid filesystem paths.
- Excessively large metadata.
- Excessive file counts.
- Unexpected symbolic links.
- Invalid filenames.
- Disk exhaustion.
- File permission errors.

Never allow a torrent-provided filename to escape the configured download directory.

## 2. Network security

- Keep local streaming services bound to loopback.
- Use unpredictable session access tokens.
- Do not expose the stream API to the LAN.
- Avoid logging full magnet URIs and sensitive tracker credentials.
- Make network and peer behaviour understandable to users.

Remember that BitTorrent peer connections expose the user's IP address to connected peers.

## 3. Failure handling

Test:

- No peers.
- Tracker errors.
- Internet disconnect.
- Peer disconnect while playing.
- Disk full (fault-injected mid-transfer `ENOSPC` and Resume recovery verified
  2026-12-17; see `docs/roadmap/testing.md`).
- Corrupt torrent data.
- Invalid video.
- Unsupported codec.
- Player initialization failure.
- Player crash.
- Torrent removal during playback.
- Application termination during downloading.

A failed torrent should not crash the application.

## 4. Media compatibility

Use a fixed test corpus.

| Format | Example test |
|---|---|
| MP4 | H.264 / AAC |
| MKV | H.264 / AAC |
| MKV | HEVC |
| WebM | VP9 |
| WebM | AV1 |

Also test:

- Different resolutions.
- High-bitrate videos.
- Large files.
- Metadata located near the end of a file.
- Broken containers.

Do not claim support for a codec merely because the extension is recognized.

## 5. Packaging

Start with one supported platform during development.

After it works, extend to:

- Windows.
- Linux.
- macOS.

Verify:

- Native libmpv dependencies.
- GPUI graphics backend.
- Hardware decoding.
- Audio output.
- Required codecs.
- Database directories.
- Application configuration.
- Installation and upgrades.
- Licensing requirements.

## Acceptance criteria

- [x] No known critical crash in the tested workflows.
- [x] Torrent paths are safe.
- [x] Local streaming endpoint is not exposed to the LAN.
- [x] Disk errors are handled.
- [x] Interrupted playback is recoverable.
- [x] Native dependencies are correctly packaged.
- [x] Installation and upgrades work.
- [x] Licence audit is completed.

**Deliverable:** An installable first release.

---

[← Roadmap index](../../ROADMAP.md) · [← Slice 6 - Persistence and recovery](slice-06-persistence.md)
