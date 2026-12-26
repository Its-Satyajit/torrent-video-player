# Issue-driven development workflow

Work is tracked as local markdown under `.scratch/`. Keep the existing
`.scratch/` approach and organize tickets around complete vertical slices.
`docs/agents/issue-tracker.md` is the canonical convention; this page
summarizes how roadmap slices turn into tickets. Keep `AGENTS.md` as the
canonical instruction file and make `CLAUDE.md` point to it rather than
duplicating instructions.

## Layout

```text
.scratch/
├── <feature-slug>/
│   ├── spec.md                 # what/why for this feature or slice
│   └── issues/
│       ├── 01-<slug>.md        # one ticket per file
│       └── 02-<slug>.md
├── slice-07-release/           # examples already in this repo
├── slice-05-queue-priority/
├── slice-05-thumbnails/
└── ...
```

Architecture decision records live in `docs/decisions/` (`NNNN-<slug>.md`).
`AGENTS.md` is the canonical instruction file; `CLAUDE.md` points to it.

## Ticket file shape

```text
# NN - Short outcome title

Status: open

## Acceptance criteria

- [ ] A testable, observable outcome.
```

Set `Status: open` / `resolved` near the top. Append conversation history
under a `## Comments` heading. Number issues from `01`; never use a single
combined tickets file.

## Feature spec shape

Each `.scratch/<feature-slug>/spec.md` uses this shape:

```text
# Feature specification

## Goal
What can the user accomplish?

## User journey
The actions the user takes.

## Scope
What is included?

## Architecture
Which modules and libraries are involved?

## Implementation
Concrete development tasks.

## Failure cases
What can go wrong?

## Acceptance criteria
How will completion be verified?

## Tests
Unit, integration and end-to-end tests.

## Evidence
Official documentation and verified API assumptions.

## Out of scope
What will not be implemented in this slice?
```

## Rules for tickets

1. A ticket should produce a testable outcome.
2. Avoid tickets such as "implement backend" or "build frontend."
3. Every user-facing feature should connect its UI to the real backend.
4. Every ticket must have explicit acceptance criteria.
5. A ticket cannot be marked complete just because it compiles.
6. Any unverified integration assumption should create a separate
   investigation ticket.

## Slice workflow

1. Copy `docs/roadmap/slices/_template.md` to `docs/roadmap/slices/slice-NN-slug.md`.
2. Fill the slice file and add it to the at-a-glance table in `docs/ROADMAP.md`.
3. Create `.scratch/<feature-slug>/spec.md` and numbered issue files.
4. Implement, test, and update the ticket `Status:` lines and the slice
   `Implementation status:` line.

---

[← Back to roadmap index](../ROADMAP.md)
