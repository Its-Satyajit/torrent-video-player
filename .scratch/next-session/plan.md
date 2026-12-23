# Next session — 2026-12-20

Status: open (items 1, 2 done 2026-12-20; item 3 drafted, needs hardware; item 4
only leaves the human art pass)

Remaining work as of `d263847` (master, in sync with `origin`). Written from a
repo audit, not from ticket statuses: several `.scratch` status lines were stale,
so each item below was checked against the code.

Current health: `cargo fmt --check` clean, `cargo clippy --tests` 0 warnings,
full suite green (161 lib + 22 `debug_ui` + all integration suites).
No `TODO`, `FIXME` or `todo!()` anywhere in `src/`.

---

## 1. Torrent details: folder hierarchy (only real code gap)

Status: done (2026-12-20) — rendered, tested and screenshotted

`src/torrent/files.rs` already has `build_file_entries`, `flatten_file_tree`
and `FileTreeRow`, covered by `builds_hierarchy_entries`. Nothing outside that
module calls `flatten_file_tree`, so it is dead code reachable only from its
own tests, and `src/ui/torrent_details.rs` (the `video_files` / `other_files`
loops around lines 343 and 376) renders a flat list. A torrent laid out as
`Show/Season 1/ep1.mkv` shows bare filenames with no folder rows.

Ticket: `.scratch/slice-ui-completeness/issues/01-folder-hierarchy.md`
(its boxes were never ticked because the UI half was never done).

Work:

- [x] Render `flatten_file_tree` rows in `TorrentDetails`: folder row with a
      collapse toggle and a per-folder select all/none, files indented under
      their folder.
- [x] Keep the current Video / Other split; group within each section.
- [x] Keep `accessibility_id` / `debug_selector` on every row
      (`details.file.<index>.*`, `details.folder.<section>.<path>.*`) so
      snapshots see them. The codebase convention is `details.*`, not the
      `torrent.*` prefix this plan guessed.
- [x] `debug_ui` test: a torrent with two season folders renders folder rows,
      indented files, and toggling a folder selects exactly its files
      (`debug_torrent_details_group_files_into_folders`).
- [x] Screenshot: add a multi-folder fixture to
      `tests/ui_screenshots.rs` (shot `04-torrent-details`) and re-seed the
      baseline with `TVP_UPDATE_SCREENSHOTS=1`.
- [x] Delete the roadmap claim corrected below once it is true.

## 2. Bookkeeping: stale ticket statuses

Status: done (2026-12-20)

15 files still say `Status: in progress (2026-12-18)` / `(2026-12-19)` although
the work shipped:

- `.scratch/app-wide-redesign/{spec.md,issues/01..06}`
- `.scratch/player-redesign/{spec.md,issues/01..05}`
- `.scratch/{backup-restore,plugin-reliability,search-streaming}/spec.md`

Also 85 unticked `- [ ]` boxes in specs whose features exist: `slice-07-release`
(packaging script, `docs/PACKAGING.md`, `docs/LICENSE-AUDIT.md`, ADRs 0001–0004
all present), `slice-05-queue-priority`, `slice-05-thumbnails`,
`slice-06-playback-restore`, `roadmap-modularization`, `slice-ui-completeness`.

Work:

- [x] Set each stale status to `implemented and verified`, citing the test file
      that proves it.
- [x] Tick boxes that are true; leave item 1's UI boxes unticked until done.
- [x] Leave `slice-ui-completeness/issues/01-folder-hierarchy.md` open until
      item 1 landed (now closed with evidence).

## 3. Windows and macOS packaging

Status: Windows done 2026-12-23 (`.scratch/windows-release/`); macOS stays
open — explicitly future work in
`docs/roadmap/slices/slice-07-release.md`; Linux is complete.

- [x] Portable data/config paths — already true via the `dirs` crate
      (`AppPaths::app_default`), the debug-bridge runtime-dir fallback and the
      per-target `xdg-open`/`open`/`explorer` opener; audited 2026-12-20 and
      recorded under "Portability status" in `docs/PACKAGING.md`.
- [x] Windows: `scripts/fetch-mpv-windows.ps1` provisions `mpv.lib` +
      `libmpv-2.dll`, `scripts/package-windows.ps1` builds and zips the release
      (validated on Windows 11 x86_64), `build.rs` copies the DLL next to the
      binary, CI gained a `checks-windows` job and `.github/workflows/release.yml`
      publishes Linux + Windows archives on a `v*` tag. `mpv-NOTICE.txt` ships
      in the zip for the bundled GPLv2+ libmpv.
- [x] Added sibling script `scripts/package-macos.sh` (`.app` bundle plus a
      tarball, ad-hoc signature, rpath/libmpv warning) and documented it and
      the Windows flow in `docs/PACKAGING.md`. macOS remains a draft: never
      run on that platform.
- [ ] Validate macOS on real hardware — no macOS runner here, so building and
      launching the bundle needs access before this can be called done.

## 4. Optional polish

- [x] CI exists (`.github/workflows/ci.yml`, documented in `docs/CI.md`) but is
      **disabled** until a release or the repo going public (`gh workflow
      disable CI`, 2026-12-20): fmt, clippy and the full suite plus the visual
      gate for the opt-in `TVP_VISUAL_GATE=1`. The checks run locally until it
      comes back.
      Verified on the runner 2026-12-20 — all eight shots render, a seeded
      baseline matches, and a deliberately widened torrent-tree indent failed
      the gate at 1.52% changed pixels in `04-torrent-details`. Getting CI green
      also fixed four environment-dependent test assertions (magnet resolver
      timing, piece-straddling bytes for unselected files, preallocated file
      length) and serialised the suites after one SIGSEGV in a parallel run.
- [x] Provider label truncated to `Source · Demo En…` once the `×2` duplicate
      badge was present. Fixed by dropping the redundant `Source · ` prefix (the
      globe icon carries it) and keeping the full sentence as the accessible
      label (`search.result.<i>.source`); `05-discover-duplicates` re-seeded.
- [ ] Human pass over real art: posters and episode stills are placeholder
      letters in every fixture, so poster layout has never been seen with real
      images.

## 5. Decisions — do not implement without asking

- Overlapping Discover releases are **warned, never merged** (heuristic matching
  could hide results or drop providers). Keep it that way.
- Infohash is the global torrent identity; the source plugin is attribution
  only, preserved with `COALESCE` on re-save.
- `TorrentInput::Url` has no infohash until it is fetched, so duplicate
  handling there is the engine's.
- The end card is the single end-of-playback surface; auto-advance is 8 s.
- `resume_position` treats the last 3 s as "finished" so finished media
  restarts. Judgement call.

## Verification for every item

```sh
cargo fmt --check
cargo clippy --tests
cargo test
cargo test --test ui_screenshots -- --ignored --nocapture   # after UI changes
```

Regressions must fail when reverted; UI changes need an a11y assertion and,
for anything visible, a screenshot diff.
