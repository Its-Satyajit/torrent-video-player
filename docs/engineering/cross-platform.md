# Packaging

Linux is the supported platform and its package is verified. macOS and Windows
have draft packaging scripts (below) that have never been run, because no such
machine was available — treat their output as untested until someone builds and
launches it there.

## Runtime dependencies

| Dependency | Purpose | Notes |
|---|---|---|
| `libmpv.so.2` (mpv) | Media decoding, playback, audio, video rendering | Linked at runtime via `libmpv-sys`; installed system-wide, not bundled. Native Wayland needs libmpv's software render API (`MPV_RENDER_API_TYPE_SW`; tested with mpv 0.42). |
| Native Wayland or X11/XWayland display | GPUI window + video output | Native Wayland is preferred when `WAYLAND_DISPLAY` is set: libmpv renders software frames into GPUI images (CPU-bound, capped at 960 px longest side). X11/XWayland falls back to mpv `wid` embedding. Force one with `TVP_WINDOWING=wayland|x11` (ADR 0006). |
| Audio server (PipeWire/PulseAudio/ALSA) | Audio output | Provided through mpv. |
| glibc / GPU drivers | OpenGL/Vulkan for GPUI | Provided by the distribution. |

`ffmpeg` is a test-only dependency for generating fixtures.

Native Wayland video playback is supported through libmpv's software render
API while X11/XWayland remains the preferred Linux path when available. A
GPU-accelerated Wayland path via libmpv's OpenGL Render API remains future
work.

The app does not bundle codecs or libmpv. Codec support is whatever the
installed mpv build supports; the app reports unsupported/corrupt media as a
playback error instead of crashing.

## Build

```sh
cargo build --release --locked
```

## Package

```sh
./scripts/package-linux.sh
```

Produces `dist/torrent-video-player-<version>-linux-<arch>.tar.gz` containing:

- `bin/torrent-video-player`
- `share/applications/torrent-video-player.desktop`
- `share/licenses/` with the Geist OFL text, Lucide ISC licence and Feather MIT notice
- `README.md`, `LICENSE`, `docs/PACKAGING.md`, `docs/LICENSE-AUDIT.md`

`Cargo.lock` is committed so the locked release build is reproducible from a
fresh clone. `dist/` is generated output and is gitignored. The script does not contact the network beyond Cargo's locked
build and does not vendor libmpv.

## Package (macOS, draft — untested)

Prerequisites: Rust, `brew install mpv` (libmpv is linked, not bundled), Xcode
command-line tools for `otool`/`codesign`.

```sh
./scripts/package-macos.sh
```

Produces `dist/torrent-video-player-<version>-macos-<arch>.tar.gz` containing
`Torrent Video Player.app` with:

- `Contents/MacOS/torrent-video-player`
- `Contents/Info.plist` declaring `.torrent` and common video extensions
- `Contents/Resources/` with `README.md`, `LICENSE`, this document, the licence
audit and the same licence notices as the Linux package
- an ad-hoc `codesign` signature when `codesign` is present, so a local build
starts; distribution needs a Developer ID identity and notarization

The script warns when the binary links libmpv by absolute path instead of
`@rpath`/`@loader_path`; fix that with `install_name_tool` (or Homebrew's
relocation) before shipping, and re-check the video surface embedding described
under [Portability status](#portability-status-windows--macos).

## Package (Windows, draft — untested)

Prerequisites: Rust (MSVC toolchain), and a Windows mpv build providing
`mpv-2.dll`.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1
# or point at the DLL explicitly
powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1 -MpvDll C:\mpv\mpv-2.dll
```

Produces `dist/torrent-video-player-<version>-windows-<arch>.zip` containing
`torrent-video-player.exe`, `mpv-2.dll` when it could be found (the app fails to
start without it), `README.md`, `LICENSE`, this document, the licence audit and
the licence notices in `licenses/`. Release builds declare the Windows GUI
subsystem, so no console window opens; no code signing is configured, so
`signtool` has to be added before distributing.

## Install (user-local)

```sh
tar -xzf dist/torrent-video-player-*-linux-*.tar.gz -C /tmp/tvp
install -Dm755 /tmp/tvp/bin/torrent-video-player ~/.local/bin/torrent-video-player
install -Dm644 /tmp/tvp/share/applications/torrent-video-player.desktop \
  ~/.local/share/applications/torrent-video-player.desktop
```

System-wide: install the same files under `/usr/local/bin` and
`/usr/local/share/applications`.

## Configuration and data

| Item | Path |
|---|---|
| SQLite metadata (`library.sqlite3`) | `$XDG_DATA_HOME/torrent-video-player/` (default `~/.local/share/torrent-video-player/`) |
| Lifecycle log (`app.log`) | `<data dir>/app.log` (truncated every boot; structured timestamp/severity/component/correlation ID) |
| Debug bridge (debug builds only) | `$XDG_RUNTIME_DIR/torrent-video-player/debug.sock` or `<data dir>/debug/debug.sock`; compiled out of release |
| Debug screenshots (debug builds only) | `<data dir>/debug/screenshots/` |
| Torrent resume state | `<data dir>/torrent-state/` |
| Video thumbnails | `<data dir>/thumbnails/` |
| Downloads | `~/Downloads/TorrentVideoPlayer` by default, configurable in Settings |

Migrations run automatically when the database is opened. A corrupt or
unavailable database does not crash startup; the app runs without persistence
and reports the failure.

## Upgrade behaviour

Replace the binary (and desktop file). Existing database, resume state and
downloads are left in place. New migrations apply on next launch. An abrupt
termination mid-download is recovered from SQLite + librqbit resume state on
restart; partial files are re-verified by the torrent engine, not trusted by
size alone.

## Portability status (Windows / macOS)

Linux is the supported platform. This audit (2026-12-20) records which parts are
already portable and what is left, so a session with the hardware knows where to
start. Nothing below is verified on Windows or macOS.

Already portable, no code change needed:

- Data and config paths come from the `dirs` crate (`AppPaths::app_default`), so
  they become `%APPDATA%\torrent-video-player` and
  `~/Library/Application Support/torrent-video-player`; downloads default to
  `dirs::download_dir()`.
- The debug bridge falls back to `<data dir>/debug/` when `dirs::runtime_dir()`
  is unavailable, as it is off Linux.
- Opening a description page picks `xdg-open` / `open` / `explorer` per target.
- Windowing backend selection is `#[cfg(target_os = "linux")]`; every other
  target takes `gpui_ce_platform::application()`.
- Debug screenshots and the search-plugin sandbox already branch on
  `target_os`.

Remaining per-OS work:

- **libmpv**: `libmpv-sys` links through pkg-config. macOS needs an `mpv`
  formula plus `@loader_path` rpath fixups; Windows needs a prebuilt libmpv
  import library and `mpv-2.dll` next to the binary.
- **Video surface**: X11 embeds through mpv `wid` and native Wayland uses the
  libmpv software renderer. Neither is verified on Windows or macOS; GPUI-CE's
  child-window embedding has to be checked there first.
- **Packaging**: `scripts/package-macos.sh` and `scripts/package-windows.ps1`
  are drafted (see above) but unbuilt and unrun.
- **Validation**: re-run the full suite and the screenshot gate on each OS.

## Version scope

- Linux-only for this release; single binary per architecture.
- Native dependency packaging is documented and checked by the script (it
  warns if `libmpv` is not resolvable).
- Licence decision for mpv distribution is tracked in
  [`LICENSE-AUDIT.md`](../LICENSE-AUDIT.md).
