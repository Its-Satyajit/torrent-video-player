# 07 — Upgrade migration test (v2 → v3)

Status: resolved

## Acceptance criteria

- [ ] Test opens a database created with the v2 schema and existing torrent rows.
- [ ] Opening with current code migrates to v3 and keeps rows with priority 0.
- [ ] Adding a new column via migration works on a non-empty database.

## Comments

Implemented and verified in tests/failure_flows.rs and tests/persistence_and_coordinator.rs.
