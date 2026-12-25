# Agent and contributor conventions

`AGENTS.md` is the single source of truth; `CLAUDE.md` links here.

## Issue tracker

Work is tracked as markdown notes under a local, uncommitted `.scratch/`
directory (`docs/agents/issue-tracker.md` describes the layout). Nothing in
`.scratch/` is part of the published repository.

## Engineering pipeline

Work runs through four stages, in order: triage → to-spec → to-tickets →
implementation. Implement from a ticket, not straight from a hunch.

## Domain docs

Single-context layout: one `GLOSSARY.md` plus `docs/decisions/` at the repo root.
See `docs/agents/domain.md`.

## Working mode

- Smallest complete change that does the job. Before adding code, ask whether
  it needs to exist (YAGNI); prefer the standard library, the platform, or
  existing code over a new abstraction, dependency or boilerplate.
- Mark deliberate simplifications in a comment:
  `shortcut: <ceiling>, <upgrade path>`.
- After a section or feature is complete, run compaction.

## Context hygiene

- Never `read` a raw image (PNG/JPEG/WebP) straight into context — every read stays in
  history, and a 2–3 MB screenshot alone can fill the context window
  (`context_too_long`). Shrink it first: `smallshot <file>` (writes a ≤200 KB JPEG to
  `/tmp`), then `read` that copy; or crop to the region that matters.
- On text-only models (e.g. deepseek), use `look_at_image` instead of `read` on images.
- Read at most one image per turn, and never re-read an image already in the conversation.
- Truncate large command output with `head`/`grep`/`jq`; use the context-mode `ctx_*`
  MCP tools for long command output.
- If a session reports "This conversation is too long": run `/compact`, or `/new` if
  compaction still fails.

## Verification gate

Before calling anything done:

- `cargo fmt --check`
- `cargo clippy --tests` with no warnings
- `cargo test --no-fail-fast` green
- the opt-in screenshot gate (`cargo test --test ui_screenshots -- --ignored`,
  baselines in `target/ui-screens/baseline/`, never committed)

## Git workflow

Branch or stack changes with GitButler (`but`) when it is in use, otherwise
plain `git`; use `gh` for GitHub pull request and issue actions.

## Documentation

Rules (in `docs/README.md`): every subject has one authoritative document, other
documents link to it instead of repeating it, and historical audits never
compete with the current specification.

`docs/` holds the published design record: `docs/roadmap/` (slices and
acceptance criteria), `docs/decisions/` (decisions), `docs/UI_DESIGN.md`,
`docs/UX_REDESIGN.md`, `docs/UX_FIRST_TIME_AUDIT.md`, `docs/PERFORMANCE.md`,
`docs/MEDIA.md`, `docs/SEARCH_PLUGINS.md`, `docs/PACKAGING.md`,
`docs/CI.md`. Keep docs true to the code and to the tests that prove a claim.
`docs/README.md` is the index; add a new document there when you add a file.
