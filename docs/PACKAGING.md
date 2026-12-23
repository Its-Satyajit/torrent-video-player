# Packaging

Linux and Windows are supported release targets; their packages are built from
the scripts below (Linux verified previously; Windows verified 2026-12-23).
macOS keeps a draft packaging script that has never been run — treat its output
as untested until someone builds and launches it there.

## Runtime dependencies

| Dependency | Purpose | Notes |
|---|---|---|
| `libmpv.so.2` (mpv) | Media decoding, playback, audio, video rendering | Linked at runtime via `libmpv-sys`; installed system-wide, not bundled. Native Wayland needs libmpv's software render API (`MPV_RENDER_API_TYPE_SW`; tested with mpv 0.42). |
| Native Wayland or X11/XWayland display | GPUI window + video output | Native Wayland is preferred when `WAYLAND_DISPLAY` is set: libmpv renders software frames into GPUI images (CPU-bound, capped at 960 px longest side). X11/XWayland falls back to mpv `wid` embedding. Force one with `TVP_WINDOWING=wayland|x11` (ADR 0006). |
| Audio server (PipeWire/PulseAudio/ALSA) | Audio output | Provided through mpv. |
| glibc / GPU drivers | OpenGL/Vulkan for GPUI | Provided by the distribution. |

`ffmpeg` is a test-only dependency for generating fixtures.

On Windows libmpv is not a system package: the app links an MSVC import
library (`mpv.lib`) at build time and loads `libmpv-2.dll` at runtime, which the
Windows package bundles next to the exe. Playback uses the same libmpv software
render API as Wayland (`MPV_RENDER_API_TYPE_SW`), so the video is painted by
GPUI inside the app window and overlays work as on Linux. Audio goes through
mpv (WASAPI). Python 3.13+ is required only for qBittorrent search plugins.

Native Wayland video playback is supported through libmpv's software render
API while X11/XWayland remains the preferred Linux path when available. A
GPU-accelerated Wayland path via libmpv's OpenGL Render API remains future
work.

On Linux the app does not bundle codecs or libmpv: codec support is whatever
the installed mpv build supports, and unsupported/corrupt media is reported as
a playback error instead of crashing. The Windows zip bundles `libmpv-2.dll`
(including the codecs of that mpv build) because Windows has no system mpv.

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

## Build and package (Windows)

Prerequisites: Rust with the MSVC toolchain (Visual Studio Build Tools with the
C++ workload provide `dumpbin.exe`/`lib.exe`), and PowerShell 5.1+. Building
the test profile needs headroom: on an 8 GB machine set `CARGO_BUILD_JOBS=1`,
otherwise rustc can run out of memory compiling the GPUI crates in parallel.

```powershell
# once per clone: downloads shinchiro's mpv-dev archive, extracts
# libmpv-2.dll + headers into target/mpv, and generates mpv.lib from the
# DLL's exports (the archive only ships a MinGW libmpv.dll.a).
powershell -ExecutionPolicy Bypass -File scripts/fetch-mpv-windows.ps1

cargo build --release --locked
```

`build.rs` finds `target/mpv/mpv.lib` (override the directory with `MPV_LIBS`)
and copies `libmpv-2.dll` next to the built executable (and into `deps/` when
the toolchain keeps test binaries there), so `cargo run` and `cargo test` work
without touching `PATH`.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1
# or point at the DLL explicitly when it is not in target/mpv
powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1 -MpvDll C:\mpv\libmpv-2.dll
```

The package script runs the fetch script itself when `mpv.lib` is missing,
builds the release binary and produces
`dist/torrent-video-player-<version>-windows-<arch>.zip` containing:

- `torrent-video-player.exe` (Windows GUI subsystem, so no console window)
- `libmpv-2.dll` — required; the script refuses to build a package without it
- `docs/PACKAGING.md`, `docs/LICENSE-AUDIT.md`, `README.md`, `LICENSE`
- `licenses/` with the Geist OFL text, the Lucide ISC licence, the Feather MIT
  notice and `mpv-NOTICE.txt` (mpv/libmpv licence and source offer, because the
  DLL is redistributed)

No code signing is configured: Windows SmartScreen warns on first launch, so
add `signtool` signing before distributing widely.

## Install (Windows)

Extract the zip anywhere and run `torrent-video-player.exe`; it must stay in
the same folder as `libmpv-2.dll`. Data lives under
`%APPDATA%\torrent-video-player`; the default download folder is
`%USERPROFILE%\Downloads\TorrentVideoPlayer`. Shell integration (`.torrent`
file association, Start-menu entry, installer) is not provided — the zip is a
portable folder.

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
relocation) before shipping, and re-check the macOS notes under
[Portability status](#portability-status-windows-verified-macos-draft).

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
| SQLite metadata (`library.sqlite3`) | Linux: `$XDG_DATA_HOME/torrent-video-player/` (default `~/.local/share/torrent-video-player/`); Windows: `%APPDATA%\torrent-video-player\` |
| Lifecycle log (`app.log`) | `<data dir>/app.log` (truncated every boot; structured timestamp/severity/component/correlation ID) |
| Debug bridge (debug builds only) | `$XDG_RUNTIME_DIR/torrent-video-player/debug.sock` or `<data dir>/debug/debug.sock`; compiled out of release and Unix-socket only (not available on Windows) |
| Debug screenshots (debug builds only) | `<data dir>/debug/screenshots/` |
| Torrent resume state | `<data dir>/torrent-state/` |
| Video thumbnails | `<data dir>/thumbnails/` |
| Downloads | `~/Downloads/TorrentVideoPlayer` by default, configurable in Settings (`%USERPROFILE%\Downloads\TorrentVideoPlayer` on Windows) |
| Search-plugin Python | Linux: `TVP_PYTHON`, then `python3`, `python3.14`, `python3.13`; Windows: `TVP_PYTHON`, then `python`, `python3`, `python3.14`, `python3.13`, `py` (CPython 3.13+, resolved to an absolute path) |

Migrations run automatically when the database is opened. A corrupt or
unavailable database does not crash startup; the app runs without persistence
and reports the failure.

## Upgrade behaviour

Replace the binary (and desktop file). Existing database, resume state and
downloads are left in place. New migrations apply on next launch. An abrupt
termination mid-download is recovered from SQLite + librqbit resume state on
restart; partial files are re-verified by the torrent engine, not trusted by
size alone.

## Portability status (Windows verified, macOS draft)

### Windows — supported (verified 2026-12-23)

Verified on Windows 11 x86_64 (MSVC, Rust 1.100.1): `scripts/fetch-mpv-windows.ps1`
provisioned libmpv, `cargo build --release --locked` linked against the
generated `mpv.lib` with no warnings, `scripts/package-windows.ps1` produced the
zip, and the extracted zip launched with its bundled `libmpv-2.dll`, opened the
main window and played a local H.264/AAC clip to the end through the software
render API (confirmed by log and screenshot). `cargo fmt --check` passes on
Windows. Not completed on this 8 GB machine: the full `cargo test` suite —
rustc ran out of memory compiling the GPUI test build, so run it (or the
`checks-windows` CI job) before tagging a release.

Windows-specific behaviour:

- Data and config paths come from the `dirs` crate (`AppPaths::app_default`):
  `%APPDATA%\torrent-video-player`, downloads under
  `%USERPROFILE%\Downloads\TorrentVideoPlayer`.
- Video surface: the same libmpv software render API as native Wayland
  (`vo=libmpv`, `hwdec=no`, frames capped at 960 px) — no native child-window
  embedding is used, so GPUI overlays stay above the video.
- `libmpv` is bundled as `libmpv-2.dll` from the shinchiro `mpv-dev` archive;
  `scripts/fetch-mpv-windows.ps1` generates the MSVC import library
  `mpv.lib`. The DLL is redistributed under GPLv2+; see `mpv-NOTICE.txt` in the
  package and [`LICENSE-AUDIT.md`](LICENSE-AUDIT.md).
- Search plugins: Python 3.13+ found via `TVP_PYTHON`, `python`, `python3`,
  `python3.14`, `python3.13` or the `py` launcher, resolved to an absolute
  path. Plugin processes get a scrubbed environment with `USERPROFILE`,
  `APPDATA` and `LOCALAPPDATA` pointed at the plugin home; timed-out plugin
  process trees are killed with `taskkill /T`.
- Library restore stages the restored SQLite file and installs it on the next
  start, because Windows cannot replace an open database file.
- External links and plugin folders open with `explorer`.
- The debug bridge is Unix-socket based and compiled out/disabled on Windows;
  the `Ctrl+Shift+D` overlay and debug screenshots are Unix-only too.
- Not provided on Windows: `.torrent` file association, Start-menu/installer
  integration, or code signing — the zip is a portable folder.

### macOS — not supported yet

`scripts/package-macos.sh` is a draft: the app builds on macOS in principle
(`gpui_ce_platform::application()`), but mpv must come from Homebrew with
`@loader_path` rpath fixups, the bundle has never been built or launched, and
the screenshot gate has not run there.

## Version scope

- Linux and Windows (x86_64) for this release; single binary per architecture.
- Linux links the system libmpv (the script warns if `libmpv` is not
  resolvable); the Windows zip bundles `libmpv-2.dll`.
- Licence decision for mpv distribution is tracked in
  [`LICENSE-AUDIT.md`](LICENSE-AUDIT.md).
