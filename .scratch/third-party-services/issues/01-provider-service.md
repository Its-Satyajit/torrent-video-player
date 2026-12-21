# 01 — Provider service: secret store, quota ledger, cache, TMDB + OMDb

Status: done

## Scope

- `src/media/external.rs`: keep pure parsing/scoring/types; add OMDb search
  and detail parsing (`parse_omdb_search`, `parse_omdb_details`) mapping into
  `ExternalMatch` (provider `"omdb"`, `external_id` = imdbID, poster URL from
  `Poster`, overview from `Plot`, genres split from `Genre`, year from
  `Year`, kind from `Type`).
- `src/media/providers.rs` (new):
  - `ProviderId::{Tmdb, Omdb}` with name, env key/base names, default
    endpoints, daily budget and minimum request interval.
  - `SecretStore`: `<data_dir>/providers.json` (0600, atomic write), keys +
    per-provider daily usage `{day, count}` + persisted runtime cooldowns;
    custom `Debug` redacts keys; env key fallback.
  - `ProviderCache` over the new SQLite table (`provider_cache`, migration
    v9) with per-kind TTL (search 7 d, details 30 d, negative results cached
    via the raw empty response), `clear_provider`, `clear_all`, `count`,
    `purge_expired`.
  - `ProviderService`: shared `reqwest::Client`, `lookup(query)` trying TMDB
    then OMDb, cache before network, budget + interval + cooldown checks,
    `test_key(provider, key)` (TMDB `GET /configuration`, OMDb `s=test`),
    sanitized errors (`without_url`, no params), `statuses()` snapshot.
- Unit tests: secret store permissions/round-trip/no key in Debug, budget
  exhaustion and day rollover, TTL cache behaviour, error sanitization, OMDb
  parsing/scoring.

## Comments

Done 2026-12-21.
- `src/media/providers.rs` implements `ProviderId`, `SecretStore` (0600,
  atomic write, usage ledger `{day, count}` persisted before each request,
  env fallback, redacted `Debug`), `ProviderCache` (migration v9 table),
  `ProviderService` (shared `reqwest::Client`, cache-before-network, daily
  budget, 250 ms min interval, 429/`Retry-After` and 60 s unavailable
  cooldowns, key-rejected state, sanitized `ProviderFailure` errors, TMDB
  season/episode details, OMDb search + details fallback, async `test_key`).
- `src/media/external.rs` is now pure parsing/scoring plus OMDb parsing
  (`parse_omdb_search`, `parse_omdb_details`, `omdb_error_classify`);
  `ExternalConfig` and its HTTP `lookup` were removed. OMDb HTTP-200 error
  bodies are classified before anything is cached.
- Deviation: cooldowns and key-rejected state are in-memory only (reset on
  restart); daily usage and keys persist. Shortcut: `in-memory cooldowns` →
  persist in `providers.json` if a restart-loop against a rate-limited
  provider ever matters.
