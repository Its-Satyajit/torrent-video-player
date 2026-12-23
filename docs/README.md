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
| [`UI_DESIGN.md`](UI_DESIGN.md) | Redirect to `design/` (kept so existing links resolve) |
| [`getting-started/first-run.md`](getting-started/first-run.md) | What a new user sees on a fresh install |
| [`design/`](design/) | the specs the redesign produced (see above) |
| [`product/features/media.md`](product/features/media.md) | Media discovery, classification, subtitles and artwork (`MEDIA.md` redirects here) |
| [`engineering/media-architecture.md`](engineering/media-architecture.md) | Media service structure and resource behaviour |
| [`engineering/testing.md`](engineering/testing.md) | Test strategy, commands and the media pipeline suite |
| [`SEARCH_PLUGINS.md`](SEARCH_PLUGINS.md) | qBittorrent Nova search plugins |
| [`INTEGRATIONS.md`](INTEGRATIONS.md) | External metadata providers and services |
| [`DOWNLOAD_PRIORITY.md`](DOWNLOAD_PRIORITY.md) | Playback-aware ordering and bandwidth |
| [`BACKUP.md`](BACKUP.md) | Backup and restore |
| [`engineering/architecture.md`](engineering/architecture.md) | Module boundaries, services, data flow |
| [`engineering/configuration.md`](engineering/configuration.md) | Every `TVP_*` environment variable, defaults, consumers |
| [`PERFORMANCE.md`](PERFORMANCE.md) | How performance is measured and the budgets |
| [`PACKAGING.md`](PACKAGING.md) | Linux packaging; macOS/Windows drafts |
| [`CI.md`](CI.md) | Local gate and the (disabled) GitHub workflow |
| [`engineering/debug-bridge.md`](engineering/debug-bridge.md) | Development-only inspection bridge and its protocol (`DEBUG_BRIDGE.md` redirects here) |
| [`LICENSE-AUDIT.md`](LICENSE-AUDIT.md) | Third-party licences |
| [`adr/`](adr/) | Architecture decision records (0001–0008) |
| [`agents/`](agents/) | How work is tracked and domain docs are laid out |
| [`roadmap/`](roadmap/) | Slices, testing strategy, evidence, historical audits |

## Historical documents

These explain a moment in time and are **not** the current specification. Where
they describe behaviour, the current document above takes precedence.

- [`ux/ux-audit.md`](ux/ux-audit.md) — first-run usability audit (findings
  F1–F27) and the plan that followed it (`UX_FIRST_TIME_AUDIT.md` redirects
  here).
- [`ux/ux-history.md`](ux/ux-history.md) — the 2026-12-18 product UX redesign
  (brief, audit, slice plan, verification; `UX_REDESIGN.md` redirects here).
- [`roadmap/audits/`](roadmap/audits/) — the 2026-12-17 codebase and
  reconciliation audits.

## Consolidation in progress

The documents above grew organically and a few subjects are explained in more
than one place (keyboard shortcuts, environment variables, accessibility).
A consolidation into focused documents under `getting-started/`, `product/`,
`design/`, `engineering/`, `ux/` and `decisions/` is planned; until it lands,
treat the table above as the list of canonical homes.
