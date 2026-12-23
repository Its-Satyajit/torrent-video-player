# 06 — Verify on Windows

Status: partially verified (2026-12-23)

Work:

- [x] `cargo fmt --check` clean on Windows (import ordering inside
      `src/debug/bridge.rs` was made target-independent so Linux and Windows
      rustfmt agree; `cargo fmt` was run and re-checked).
- [x] `cargo build --release --locked` links on Windows against the generated
      `mpv.lib`, 0 warnings (fixed unused-variable warnings in
      `src/playback/render_surface.rs` and dead-code warnings for
      `Windowing`/`windowing_preference` in `src/main.rs`, both non-Linux).
- [x] Packaged zip extracted and launched: window opens, bundled
      `libmpv-2.dll` loads, DB/log written under `%APPDATA%`, and
      `--open sample.mp4` (6 s H.264/AAC clip from ffmpeg) played through
      Opening → Seeking → Playing → Ended with a thumbnail generated; desktop
      screenshot shows the video test pattern rendering in the app window.
- [ ] Full `cargo test --locked` on Windows: NOT completed. The debug/test
      build got through dependency compilation then rustc failed allocating
      while compiling `gpui-ce` with `test-support` on this 8 GB machine
      (rerun with `CARGO_BUILD_JOBS=1` also aborted because the C: drive filled
      up from the release + debug targets; both target profiles were deleted
      afterwards to free 6.5 GB). Run the suite on a 16 GB machine or let the
      `checks-windows` CI job do it before tagging a release.
- [ ] `cargo clippy --locked --tests -- -D warnings` on Windows: not run
      (needs the same debug dependency build as the tests).
- [x] Linux path unaffected: `scripts/package-linux.sh`, `scripts/package-macos.sh`,
      Cargo dependencies and the Linux CI jobs were not modified; Linux-only
      code changes are limited to adding `#[cfg(target_os = "linux")]` guards
      and `let _ = ...` no-op arms for non-Linux builds.
