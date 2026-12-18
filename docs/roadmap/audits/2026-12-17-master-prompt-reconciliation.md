# Repository audit — master prompt reconciliation (2026-12-17)

This audit inspects the actual repository before making changes, preserves the
existing modular roadmap/ADR convention, and records the gap between the master
product prompt and the implemented state. It is not a restart: slices 0–6 and
most of slice 7 are already implemented and tested.

## Baseline validation (before this session's edits)

- `rustc 1.100.1`, `cargo 1.100.1`.
- `cargo fmt --check`: passed.
- `cargo check --all-targets`: passed.
- `cargo test`: **76 passed, 0 failed** (lib 23, plus integration suites:
  local playback 10, persistence/coordinator 15, queue/playback 3, failure flows
  4, streaming 5, thumbnails 4, torrent flow 11, smoke 1).
- Git tree clean at commit `0f4729f`; branch `master`; `Cargo.lock` tracked.

## Existing implementation

- Native GPUI-CE 0.3.0 desktop window; libmpv embedded through X11 `wid`
  (`libmpv-sys 3.1.0`); at baseline native Wayland `wid` had an explicit error
  (follow-up same day: native Wayland now uses libmpv software-rendered frames
  into GPUI, see ADR 0002 amendments).
- librqbit 9.1.0 session/manager with magnets, `.torrent` files, HTTP(S)
  torrent fetch, metadata resolution, file tree, multi-file selection with a
  primary playback video, pause/resume/retry/remove, queue priority, custom
  lazy storage, and restart recovery.
- Direct custom libmpv protocol (`tvs://`) over a `VideoSource` adapter backed
  by librqbit's stream; arbitrary random reads wait for missing pieces;
  cancellation; pause/seek before completion covered by integration tests.
- SQLite persistence with migrations v1–v4: torrents, torrent_files,
  playback_history (including fallback path), settings; resume/restore state.
- Library, downloads, torrent details, home, player, and settings screens;
  thumbnails; playback position restore; orderly shutdown.
- Packaging (`scripts/package-linux.sh`), GPL-2.0-or-later licence, packaging
  and licence audit docs; release archive built/installed/verified under X11.

## Prompt requirement mapping

| Prompt deliverable | Repository location | State |
|---|---|---|
| Repository audit, feasibility, ADRs | `docs/adr/0001`–`0005`, `docs/roadmap/` | Present; this audit adds prompt reconciliation |
| Product/roadmap specs and vertical slices | `docs/ROADMAP.md`, `docs/roadmap/slices/` | Present; slices 0–6 implemented, slice 7 partial |
| Architecture and concurrency | `docs/roadmap/architecture.md`, `docs/adr/0003` | Present |
| Technology evaluation | `docs/roadmap/technical-decisions.md`, `evidence.md`, ADR 0005 | Present; WebTorrent evaluation added this session |
| UI design specification | `docs/UI_DESIGN.md` | Added this session with tokens/fonts/icons/current gaps |
| Streaming design | `docs/adr/0003`, `src/streaming/` | Implemented; direct protocol documented |
| Persistence design | `docs/roadmap/architecture.md`, `src/persistence/` | Implemented; schema v4 |
| Security | `docs/roadmap/slices/slice-07-release.md`, audit, redaction/path tests | Implemented items documented; no standalone SECURITY.md |
| Testing | `docs/roadmap/testing.md`, `tests/` | Present; live E2E journey verified 2026-12-17 |
| Build/run/package | `README.md`, `docs/PACKAGING.md` | Present |
| Licence audit | `docs/LICENSE-AUDIT.md`, `LICENSE` | Present; fonts/icons added this session |
| WebTorrent WebRTC peer support | ADR 0005, `.scratch/webtorrent-feasibility/` | Prototype completed (seeder → browser WebRTC, 55/55 pieces verified); production support deferred pending native build/link/packaging work |
| Backlog in `.scratch/` | Existing resolved specs plus new `ui-shell-refresh` and `webtorrent-feasibility` | Present |

## Gaps found

1. **UI shell did not match the design brief**: top tab bar instead of permanent
   sidebar; no dedicated History screen; hard-coded zinc/blue palette instead of
   documented tokens; no bundled Inter/IBM Plex Mono fonts; no bundled outline
   icons.
2. **WebTorrent interoperability was unevaluated** despite being required in
   the brief.
3. **Documentation was fragmented**: no single UI design document and no
   prompt-reconciliation audit.
4. Drag-and-drop and grouped Settings sections remain product enhancements
   rather than broken core flows. Multi-file selection, the Library media-card
   grid and player control auto-hide are now implemented.
5. The full GPUI end-to-end torrent journey was verified live on 2026-12-17
   (`.scratch/gpui-torrent-journey/`), closing the last manual journey
   checklist item; true mid-transfer ENOSPC and recovery were fault-injected
   and fixed with regression coverage; A/V lip-sync was measured with a
   frame-barcode + 2 kHz beep fixture (~+36 ms X11, ~−14 ms native Wayland
   software rendering).

## Work completed this session

- `.scratch/ui-shell-refresh/` (spec + tickets 01–03 resolved): design tokens
  with WCAG contrast test, bundled Inter/IBM Plex Mono fonts with OFL notices,
  embedded Lucide icons, permanent sidebar, dedicated History screen, palette
  application, live X11 check, `docs/UI_DESIGN.md`, packaging licence copies.
- `.scratch/webtorrent-feasibility/` (spec + ticket 01 resolved): ADR 0005 and
  a throwaway controlled prototype (outside repo deps) proved libtorrent →
  browser WebTorrent WebRTC piece exchange and recorded build/link/packaging
  blockers; no production dependency change.
- `.scratch/disk-full-recovery/` (spec + tickets 01–02 resolved):
  fault-injected mid-transfer ENOSPC; fixed Resume recovery for errored torrent
  handles and added regression test `resume_recovers_failed_torrent_with_errored_handle`.
- Post-change validation: `cargo fmt --check`, `cargo check --all-targets`,
  `cargo clippy --all-targets` (0 warnings), `cargo test` (**77 passed**),
  relative-doc-link check (107 links, 0 broken), release packaging rebuilt and
  archive inspected for licence notices.
- Live X11 evidence: window 1100x760 at expected coordinates; palette pixels
  matched tokens; OCR confirmed sidebar labels/icons, History heading/empty
  state and three seeded history entries; Continue opened the Player for
  `/tmp/tvp_gui_long.mp4`; `f` toggled 1920x1080 and Escape restored 1100x760.
  Fullscreen is video-only because the native child surface covers GPUI chrome.

## Remaining backlog

- WebTorrent production support remains deferred after the controlled prototype
  completed on 2026-12-17 (see ADR 0005 and `.scratch/webtorrent-feasibility/`):
  published crate link directives, vendored libdatachannel build/packaging,
  reverse-direction and NAT validation remain.
- UI follow-ups listed in `docs/UI_DESIGN.md`: modal/toast/dropdown
  components and unified focus ring, Home clipboard-paste button and richer
  empty states, Downloads density options, History clear/remove, Player
  torrent-vs-buffer indicator, accessibility (screen-reader) verification.
  Drag-and-drop input with overlay, bulk select-all-videos, Library
  filters/sorting and grouped Settings sections are now implemented
  (`.scratch/ui-gap-followups/`); the poster-grid Library, sidebar/fullscreen
  surface bounds, multi-file selection and player-controls auto-hide are
  implemented in `.scratch/ui-layout-refinement/`,
  `.scratch/multi-file-selection/` and `.scratch/player-controls-auto-hide/`.
- Manual verification items in `docs/roadmap/testing.md`.
