# Roadmap — Torrent Video Player

**Evidence-based, vertical-slice development plan**
**Stack:** Rust · GPUI-CE · librqbit · libmpv

**Roadmap principle:** Build complete user journeys, not isolated backend and frontend layers.

---

## How to read this roadmap

This file is the index. Each slice has its own file under
[`docs/roadmap/slices/`](roadmap/slices/), and shared guidance lives in
[`docs/roadmap/`](roadmap/).

- **Start here:** read [Product vision](#product-vision) and
  [Architecture](roadmap/architecture.md).
- **Pick work:** use [Roadmap at a glance](#roadmap-at-a-glance) and open that
  slice file. Slices contain scope, implementation tasks, failure cases,
  acceptance criteria, tests and evidence.
- **Write work:** copy
  [`docs/roadmap/slices/_template.md`](roadmap/slices/_template.md) for new
  slices, and track implementation as `.scratch/<feature-slug>/spec.md` plus
  numbered issue files ([issue workflow](roadmap/issue-workflow.md),
  [`docs/agents/issue-tracker.md`](agents/issue-tracker.md)).
- **Verify work:** checklists are the verification contract. Each slice's
  **Implementation status** line records what is currently implemented and
  points at its tests/docs.

### Document map

| Document | What it covers |
|---|---|
| [`roadmap/technical-decisions.md`](roadmap/technical-decisions.md) | Stack choices, verified API capability, WebTorrent evaluation, licensing decision |
| [`UI_DESIGN.md`](UI_DESIGN.md) | Design tokens, bundled fonts/icons, shell layout, screens, UI gaps |
| [`MEDIA.md`](MEDIA.md) | Video-only Discover, content classification, subtitle and artwork management, media library model, external metadata |
| [`SEARCH_PLUGINS.md`](SEARCH_PLUGINS.md) | qBittorrent Nova 3 search plugin compatibility: pinned upstream, runtime, trust model, tested plugins |
| [`UX_REDESIGN.md`](UX_REDESIGN.md) | Premium streaming UX redesign brief, UX audit, design system, slice plan (`.scratch/ux-redesign/`) |
| [`DEBUG_BRIDGE.md`](DEBUG_BRIDGE.md) | Development-only debug bridge, UI/state snapshots, stable IDs, screenshots, overlay, GPUI interaction tests |
| [`DOWNLOAD_PRIORITY.md`](DOWNLOAD_PRIORITY.md) | Playback-aware download priority: session cap tiers, prefetching the next episode, settings |
| [`CI.md`](CI.md) | GitHub Actions workflow (currently disabled), what it checks, the screenshot gate, re-activation criteria |
| [`roadmap/architecture.md`](roadmap/architecture.md) | Modular monolith, module boundaries, architectural rules |
| [`roadmap/slices/`](roadmap/slices/) | One file per vertical slice, plus [`_template.md`](roadmap/slices/_template.md) |
| [`roadmap/risks.md`](roadmap/risks.md) | Risk register and the three critical engineering rules |
| [`roadmap/evidence.md`](roadmap/evidence.md) | Evidence vs. assumption matrix and primary references |
| [`roadmap/testing.md`](roadmap/testing.md) | Test levels and end-to-end scenario |
| [`roadmap/audits/2026-12-17-codebase-audit.md`](roadmap/audits/2026-12-17-codebase-audit.md) | Deep audit findings and remediation tracker |
| [`roadmap/audits/2026-12-17-master-prompt-reconciliation.md`](roadmap/audits/2026-12-17-master-prompt-reconciliation.md) | Master-prompt audit, documentation map, new backlog |
| [`roadmap/issue-workflow.md`](roadmap/issue-workflow.md) | `.scratch/` specs, tickets, and slice workflow |
| [`roadmap/milestones.md`](roadmap/milestones.md) | Release milestones, MVP definition, development order |

**Open work:** every slice is implemented for Linux; the audited list of what
is left — running the drafted Windows/macOS packages on real hardware, the
screenshot gate waiting on CI being re-enabled, optional polish — lives in
[`.scratch/next-session/plan.md`](../.scratch/next-session/plan.md).

---

## Product vision

Build a native desktop application that allows users to add BitTorrent links, inspect their contents, download selected video files, and play videos directly inside the application.

The application must support streaming before the entire torrent finishes downloading, including seeking to sections that have not yet downloaded.

There must be no separately launched video player process.

### Core user journey

```text
Launch application
       |
       v
Paste magnet link / Open .torrent
       |
       v
Resolve torrent metadata
       |
       v
Inspect files
       |
       v
Select video
       |
       v
Choose download location
       |
       v
Start download
       |
       v
Play video before download completes
       |
       v
Pause / Resume / Seek
       |
       v
Continue downloading in background
       |
       v
Close and reopen application
       |
       v
Restore download and playback state
```

This is the journey that the roadmap should progressively implement.

---

## Roadmap at a glance

| Slice | Outcome | Milestone | State |
|---|---|---|---|
| [Slice 0 — Technical feasibility spike](roadmap/slices/slice-00-feasibility.md) | Technical prototype + ADRs | M0 | Implemented |
| [Slice 1 — Local video playback](roadmap/slices/slice-01-local-player.md) | Native player with a real video surface | M1 | Implemented |
| [Slice 2 — Add torrent and inspect contents](roadmap/slices/slice-02-torrent-inspection.md) | Add torrent, inspect file tree | M2 | Implemented |
| [Slice 3 — Download and manage a selected video](roadmap/slices/slice-03-download-manager.md) | Download manager with progress controls | M3 | Implemented |
| [Slice 4 — Stream an incomplete torrent video](roadmap/slices/slice-04-torrent-streaming.md) | Stream + seek before download completes (**MVP**) | M4 | Implemented |
| [Slice 5 — Library and multiple downloads](roadmap/slices/slice-05-library.md) | Library, queue priority, thumbnails | M5 | Implemented |
| [Slice 6 — Persistence and recovery](roadmap/slices/slice-06-persistence.md) | Restart-safe downloads and playback | M6 | Implemented |
| [Slice 7 — Reliability, security and distribution](roadmap/slices/slice-07-release.md) | Hardening, packaging, licence audit | M7 | Implemented for Linux; Windows/macOS future |

**Slice rules:** each slice must produce a working application increment. A
slice is not complete when its backend functions compile — it is complete when
the user can perform its described journey through the actual application.

State reflects this repository: automated tests cover each slice; a live X11
smoke pass verified the window, embedded video surface and keyboard shortcuts
(see `.scratch/gui-smoke-verification/`), while a broader visual review remains
manual. A 2026-12-17 whole-codebase audit found P1/P2/P3 gaps; P1 and main P2
remediation landed (tickets 01–09, 11 resolved, 74 tests passing, clippy clean).
All audit tickets 01–11 are resolved. Release verification confirmed archive
install/upgrade, X11 audio output and resizing/fullscreen; native Wayland now
renders libmpv software frames into GPUI images (X11/XWayland remains preferred
when `DISPLAY` is set). Project licence settled as GPL-2.0-or-later. The UI shell refresh adds the
top navigation, History screen, design tokens, bundled Geist / Geist Mono
fonts and embedded Lucide icons via `gpui-icons` (see
[`UI_DESIGN.md`](UI_DESIGN.md) and
[`roadmap/audits/2026-12-17-master-prompt-reconciliation.md`](roadmap/audits/2026-12-17-master-prompt-reconciliation.md)).
WebTorrent WebRTC support was evaluated with a controlled prototype: libtorrent
with the `webtorrent` feature seeded a local video to a browser WebTorrent
peer over WebRTC, all pieces hash-verified and range/stream reads matched;
production support remains deferred due to native build/link and packaging
cost ([ADR 0005](adr/0005-webtorrent-interoperability.md)). True
mid-transfer ENOSPC and Resume recovery were fault-injected and fixed with
regression coverage. A development-only GPUI debug bridge now provides
structured UI/state snapshots, stable component IDs, structured logs,
X11 screenshots, scripted UI interactions and a `Ctrl+Shift+D` overlay, backed
by automated GPUI interaction tests ([`DEBUG_BRIDGE.md`](DEBUG_BRIDGE.md));
release builds compile it out. The full GPUI end-to-end torrent journey
(magnet clipboard paste → select → throttled download → play before complete →
seek/buffering → resume → clean close → restart recovery → byte-identical
completion) was verified live on X11 on 2026-12-17 (`.scratch/gpui-torrent-journey/`,
details in [`roadmap/testing.md`](roadmap/testing.md)). The UI gap follow-ups
landed (`.scratch/ui-gap-followups/`): drag-and-drop `.torrent`/video input
with overlay, bulk select-all-videos, Library filter/sort chips, and grouped
Settings sections. Remaining future items are the optional GPU-accelerated
Wayland Render API and Windows/macOS packaging, the remaining UI gaps listed in
[`UI_DESIGN.md`](UI_DESIGN.md) (modal/toast/dropdown components, clipboard
paste button, downloads density, history clear, player buffer indicator,
screen-reader verification) and the manual verification items in
[`roadmap/testing.md`](roadmap/testing.md); WebTorrent support remains deferred
after prototype evaluation (ADR 0005).

## Milestones

Outcome-based milestones (no calendar estimates):

| Milestone | What you will have |
|---|---|
| M0 | GPUI video rendering and torrent streaming prototypes |
| M1 | Standalone in-app local video player |
| M2 | Torrent input and inspection |
| M3 | Functional torrent download manager |
| M4 | Incomplete torrent video playback (**MVP**) |
| M5 | Library and concurrent download management |
| M6 | Restart-safe application |
| M7 | Hardened, installable first release |

**Minimum viable release (M4):** open the app, add a magnet/torrent, inspect
contents, select a video, download it, play before completion, pause/resume,
seek to undownloaded sections, buffer while data arrives, and keep downloading
independently. Full detail and the ordered development priority are in
[`roadmap/milestones.md`](roadmap/milestones.md).

## Adding or changing a slice

1. Copy [`roadmap/slices/_template.md`](roadmap/slices/_template.md) to
   `docs/roadmap/slices/slice-NN-<slug>.md`.
2. Fill the slice file and add a row to [Roadmap at a glance](#roadmap-at-a-glance).
3. Create `.scratch/<feature-slug>/spec.md` and numbered issues under
   `.scratch/<feature-slug>/issues/` (see
   [`roadmap/issue-workflow.md`](roadmap/issue-workflow.md)).
4. Implement and test; mark tickets resolved and update the slice's
   **Implementation status** line.
5. If a technical decision or architecture rule changes, update
   [`roadmap/technical-decisions.md`](roadmap/technical-decisions.md),
   [`roadmap/architecture.md`](roadmap/architecture.md), or add an ADR under
   `docs/adr/`.
