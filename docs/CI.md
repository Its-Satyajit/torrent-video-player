# Continuous integration

`.github/workflows/ci.yml` runs on every push to `master` and on pull requests.

> Status: written 2026-12-20 and never executed — this repository had no CI
> before. The first push that triggers it is the first test of the workflow
> itself; expect to adjust the package list or the Python setup then.

## `checks` — always on

1. Install system packages: `libmpv-dev` (the binary links `-lmpv`), `mpv`,
   `sqlite3`/OpenSSL development headers (pkg-config), and `ffmpeg` for test
   fixtures.
2. CPython 3.13 for the qBittorrent search-plugin runtime (Nova 3 pins it).
3. `cargo fmt --check`.
4. `cargo clippy --locked --tests -- -D warnings`.
5. `cargo test --locked` — the whole suite except the `#[ignore]`d screenshot
   tests. They render headless through `TestAppContext`, so no display server is
   needed.

`Swatinem/rust-cache` caches `target/`, so only changed crates rebuild.

## `visual` — opt-in screenshot gate

The pixel gate in `tests/ui_screenshots.rs` compares rendered PNGs against a
baseline. Baselines are **not** committed (`target/ui-screens/baseline/`) because
anti-aliasing differs between GPU drivers, so the job keeps them in the Actions
cache instead:

- cache key `tvp-ui-baseline-<os>-v1`;
- cache miss → seed with `TVP_UPDATE_SCREENSHOTS=1` and let the cache save them;
- cache hit → run the tests normally, so any visual change fails the job.

Enable it by adding the repository variable `TVP_VISUAL_GATE=1`
(Settings → Secrets and variables → Actions → Variables). It starts disabled
because nobody has verified that the headless wgpu renderer produces stable
pixels on the runner.

To re-seed after an intentional UI change: delete the cache entry
(Actions → Caches) or bump the `-v1` suffix in the workflow, then re-run. The
same numbers are printed for local runs:

```sh
TVP_UPDATE_SCREENSHOTS=1 cargo test --test ui_screenshots -- --ignored --nocapture
```

## What CI does not cover

- Windows and macOS builds: no runner is configured, and both packaging scripts
  are untested drafts (see [PACKAGING.md](PACKAGING.md)).
- Live GUI checks that need a real display server, GPU code path or audio
  device; those stay manual. `docs/DEBUG_BRIDGE.md` describes the tooling.
