# 01 — Verify package archive, install and upgrade

Status: resolved

## Acceptance criteria

- [x] Verified and documented (see comments).

## Comments

Resolved as part of release verification; evidence recorded in
`docs/roadmap/testing.md` and `docs/roadmap/audits/2026-12-17-codebase-audit.md`.

Verified `scripts/package-linux.sh` from the tracked lockfile, extracted/installed the archive into an isolated prefix, matched SHA-256 to `target/release`, checked `ldd` (`libmpv.so.2`) and `desktop-file-validate`, ran the packaged binary with isolated HOME/XDG dirs, and upgraded a seeded v2 database through the packaged binary (settings + torrent rows preserved, schema v2→v4). Also stopped tracking generated `dist/` output and added `/dist` to `.gitignore`.
