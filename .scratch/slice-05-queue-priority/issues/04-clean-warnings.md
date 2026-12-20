# 04 — Clean compiler warnings

Status: resolved

## Acceptance criteria

- [x] `cargo build` and `cargo test --no-run` produce no warnings.
- [x] Remove unused imports, unnecessary `unsafe` blocks around safe calls,
      and dead struct fields (or use them).

## Comments

Implemented and covered by tests; verified with full `cargo test` and warning-free build.
