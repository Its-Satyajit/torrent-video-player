# 06 — Remaining failure-case coverage (no peers, abrupt stop, write errors)

Status: resolved

## Acceptance criteria

- [ ] Metadata resolution with no peers times out cleanly and quickly (no panic).
- [ ] Download interrupted by dropping the manager without pause recovers on reopen
      and produces byte-identical output.
- [ ] A storage write failure during download is surfaced as an error/status,
      does not crash, and the torrent can still be removed.

## Comments

Implemented and verified in tests/failure_flows.rs and tests/persistence_and_coordinator.rs.
