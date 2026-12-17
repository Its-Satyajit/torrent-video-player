# 11 — Clean clippy warnings and dead AppEvent variants

Status: resolved

## Acceptance criteria

- [x] `cargo clippy --all-targets` is clean or has documented allow reasons.
- [x] Unused AppEvent variants and match arms are removed.

## Comments

## Comments

Resolved: removed unused `AppEvent` variants/match arms and fixed all clippy warnings (`cargo clippy --all-targets` now clean).
