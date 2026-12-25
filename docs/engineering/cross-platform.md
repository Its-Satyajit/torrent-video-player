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

Native Wayland video playback is supported through libmpv's software render
API while X11/XWayland remains the preferred Linux path when available. A
GPU-accelerated Wayland path via libmpv's OpenGL Render API remains future
work.

On Windows libmpv is not a system package: the app links an MSVC import
library (`mpv.lib`) at build time and loads `libmpv-2.dll` at runtime, which the
Windows package bundles next to the exe. Playback uses the same libmpv software
render API as Wayland (`MPV_RENDER_API_TYPE_SW`), so the video is painted by GPUI
inside the app window and overlays work as on Linux. Audio goes through mpv
(WASAPI). Python 3.13+ is required only for qBittorrent search plugins.

On Linux the app does not bundle codecs or libmpv: codec support is whatever the
installed mpv build supports, and unsupported/corrupt media is reported as a
playback error instead of crashing. The Windows zip bundles `libmpv-2.dll`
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

## Build and package (Windows)

Prerequisites: Rust with the MSVC toolchain (Visual Studio Build Tools with the
C++ workload provide `dumpbin.exe`/`lib.exe`), and PowerShell 5.1+. Building the
test profile needs headroom: on an 8 GB machine set `CARGO_BUILD_JOBS=1`,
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
- `docs/...`, `README.md`, `LICENSE`
- `licenses/` with the Geist OFL text, the Lucide ISC licence, the Feather MIT
  notice and `mpv-NOTICE.txt` (mpv/libmpv licence and source offer, because the
  DLL is redistributed)

No code signing is configured: Windows SmartScreen warns on first launch, so
add `signtool` signing before distributing widely.

## Install (Windows)

Extract the zip anywhere and run `torrent-video-player.exe`; it must stay in the
same folder as `libmpv-2.dll`. Data lives under
`%APPDATA%\torrent-video-player`; the default download folder is
`%USERPROFILE%\Downloads\TorrentVideoPlayer`. Shell integration (`.torrent`
file association, Start-menu entry, installer) is not provided — the zip is a
portable folder.

## Install (user-local)

For end users, the installer scripts fetch the latest GitHub release archives
and verify `SHA256SUMS` before installing a per-user copy:

```sh
curl -fsSL -o /tmp/install-linux.sh \
  https://github.com/Its-Satyajit/torrent-video-player/releases/latest/download/install-linux.sh
bash /tmp/install-linux.sh          # Linux x86_64 / aarch64
```

```powershell
$installer = "$env:TEMP\install-windows.ps1"
Invoke-WebRequest -UseBasicParsing `
  -Uri "https://github.com/Its-Satyajit/torrent-video-player/releases/latest/download/install-windows.ps1" `
  -OutFile $installer
powershell -ExecutionPolicy Bypass -File $installer   # Windows x86_64
```

The Linux script installs the binary to `~/.local/bin` and desktop assets to
`~/.local/share`. The Windows script extracts to
`%LOCALAPPDATA%\Programs\TorrentVideoPlayer` and adds a Start Menu shortcut.
Neither needs administrator/root rights. The release workflow also attaches
both scripts to each GitHub Release. Re-running the same script updates an
existing installation to the latest release (close the Windows app first);
user data under the app data directory is untouched.

Manual Linux install:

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

Linux and Windows are supported platforms. This audit (2026-12-20) records
which parts were already portable and what was left; Windows is now built,
tested and packaged (2026-12-23), macOS is still unverified.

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
- **Packaging**: `scripts/package-windows.ps1` is verified; `package-macos.sh`
  is drafted (see above) but unbuilt and unrun.
- **Validation**: re-run the full suite and the screenshot gate on each OS.

## Version scope

- Linux and Windows for this release; single binary per architecture.
- Native dependency packaging is documented and checked by the script (it
  warns if `libmpv` is not resolvable).
- Licence decision for mpv distribution is tracked in
  [`license-audit.md`](license-audit.md).
