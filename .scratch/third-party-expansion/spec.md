# Third-party integrations expansion: capabilities, TVmaze, AniList, availability

Status: done (2026-12-21)

## Goal

Extend third-party integrations along capability boundaries instead of one
universal metadata chain. Keep TMDB/OMDb behavior and guarantees, add TVmaze
and AniList as optional metadata fallbacks, add match provenance and
alternate-title evidence, and add TMDB/JustWatch streaming availability as a
separate capability. Document deferred integrations with prerequisites.

## Design

- Capabilities: `Metadata`, `Artwork`, `Subtitles`, `SkipTimestamps`,
  `Availability`, `AccountSync` modelled on provider descriptors. Metadata
  providers: TMDB, OMDb, TVmaze (keyless, opt-in), AniList (keyless, opt-in).
  Availability: TMDB watch providers, with JustWatch attribution; never a video
  source.
- Keys stay in `providers.json` (0600), never logged/snapshotted/backed up;
  keyless provider enable flags are non-secret and stored in the same file
  with serde defaults. Old files and DB rows load unchanged; no schema
  migration required (`provider_cache` and `media_items.payload_json` reuse).
- Match provenance: `ExternalMatch` carries matched title/variant and
  `MatchEvidence`; `MediaItem.metadata_provenance` records provider, id,
  matched title/field, confidence, supplied fields, evidence and external ids
  (AniList→MAL). User-corrected fields remain authoritative.
- Cache keys include a schema version prefix (`v1`) and normalized request
  identity. Malformed responses and provider errors are never cached; negative
  valid results are. Quota accounting counts every HTTP attempt, including
  retries. 401/403, 429 (`Retry-After`), provider error bodies, malformed
  responses, timeouts and unavailable services are classified distinctly.
- Provider APIs verified from official docs:
  - TVmaze: https://www.tvmaze.com/api (free public API, 20 calls/10 s per IP,
    CC BY-SA 4.0 attribution/ShareAlike; premium plans change licensing).
  - AniList: https://docs.anilist.co/guide/rate-limiting (90/min, currently
    degraded to 30/min; 429 + Retry-After + GraphQL errors) and Media/fields
    reference (`idMal`, `title`, `synonyms`, `streamingEpisodes`, ...).
  - TMDB watch providers: official reference states JustWatch attribution
    required and link to the supplied TMDB URL; TMDB attribution notice
    required in About/Credits.
- Deferred (documented in `docs/INTEGRATIONS.md`): OpenSubtitles (needs
  app-level consumer key, account/JWT, download quota), AniSkip (skip marker
  feature + MAL id + opt-in player UX), Trakt/Simkl/AniList account sync
  (OAuth/account subsystem), public-domain catalogs (separate catalog),
  TheTVDB/Fanart.tv, Wikidata, music metadata, community submissions.

## Tickets

- [x] `issues/01-capabilities-and-providers.md`
- [x] `issues/02-provenance-and-matching.md`
- [x] `issues/03-availability-capability.md`
- [x] `issues/04-settings-ui-and-state.md`
- [x] `issues/05-tests-and-docs.md`
