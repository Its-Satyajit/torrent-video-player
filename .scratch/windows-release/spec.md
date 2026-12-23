# Windows release support

Status: in progress (2026-12-23)

Make Windows a supported release target alongside Linux and produce a working
`dist/torrent-video-player-<version>-windows-x86_64.zip` from the repo.

The native MSVC build already compiles, launches and passes tests
(`940b21b`). What is still missing is the release path and the Windows-only
runtime gaps that only appear outside the unit tests:

- a reproducible way to get `mpv.lib` + `libmpv-2.dll` (the shinchiro
  `mpv-dev` archive ships a MinGW `libmpv.dll.a`, not an MSVC import library);
- `scripts/package-windows.ps1` has never been run, looks for the wrong DLL
  name (`mpv-2.dll` instead of `libmpv-2.dll`) and only warns when the DLL is
  missing;
- the search-plugin Python lookup is Unix-only (`python3`, `python3.x`) and
  stores a bare program name, which Windows cannot resolve once
  `base_command` replaces `PATH` with `System32`;
- plugin processes get `HOME`/`XDG_*` but not `USERPROFILE`/`APPDATA`, which is
  what CPython actually reads on Windows for `expanduser("~")`;
- no CI job or release workflow builds Windows, and the docs still call the
  Windows package an untested draft.

Success criteria:

1. `cargo build --release --locked` links on Windows from a clean clone after
   one documented setup command (`scripts/fetch-mpv-windows.ps1`).
2. `scripts/package-windows.ps1` produces a zip that launches on a machine
   without mpv or Rust installed, with the license notices and `libmpv-2.dll`
   inside.
3. Search plugins work on Windows with a stock python.org install (no
   `TVP_PYTHON` required), and plugin processes stay inside the plugin home.
4. Linux release output is unchanged; Windows is added to CI and to a tag-driven
   release workflow.
5. Docs (`README.md`, `docs/PACKAGING.md`, `docs/CI.md`, `docs/LICENSE-AUDIT.md`)
   describe Windows as supported and verified at the level that was tested.
