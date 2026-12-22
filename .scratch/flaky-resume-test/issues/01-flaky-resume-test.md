# Stabilize the startup/resume playback test

Status: Done

Source: recurring parallel-suite flake in `tests/persistence_and_coordinator.rs`.
Spec: `../spec.md`.

## Scope

- Fix the resume wait threshold so first-frame position cannot satisfy it.
- Remove temporary `[DEBUG-flake]` instrumentation.
- Stress-verify the exact test in parallel and run the full gate.

## Comments

Done (2026-12-22): the test's resume wait now uses
`(saved_position - 0.2).max(0.5)` instead of a negative threshold; 0/40
parallel runs failed after the fix (3/8 failed before).
