# Licence audit

Generated from `cargo metadata --format-version 1 --locked` on 2026-12-17.

## Project licence

The application source itself has no chosen licence yet. Pick one before a
public source release; until then, treat it as all-rights-reserved.

## Native media library (decision required before bundling)

| Component | Licence | Notes |
|---|---|---|
| `libmpv2` / `libmpv-sys` Rust crates | LGPL-2.1 | Rust binding only. |
| mpv binary/library | GPLv2+ by default | Upstream offers an LGPL build with `-Dgpl=false`, disabling some features; linked codec libraries must also be checked. |

Decision for the first release: **link the system-installed mpv** and do not
redistribute an mpv binary (the packaging script does not bundle it). Before
shipping an installer that bundles mpv, either:

1. build mpv with `-Dgpl=false` and audit codec/third-party libraries for LGPL
   compatibility (preferred if the project is not GPL), or
2. release the combined work under GPLv2+ compatible terms.

Reference: https://github.com/mpv-player/mpv/blob/master/Copyright

## Direct Rust dependencies

| Crate | Version | Licence |
|---|---|---|
| gpui-ce | 0.3.0 | Apache-2.0 |
| gpui_ce_platform | 0.3.0 | Apache-2.0 |
| librqbit | 9.1.0 | Apache-2.0 |
| libmpv-sys | 3.1.0 | LGPL-2.1 |
| raw-window-handle | 0.6.2 | MIT OR Apache-2.0 OR Zlib |
| anyhow | 1.0.105 | MIT OR Apache-2.0 |
| serde / serde_json | 1.0.230 / 1.0.157 | MIT OR Apache-2.0 |
| rusqlite | 0.35.0 | MIT |
| url | 2.5.9 | MIT OR Apache-2.0 |
| reqwest | 0.13.5 | MIT OR Apache-2.0 |
| tokio / tokio-util | 1.54.2 / 0.7.20 | MIT |
| futures | 0.3.34 | MIT OR Apache-2.0 |
| tracing / tracing-subscriber | 0.1.45 / 0.3.24 | MIT |
| dirs | 7.0.0 (5.0.1 transitive) | MIT OR Apache-2.0 |
| tempfile (dev) | 3.27.0 | MIT OR Apache-2.0 |

All direct dependencies are permissive (MIT/Apache-2.0/BSD/Zlib) except
`libmpv-sys` (LGPL-2.1), covered above.

## Transitive dependency summary

893 packages in the locked graph (including platform-specific ones not built
on Linux). Distribution of declared licences:

- 386 MIT OR Apache-2.0
- 214 MIT
- 79 Apache-2.0 OR MIT
- 45 Apache-2.0
- 38 MIT/Apache-2.0
- 22 Unicode-3.0
- 16 Unlicense OR MIT
- 16 Zlib OR Apache-2.0 OR MIT
- 8 BSD-3-Clause, 4 BSD-2-Clause, 3 ISC, 2 CC0-1.0, and other permissive combinations
- 7 Zlib
- 2 MPL-2.0 (`dwrote`, `option-ext`) — file-level copyleft, compatible with
  distribution if licence notices are kept.
- `r-efi` (MIT OR Apache-2.0 OR LGPL-2.1-or-later) — dual/triple licensed;
  select MIT or Apache-2.0.

No GPL/AGPL Rust crates are in the dependency graph. The only copyleft
obligations come from libmpv/mpv, handled above.

## Reproducing

```sh
cargo metadata --format-version 1 --locked > /tmp/meta.json
```

Inspect `packages[].license` for the full graph. Re-run after dependency
changes; treat this file as part of the release checklist.
