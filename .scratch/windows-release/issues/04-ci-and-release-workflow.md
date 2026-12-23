# 04 — Windows CI job and tag-driven release workflow

Status: workflows written (2026-12-23), not executed on GitHub

Work:

- [x] Added a `checks-windows` job to `.github/workflows/ci.yml`: windows-2022,
      pwsh, CPython 3.13, Rust stable + clippy, `choco install ffmpeg`,
      `scripts/fetch-mpv-windows.ps1` (with `GITHUB_TOKEN`), `cargo clippy
      --locked --tests -- -D warnings`, `cargo test --locked` with
      `RUST_TEST_THREADS: 1`. Linux `checks` and `visual` are unchanged.
- [x] Added `.github/workflows/release.yml`: on `v*` tag push or
      `workflow_dispatch` with a tag, runs `scripts/package-linux.sh` on
      ubuntu-24.04 and `scripts/package-windows.ps1` on windows-2022 in
      parallel, uploads both artifacts, then creates/updates the GitHub Release
      and uploads `dist-upload/*` with `gh release upload --clobber`
      (`permissions: contents: write`).
- [x] Documented both in `docs/CI.md`.

Note: the `CI` workflow is still parked (`gh workflow disable CI`); the release
workflow is independent and runs on tag pushes. Neither workflow has been run
on GitHub from this session — the workflow YAML was not executed (no push/tag
was made).
