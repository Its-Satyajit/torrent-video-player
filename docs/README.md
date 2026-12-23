# Documentation

This directory is the design record for Torrent Video Player. Start here.

## Rules

1. **One authoritative home.** Every feature, design decision, specification or
   benchmark has exactly one canonical document.
2. **Link, don't duplicate.** Other documents refer to the canonical one instead
   of restating it. If two documents disagree, the canonical one wins and the
   other gets a link.
3. **History is not specification.** Audits, investigations and redesign
   rationale explain *why* something changed; they are marked as historical.
   Current behaviour is described in the current documents below.

## Current documents

| Document | Covers |
|---|---|
| [`../README.md`](../README.md) | Product overview, install, configuration |
| [`ROADMAP.md`](ROADMAP.md) | Direction, slices and acceptance criteria (`roadmap/`) |
| [`design/`](design/) | Design system: [`principles.md`](design/principles.md) (tokens, layout, screens), [`components.md`](design/components.md), [`interactions.md`](design/interactions.md) (the canonical keyboard shortcut table), [`accessibility.md`](design/accessibility.md) |
| `MEDIA.md`, `SEARCH_PLUGINS.md`, `INTEGRATIONS.md`, `BACKUP.md`, `DOWNLOAD_PRIORITY.md`, `PERFORMANCE.md`, `PACKAGING.md`, `CI.md`, `LICENSE-AUDIT.md`, `DEBUG_BRIDGE.md`, `UI_DESIGN.md`, `UX_REDESIGN.md`, `UX_FIRST_TIME_AUDIT.md` | Old paths; each is a redirect stub kept so existing links resolve |
| [`getting-started/installation.md`](getting-started/installation.md) | Prerequisites, build and first launch |
| [`getting-started/first-run.md`](getting-started/first-run.md) | What a new user sees on a fresh install |
| [`design/`](design/) | the specs the redesign produced (see above) |
| [`product/features/media.md`](product/features/media.md) | Media discovery, classification, subtitles and artwork (`MEDIA.md` redirects here) |
| [`engineering/media-architecture.md`](engineering/media-architecture.md) | Media service structure and resource behaviour |
| [`engineering/testing.md`](engineering/testing.md) | Canonical test strategy, commands, media pipeline suite and GPUI interaction tests (`roadmap/testing.md` redirects here) |
| [`product/features/search-plugins.md`](product/features/search-plugins.md) | qBittorrent Nova search plugins |
| [`product/features/integrations.md`](product/features/integrations.md) | External metadata providers and services |
| [`product/features/download-priority.md`](product/features/download-priority.md) | Playback-aware ordering and bandwidth |
| [`product/features/backup.md`](product/features/backup.md) | Backup and restore |
| [`engineering/architecture.md`](engineering/architecture.md) | Module boundaries, services, data flow |
| [`engineering/configuration.md`](engineering/configuration.md) | Every `TVP_*` environment variable, defaults, consumers |
| [`engineering/performance.md`](engineering/performance.md) | How performance is measured and the budgets |
| [`engineering/cross-platform.md`](engineering/cross-platform.md) | Linux and Windows packaging; macOS draft |
| [`engineering/ci.md`](engineering/ci.md) | Local gate and the (disabled) GitHub workflow |
| [`engineering/debug-bridge.md`](engineering/debug-bridge.md) | Development-only inspection bridge and its protocol (`DEBUG_BRIDGE.md` redirects here) |
| [`engineering/license-audit.md`](engineering/license-audit.md) | Third-party licences |
| [`decisions/`](decisions/) | Architecture decision records (0001–0008), index and [`rationale.md`](decisions/rationale.md) |
| [`agents/`](agents/) | How work is tracked and domain docs are laid out |
| [`roadmap/`](roadmap/) | Slices, evidence, issue workflow, milestones, risks |

## Directory map

- `getting-started/` — `installation.md`, `first-run.md`
- `product/features/` — `media.md`, `search-plugins.md`, `integrations.md`,
  `download-priority.md`, `backup.md`
- `design/` — `principles.md`, `components.md`, `interactions.md`,
  `accessibility.md`
- `engineering/` — `architecture.md`, `media-architecture.md`,
  `configuration.md`, `performance.md`, `testing.md`, `cross-platform.md`,
  `ci.md`, `license-audit.md`, `debug-bridge.md`
- `ux/` — `ux-audit.md`, `ux-history.md`
- `decisions/` — ADRs 0001–0008, [index](decisions/README.md), `rationale.md`
- `roadmap/` — slices `slice-00`…`slice-07` and `_template.md` (indexed in
  [`ROADMAP.md`](ROADMAP.md)), plus `evidence.md`, `milestones.md`, `risks.md`,
  `issue-workflow.md`
- `agents/` — `domain.md`, `issue-tracker.md`
- `assets/` — [`assets/README.md`](assets/README.md)

## Historical documents

These explain a moment in time and are **not** the current specification. Where
they describe behaviour, the current document above takes precedence.

- [`ux/ux-audit.md`](ux/ux-audit.md) — first-run usability audit (findings
  F1–F27) and the plan that followed it (`UX_FIRST_TIME_AUDIT.md` redirects
  here).
- [`ux/ux-history.md`](ux/ux-history.md) — the 2026-12-18 product UX redesign
  (brief, audit, slice plan, verification; `UX_REDESIGN.md` redirects here).
- `roadmap/audits/` — the 2026-12-17 codebase and
  reconciliation audits.

## Consolidation in progress

The documents above grew organically and a few subjects are explained in more
than one place (keyboard shortcuts, environment variables, accessibility).
A consolidation into focused documents under `getting-started/`, `product/`,
`design/`, `engineering/`, `ux/` and `decisions/` is planned; until it lands,
treat the table above as the list of canonical homes.
