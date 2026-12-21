# 05 — Mock tests, docs and deferred integration plans

Status: done

## Scope

- Mock server tests for TVmaze/AniList/availability: success, cache, fallback,
  quota/retry accounting, 429/Retry-After, malformed/provider errors, disabled
  providers, redaction, old providers.json compatibility, user-correction
  precedence, backup exclusion.
- `docs/INTEGRATIONS.md` (capabilities, implemented providers, attribution and
  terms review items, deferred integrations with prerequisites and staged
  plans); update MEDIA/BACKUP docs.

## Comments

Added mock-server tests in `tests/providers.rs` (10 passed) covering success/cache/fallback/quota + per-attempt retry accounting, 429 Retry-After, malformed/provider errors, GraphQL error classification, disabled providers, redaction/0600, legacy providers.json compatibility, availability caching/attribution, backup exclusion; unit tests for provenance, user corrections, episode scoping, availability state, legacy MediaItem JSON and match scoring; debug_ui tests for Services and details UI. Wrote `docs/INTEGRATIONS.md` (capabilities, providers, attribution/terms review items, deferred integrations with prerequisites/staged plans), updated `docs/MEDIA.md`, `docs/BACKUP.md` and `README.md`. Final checks: `cargo fmt --check`, `cargo clippy --tests`, `cargo test --locked`, `cargo test --locked --test ui_screenshots -- --ignored --nocapture`. No live network or real keys were used.
