# ADR 0004 - Packaging and licensing for the first release

Status: accepted

## Context

The app links native libmpv and is distributed as a desktop binary. mpv is
GPLv2+ by default with an LGPL build option (`-Dgpl=false`), and the Rust
`libmpv2`/`libmpv-sys` binding is LGPL-2.1.

## Decision

- Support Linux only for the first release; package with
  `scripts/package-linux.sh` into a tarball containing the binary, desktop
  entry and docs.
- Link the system-installed `libmpv.so.2`; do not bundle mpv or codecs in the
  archive or script.
- Keep the dependency licence audit in `docs/LICENSE-AUDIT.md` and re-run it on
  dependency changes.
- Project licence resolved on 2026-12-17: **GPL-2.0-or-later** (`LICENSE`,
  `Cargo.toml`). The archive includes `LICENSE`; linking the system mpv build
  matches this licence.
- Before any installer that bundles mpv, re-check obligations for the bundled
  mpv build (or switch to an LGPL mpv build with a codec/dependency audit).

## Consequences

- Users install `libmpv` from their distribution; codec support follows their
  mpv build.
- No native binary redistribution obligation is triggered by the current
  packaging script, but the decision must be revisited before bundling.
