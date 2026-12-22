# Stabilize the startup/resume playback test

Fix the recurring parallel-suite flake in
`the_app_starts_on_home_and_never_resumes_playback_by_itself`
(`tests/persistence_and_coordinator.rs`).

## Root cause

The "resumed playback after opening by hand" wait condition was

```rust
p.position >= saved_position - 1.2
```

With the 6-second fixture saved at `1.0 s`, that threshold is `-0.2 s`, so the
loop returned as soon as the player was in `Playing` at mpv's first-frame
position (`0.041666 s`), before the pending resume seek to `1.0 s` had been
applied. The test then shut playback down, saving `0.041666 s` over the history
entry; the second loop iteration (`restore_setting = false`) read that
clobbered value and failed the "the saved position survives" assertion.

It passed standalone when mpv loaded/seeks fast enough before the first poll,
and failed under parallel CPU load.

## Fix

- Wait for the resumed position to actually land near the saved one:
  `p.position >= (saved_position - 0.2).max(0.5)`.
- Document why the first-frame position must not satisfy the resume wait.
- No production code changed; explicit debug instrumentation used during
  diagnosis was removed.

## Verification

- Before: 3 failures out of 8 concurrent runs of the exact test binary (and
  recurring failures in full parallel `cargo test`).
- After: 0 failures out of 40 concurrent runs (5 rounds × 8 processes).
- Full local gate: `cargo fmt --check`, `cargo clippy --tests`, full
  `cargo test --no-fail-fast`.
