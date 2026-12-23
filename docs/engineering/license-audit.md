# Licence audit

Generated from `cargo metadata --format-version 1 --locked` on 2026-12-17.

## Project licence

The application source is licensed under **GPL-2.0-or-later** (see
`LICENSE`). This is recorded in `Cargo.toml` (`license = "GPL-2.0-or-later"`)
and was chosen on 2026-12-17 to satisfy option 2 below for the first release.

## Native media library (decision required before bundling)

| Component | Licence | Notes |
|---|---|---|
| `libmpv-sys` Rust crate | LGPL-2.1 | Raw FFI binding only (`libmpv2` was evaluated but is not used). |
| mpv binary/library | GPLv2+ by default | Upstream offers an LGPL build with `-Dgpl=false`, disabling some features; linked codec libraries must also be checked. |

Decision: the project is released under **GPL-2.0-or-later**, and the combined
work is distributed under those terms (option 2 below).

- **Linux package**: links the system-installed `libmpv.so` and does not
  redistribute mpv; the user's distribution provides it.
- **Windows package** (since 2026-12-23): bundles `libmpv-2.dll` unmodified from
  the `mpv-dev-x86_64` archive of shinchiro's Windows mpv builds
  (https://github.com/shinchiro/mpv-winbuild-cmake), which is a default
  GPLv2+ mpv/FFmpeg build. GPLv2+ is compatible with the project's
  GPL-2.0-or-later licence, so the zip ships `licenses/mpv-NOTICE.txt` with
  the licence statement and corresponding-source information (mpv, FFmpeg and
  the build scripts, plus a written offer via the issue tracker), keeps the
  GPLv2 text in `LICENSE`, and does not modify the DLL.

Before switching the Windows DLL to an LGPL build (`-Dgpl=false`), audit the
codec/third-party libraries it links for LGPL compatibility.

Reference: https://github.com/mpv-player/mpv/blob/master/Copyright

## Bundled UI assets (not Rust crates)

| Asset | Licence | Files |
|---|---|---|
| Geist (Regular, Medium, SemiBold) | SIL Open Font License 1.1 | `assets/fonts/Geist-*.ttf`, `assets/fonts/OFL.txt` |
| Geist Mono (Regular) | SIL Open Font License 1.1 | `assets/fonts/GeistMono-Regular.ttf`, `assets/fonts/OFL.txt` |
| Lucide icons via `gpui-icons` 0.11.0 | ISC; Feather-derived icons MIT | Embedded crate assets served by `src/assets.rs`; `assets/licenses/gpui-icons-LICENSE.txt`, `assets/licenses/gpui-icons-MIT.txt` |

The fonts are embedded into the binary with `include_bytes!` and the icons are
embedded from the `gpui-icons` crate at compile time through `src/assets.rs`.
The packaging script copies the licence notices into the release archive under
`share/licenses/`.

## Evaluated native backend (not adopted)

The WebTorrent feasibility prototype (`docs/decisions/0005-webtorrent-interoperability.md`)
was not added to the dependency graph, but a future adoption would bring these
licences into the combined work: `frostwire-rlibtorrent` MIT, libtorrent
BSD-3-Clause, libdatachannel and libjuice MPL-2.0 (file-level copyleft;
source/notice obligations), usrsctp BSD-3-Clause, plog and nlohmann/json MIT,
libsrtp BSD-3-Clause, Boost BSL-1.0 and OpenSSL Apache-2.0/OpenSSL terms.
Review before any production adoption or binary distribution.

## Direct Rust dependencies

| Crate | Version | Licence |
|---|---|---|
| gpui-ce | 0.3.0 | Apache-2.0 |
| gpui_ce_platform | 0.3.0 | Apache-2.0 |
| image | 0.25.10 | MIT OR Apache-2.0 |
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
