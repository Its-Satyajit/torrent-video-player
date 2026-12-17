# 01 — Track Cargo.lock and make fresh-clone packaging reproducible

Status: resolved

## Problem

`Cargo.lock` is ignored by git while `scripts/package-linux.sh` builds with
`--locked`. A fresh clone cannot build the release archive.

## Acceptance criteria

- [x] `Cargo.lock` is tracked by git and no longer ignored.
- [x] `cargo metadata --locked` succeeds in a fresh copy without an existing lock.
- [x] Packaging docs mention the committed lockfile.

## Comments

## Comments

Resolved: removed `Cargo.lock` from `.gitignore`, committed lockfile, documented locked build in `docs/PACKAGING.md`, verified `cargo metadata --locked --offline` in a fresh copy.
