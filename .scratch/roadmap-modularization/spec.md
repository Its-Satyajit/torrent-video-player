# Modular roadmap documentation

## Goal

Make `docs/ROADMAP.md` easy to read, easy to write, and easy to follow by
splitting the 1,479-line monolith into a short index plus focused documents and
one file per vertical slice, with a slice template for future work.

## Scope

- `docs/ROADMAP.md` becomes an index: vision, core journey, slice table with
  links/status, milestones summary, linking rules, document map, and how to use
  or add a slice.
- `docs/roadmap/` topic files: technical decisions, architecture, risks,
  evidence, testing, issue workflow, milestones, slice template.
- `docs/roadmap/slices/slice-00..07-*.md`: one file per original slice,
  preserving its detailed content with consistent navigation and status lines.
- Update internal references (README, `.scratch` spec reference) to the new
  locations.

## Acceptance criteria

- [ ] No roadmap content is lost in the split.
- [ ] Every slice is its own linked file with consistent metadata and nav.
- [ ] A reusable slice template exists.
- [ ] No broken relative links in `docs/ROADMAP.md` or `docs/roadmap/`.
