# 01 — One-command Windows libmpv setup

Status: done (2026-12-23)

`libmpv-sys` emits `-lmpv`; the MSVC linker needs an import library named
`mpv.lib`, and the runtime needs `libmpv-2.dll` next to the exe. The upstream
Windows build (shinchiro) ships `libmpv.dll.a` (MinGW) + `libmpv-2.dll`, so the
import library has to be generated from the DLL's exports.

Work:

- [x] `scripts/fetch-mpv-windows.ps1`: download the latest `mpv-dev-x86_64`
      archive from `shinchiro/mpv-winbuild-cmake` (GITHUB_TOKEN optional),
      extract `libmpv-2.dll` + headers into `target/mpv/`, generate `mpv.lib`
      from the 54 `mpv_*` exports with `dumpbin /EXPORTS` + `lib /def:` (VS
      2022 Build Tools found via `vswhere`, or `-Dumpbin`/`-Lib` overrides),
      and fail with a clear message when the VS tools are missing. Extraction
      uses 7-Zip when present, else the Windows `tar.exe` (bsdtar reads 7z).
- [x] `build.rs` adds `target/mpv` or `MPV_LIBS` as link search path and now
      copies `libmpv-2.dll` next to the built exe (and `deps/` when that
      directory exists), so `cargo run`/`cargo test` need no `PATH` change.
      Verified the profile directory is found for both cargo target layouts
      (`build/<pkg>-<hash>/out` and `build/<pkg>/<hash>/out`).
- [x] Verified: `powershell -File scripts/fetch-mpv-windows.ps1 -Archive
      target/mpv/mpv-dev.7z -Force` produced `mpv.lib` (54 exports) and
      `cargo build --release --locked` linked and finished with 0 warnings.
