# Continuous integration

> **Status: disabled** (2026-12-20).
>
> `gh workflow disable CI` parked the workflow. Nothing in this repository is
> released or public yet, so a full run on every push — roughly nine minutes of
> runner time, twice when the screenshot gate is on — buys nothing: the checks
> are the same ones the author runs locally before committing, and nobody else
> is merging.
>
> Re-enable it when one of these becomes true:
>
> - a release is tagged, or a package/artifact is published from this repo;
> - the repository becomes public and contributors rely on the checks;
> - a second person starts committing and the gate is wanted before merging.
>
> To bring it back: `gh workflow enable CI` (or Actions → CI → Enable workflow),
> bump the baseline cache key if the UI changed while it was off, then push or
> dispatch a run and confirm both jobs. Until then, run the same commands
> locally (`cargo fmt --check`, `cargo clippy --tests`, `cargo test`, and the
> screenshot gate below).

`.github/workflows/ci.yml` — when enabled — runs on every push to `master`, on
pull requests, and on demand (`workflow_dispatch`). It has three jobs.

## `checks` — always on

1. Install system packages: `libmpv-dev` (the binary links `-lmpv`), `mpv`,
   SQLite and OpenSSL development headers (pkg-config), `libxkbcommon-dev` and
   `libxkbcommon-x11-dev` for GPUI's X11 backend, and `ffmpeg` for test
   fixtures.
2. CPython 3.13 for the qBittorrent search-plugin runtime (Nova 3 pins it).
3. `cargo fmt --check`.
4. `cargo clippy --locked --tests -- -D warnings`.
5. `cargo test --locked` with `RUST_TEST_THREADS=1`. The suite renders through
   `TestAppContext`, so no display server is needed, but the GPUI test windows
   and the libmpv instances share the runner's software graphics stack and one
   parallel run crashed with SIGSEGV (see below).

`Swatinem/rust-cache` caches `target/`, so only changed crates rebuild.

## `checks-windows` — clippy and tests (Windows)

Runs on `windows-2022` with `pwsh`. Steps: CPython 3.13, Rust stable with
clippy, `choco install ffmpeg` for the media fixtures, then
`./scripts/fetch-mpv-windows.ps1` to download the shinchiro mpv-dev archive,
extract `libmpv-2.dll` and generate `mpv.lib` with the runner's VS build tools
(`build.rs` copies the DLL next to the binaries). Then
`cargo clippy --locked --tests -- -D warnings` and `cargo test --locked` with
`RUST_TEST_THREADS: 1`.

## `visual` — the screenshot gate

Runs when the repository variable `SWARMIO_VISUAL_GATE` is `1` (it is enabled). It
compares the rendered PNGs from `tests/ui_screenshots.rs` against a baseline.

Baselines are **not** committed (`target/ui-screens/baseline/`) because
anti-aliasing differs between GPU drivers, so the job keeps them in the Actions
cache:

- cache key `swarmio-ui-baseline-<os>-v3` (bump the suffix to force a re-seed);
- cache miss → seed with `SWARMIO_UPDATE_SCREENSHOTS=1` and let the cache save them;
- cache hit → run the tests normally, so a visual change fails the job with the
  changed share of pixels and the box that moved.

Verified 2026-12-20: every shot renders on the runner, a run with the cache
seeded matched the baseline, and a deliberately widened indent in the torrent
tree failed the gate with `04-torrent-details: 1.52% of pixels changed (limit
0.20%)` while every other shot still matched.

To re-seed after an intentional UI change, delete the cache entry
(Actions → Caches) or bump the `-v1` suffix, then re-run. The same numbers are
printed for local runs:

```sh
SWARMIO_UPDATE_SCREENSHOTS=1 cargo test --test ui_screenshots -- --ignored --nocapture
```

## Known issues

- One `debug_ui` run on a 2-core runner crashed with `SIGSEGV` after five tests
  while twenty-odd GPUI windows and libmpv instances were starting in parallel;
  the same commit passed on a re-run. The suites now run one test at a time
  there, which has not been seen to crash since — the underlying crash is not
  understood, so treat a repeat as a bug to investigate, not as noise.
- The Discover shot needs the plugin runtime; the job installs CPython 3.13 for
  it. Without it, the shot times out waiting for the test plugin.

## `Release` workflow (`.github/workflows/release.yml`)

Tag-driven and independent of whether the `CI` workflow is enabled. On a `v*`
tag push (or a manual `workflow_dispatch` with a tag name) it runs
`scripts/package-linux.sh` on `ubuntu-24.04` (installing the same apt packages
as `checks`) and `scripts/package-windows.ps1` on `windows-2022` (which
provisions libmpv itself), then uploads the resulting `dist/*.tar.gz` and
`dist/*.zip` to the GitHub Release for that tag with `gh release create/upload`.
The Windows archive is unsigned (SmartScreen warns on first launch).

## What CI does not cover

- macOS builds: no runner is configured and `scripts/package-macos.sh` is an
  untested draft (see [cross-platform.md](cross-platform.md)).
- Live GUI checks that need a real display server, GPU code path or audio
  device; those stay manual. `docs/DEBUG_BRIDGE.md` describes the tooling.

## Local build cache

`.cargo/config.toml` links with `lld` (`-fuse-ld=lld`), which is the single
biggest win for the dev loop: each of the 20 integration-test binaries links
the whole gpui + wgpu stack and every link is expensive with GNU ld. Drop the
`rustflags` line if `lld` is not installed.

Cargo 1.100 keeps one directory per compilation unit under
`target/<profile>/build/<pkg>/<hash>/`, and a fresh hash for every rebuild with
a different flag, feature or env value. Nothing prunes the old ones: the cache
reached 65 GB in eight days (719 units of this crate alone, 811 copies of the
app binary). `scripts/tidy-target.sh` removes units older than `--days`
(default 3) while keeping the newest `--keep` (default 1) per package, and old
`target/<profile>/incremental/` sessions. `--dry-run` reports before deleting.

`--install` writes and enables the user timer
`swarmio-tidy.timer` (daily, idle IO); `--uninstall` removes it.
Without systemd, run the script from cron instead.
