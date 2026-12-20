# 05 — Packaging, README, licence audit and ADRs

Status: resolved

## Problem

Slice 7 asks for native dependency packaging, install/upgrade path and a
licence audit. The repo has no README, no packaging script, no ADRs and no
licence documentation.

## Acceptance criteria

- [x] `README.md` documents prerequisites, build, run, tests and native libmpv
      dependency.
- [x] `scripts/package-linux.sh` builds release binary and assembles a tarball
      with binary, `.desktop` entry and `docs/` (no network access).
- [x] `docs/PACKAGING.md` documents runtime deps, data/config paths, upgrade
      behaviour and platform scope.
- [x] `docs/LICENSE-AUDIT.md` lists direct and notable transitive Rust deps and
      native mpv licensing decision/options.
- [x] `docs/adr/0001..0004` record media engine, rendering, stream adapter and
      packaging/licensing decisions.

## Comments

Resolved in Slice 7 implementation; covered by automated tests / docs verified in repo.
