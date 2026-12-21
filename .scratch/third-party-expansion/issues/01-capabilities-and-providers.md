# 01 — Capability model, provider engine, TVmaze and AniList

Status: done

## Scope

- Split `src/media/providers.rs` into `src/media/providers/` (`mod.rs`,
  `tvmaze.rs`, `anilist.rs`).
- `Capability` enum + provider descriptors; `ProviderId::{Tmdb, Omdb, Tvmaze,
  Anilist}`; keyless providers opt-in with persisted non-secret enable flag.
- Versioned cache keys, configurable endpoints (`TVP_TVMAZE_BASE_URL`,
  `TVP_ANILIST_BASE_URL`), POST JSON support, per-attempt quota accounting,
  bounded transient retries, distinct failure kinds, no caching of malformed
  or provider-error bodies.
- TVmaze parsing/scoring (shows/episodes) and AniList GraphQL query/parsing
  (alternate titles, seasons, streamingEpisodes, MAL id), conservative episode
  numbering rules.

## Comments

Implemented: `src/media/providers/` split (`mod.rs`, `tvmaze.rs`, `anilist.rs`), capability descriptors, keyless opt-in flags with legacy-file defaults, v1 cache keys, endpoint overrides, POST GraphQL + GET, per-attempt quota accounting, one bounded retry for TMDB/TVmaze/AniList, distinct failure kinds (invalid key, rate limit, provider error, malformed, timeout, unavailable), and conservative TVmaze/AniList episode/numbering rules. Mock-server integration tests in `tests/providers.rs` cover TVmaze fallback/episode/caching/429/malformed/5xx retry and AniList alternates/seasons/absolute numbering/year retry/GraphQL errors. `cargo test --locked --test providers` (10 passed) and lib tests pass.
