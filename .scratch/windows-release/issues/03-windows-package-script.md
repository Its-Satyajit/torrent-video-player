# 03 — Validate the Windows package script

Status: done (2026-12-23)

`scripts/package-windows.ps1` was drafted but never run on Windows.

Work:

- [x] Provision libmpv automatically when `mpv.lib` is missing (runs
      `scripts/fetch-mpv-windows.ps1`); find `libmpv-2.dll` (shinchiro name) or
      `mpv-2.dll` in `MPV_LIBS`, `target/mpv/`, `target/release/`, `-MpvDll`, or
      `MPV_DLL`; hard-fail (not warn) when the DLL is missing since a package
      without it cannot start.
- [x] Copy the DLL next to the exe and include `licenses/mpv-NOTICE.txt`
      (mpv/libmpv licence + source offer) alongside the OFL/Lucide/MIT notices,
      plus `docs/PACKAGING.md` and `docs/LICENSE-AUDIT.md`.
- [x] Ran the script end-to-end on Windows 11 x86_64: produced
      `dist/torrent-video-player-0.1.0-windows-x86_64.zip` (63.1 MiB, 10 files:
      exe, `libmpv-2.dll`, README, LICENSE, docs/, licenses/).
- [x] Extracted the zip to `target/pkgtest` and launched the exe: process
      stayed up with a window handle, `torrent-video-player.exe` loaded
      `libmpv-2.dll` from the extracted folder, wrote the database and
      `app.log` under `%APPDATA%\torrent-video-player`, initialized the mpv
      backend, and was still running after 8 s.
