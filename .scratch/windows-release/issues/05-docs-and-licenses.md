# 05 — Docs and licence notices for Windows

Status: done (2026-12-23)

Work:

- [x] `docs/PACKAGING.md`: Windows is a supported target; setup (`fetch-mpv`),
      build, package, install, runtime deps (`libmpv-2.dll` bundled), config
      paths (`%APPDATA%`), Python 3.13 discovery, 8 GB RAM note, and exactly
      what was and was not verified.
- [x] `README.md`: Windows prerequisites, build/run and packaging alongside
      Linux; lifecycle log path.
- [x] `docs/LICENSE-AUDIT.md`: records that the Windows zip redistributes mpv
      (`libmpv-2.dll`, GPLv2+ from shinchiro's mpv-dev build), why that is
      compatible with the project's GPL-2.0-or-later licence, and the
      notice/source offer shipped as `licenses/mpv-NOTICE.txt`.
- [x] `docs/CI.md`: `checks-windows` job and `Release` workflow; macOS remains
      the only uncovered platform.
- [x] `.scratch/next-session/plan.md` item 3 and
      `docs/roadmap/slices/slice-07-release.md` status line updated (Windows
      done, macOS open).
