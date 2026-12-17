# 2026-12-17 — Deep codebase audit

Read-only audit of the full tree at commit `cbc1155` against `docs/ROADMAP.md`,
slice specs, ADRs and packaging/licence docs. Test suite: 67 passing. Clippy:
28 warnings.

Remediation tracker: [.scratch/codebase-audit-2026-12-17/](../../../.scratch/codebase-audit-2026-12-17/spec.md).

## P1 — broken/release-blocking findings

| # | Finding | Ticket | Status |
|---|---|---|---|
| 1 | `Cargo.lock` ignored while packaging uses `--locked`; fresh clone build fails | 01 | resolved |
| 2 | Adding a torrent pre-creates/preallocates all entries and can truncate existing files before selection/validation; failed validation leaks handle | 02 | resolved |
| 3 | `resume_downloads_on_start=false` ignored for saved Queued/Downloading torrents | 03 | resolved |
| 4 | Resume on Failed torrent without handle leaves it stuck Queued | 04 | resolved |
| 5 | Completed/removed downloads unreachable from History Continue | 05 | resolved |
| 6 | Window close/Drop skips orderly shutdown and save position | 06 | resolved |

## P2 — partial / UX findings

| # | Finding | Ticket | Status |
|---|---|---|---|
| 7 | Remove/cancel during metadata resolution fails; late handle leaks | 07 | resolved |
| 8 | Volume not persisted and reset by any settings save; unsaved draft toggles leak when choosing directory | 08 | resolved |
| 9 | Switching torrent playback does not flush previous position; delete-files notification says files kept | 09 | resolved |

## P3 — tests, docs and quality

- End-to-end GPUI torrent scenario in `docs/roadmap/testing.md` is explicitly documented as manual in its Current automation status section.
- Active-transfer pause/resume is covered by `active_download_pause_stops_progress_and_resume_completes` (pauses without growth, resumes, exact bytes).
- Blocked-output-path test now requires a surfaced storage error or Failed state.
- True mid-transfer disk-full failure was fault-injected (`LD_PRELOAD` `ENOSPC` after 1 MB written), exposing and fixing Resume on an errored torrent handle with regression coverage (`resume_recovers_failed_torrent_with_errored_handle`); A/V lip-sync was measured with a frame-barcode + 2 kHz beep fixture (~+36 ms under X11, ~−14 ms under native Wayland software rendering; resolution ~±20–30 ms). Release verification (2026-12-17) confirmed archive install/upgrade, X11 audio output, resize/fullscreen, larger-list rendering/scrolling and project licence GPL-2.0-or-later; native Wayland `wid` embedding is unsupported, and a same-day follow-up implemented libmpv software Render API frames into GPUI with live forced-Wayland playback (docs/ADR 0002 amended).
- Clippy is clean and dead `AppEvent` variants were removed (ticket 11 resolved).
- Slice acceptance checkboxes reconciled: verified criteria are checked; manual/unverified criteria remain unchecked and are listed in `docs/roadmap/testing.md`.

Tickets: 10 (test/docs cleanup, resolved), 11 (clippy/dead events, resolved).

## Remediation outcome

Tickets 01–11 are resolved and covered by tests (full suite: 76 passing,
clippy clean). Release verification (`.scratch/slice-07-release-verification/`)
confirmed archive install/upgrade, X11 audio output, resize/fullscreen, and
native Wayland's explicit unsupported-embedding error. A follow-up landed
native Wayland software rendering through libmpv's `MPV_RENDER_API_TYPE_SW`
into GPUI `RenderImage`s, live-verified with animated playback, PipeWire audio
output and pointer-reveal controls, and A/V sync was measured (~+36 ms X11,
~−14 ms native Wayland software). The full GPUI E2E torrent journey was verified live on 2026-12-17
(`.scratch/gpui-torrent-journey/`); the WebTorrent feasibility prototype was
also completed (ADR 0005, `.scratch/webtorrent-feasibility/`). Remaining future
items (optional GPU-accelerated Wayland Render API, Windows/macOS packaging,
deferred WebTorrent production support) are documented in
`docs/roadmap/testing.md` and slice 7 status.

## What remains solid

Custom mpv stream protocol and token, buffering/seek state machine, error
redaction, filename validation, SQLite migrations, queue priority, thumbnails,
media corpus tests and local playback all match the ADRs.
