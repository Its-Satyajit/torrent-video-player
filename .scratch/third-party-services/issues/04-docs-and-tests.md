# 04 — Docs, backup note, full verification

Status: done

## Scope

- `docs/MEDIA.md`: external metadata section — Settings → Services flow,
  supported providers and quotas, env fallback, cache TTLs, behaviour when
  unavailable.
- `docs/BACKUP.md` (or the backup section in MEDIA/settings description):
  API keys are stored separately (`providers.json`) and are not included in
  backups/restores.
- Verify `cargo fmt --check`, `cargo clippy --tests`, `cargo test --locked`,
  screenshot baselines unchanged (Settings is not in the pixel gate; re-seed
  if it is), and that a backup archive and `app.log` from a run with keys
  configured contain no key material.

## Comments

Done 2026-12-21.
- `docs/MEDIA.md`: provider service row in the module table and a rewritten
  "Third-party services (external metadata)" section (keys, quota, cache TTLs,
  fallback, env vars, errors, mock-only verification note).
- `docs/BACKUP.md`: `providers.json` listed as never included in backups.
- Tests: `tests/providers.rs` (mock TMDB+OMDb server: cache reuse, fallback,
  daily quota skip, 401/403 rejected key, 429 cooldown, OMDb HTTP-200 key
  errors, test_key, log/snapshot redaction, 0600 file, coordinator key API,
  backup manifest excludes `providers.json`); `tests/external_metadata.rs`
  (env fallback) still passes; migration version assertions updated to 9.
- Verified: `cargo fmt --check`, `cargo clippy --tests` clean,
  `cargo test --locked` all green (one pre-existing flaky timing test in
  `persistence_and_coordinator` passed on rerun and in the full second run),
  `cargo test --locked --test ui_screenshots -- --ignored --nocapture`: 3
  passed, all baselines unchanged (Settings is not in the pixel gate).
