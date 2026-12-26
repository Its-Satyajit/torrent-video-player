# Third-party integrations

This document records the provider architecture, the four integrated metadata
providers, the separate streaming-availability capability, the attribution and
terms items that need product/legal review before distribution, and the
deferred integrations with their prerequisites and staged plans.

The app works with no providers enabled, no keys, and unreachable services.
All network lookups run off the UI thread.

## Capability boundaries

Providers are grouped by capability, not by a single generic fallback list:

| Capability | Meaning | Implemented today |
|---|---|---|
| `Metadata` | Title, year, overview, genres, episode metadata | TMDB, OMDb, TVmaze, AniList |
| `Artwork` | Posters, season/backdrop art | TMDB, OMDb, TVmaze, AniList |
| `Availability` | Where to watch (links only, never a video source) | TMDB Watch Providers (JustWatch data) |
| `Subtitles` | Subtitle search/download | **Deferred** (OpenSubtitles) |
| `SkipTimestamps` | Intro/outro skip markers | **Deferred** (AniSkip) |
| `AccountSync` | Lists, scrobbling, watch history sync | **Deferred** (Trakt/Simkl/AniList) |

A metadata provider is never assumed to supply subtitles, skip timestamps,
availability or account sync. Each capability has its own consent toggle where
it touches user data or external accounts.

## Implemented metadata providers

Metadata lookup order:

- **Anime** category: TMDB → AniList → TVmaze → OMDb
- **Everything else**: TMDB → TVmaze → OMDb

Every provider row in **Settings → Services** shows
status, usage, capabilities and **Test**; keyed providers also have a masked
key field, **Save** and **Remove**; keyless providers have **Enable/Disable**.
Disabled, unconfigured, rejected, cooling-down and daily-limit-reached
providers are skipped without network calls.

### TMDB (`ProviderId::Tmdb`, keyed, preferred)

- Endpoints: `/search/movie`, `/search/tv`, `/tv/{id}/season/{n}`,
  `/movie/{id}/watch/providers`, `/tv/{id}/watch/providers`; images from the
  configured TMDB image base.
- Key: Settings (`providers.json`, mode `0600`) or `SWARMIO_TMDB_API_KEY`.
- Endpoint overrides: `SWARMIO_TMDB_BASE_URL`, `SWARMIO_TMDB_IMAGE_BASE`.
- Capabilities: metadata, artwork, availability.
- Cache keys: `v1:tmdb:search:{movie|tv}:{normalized_title}:y{year|-}`,
  `v1:tmdb:season:{id}:{season}`, `v1:tmdb:watch:{movie|tv}:{id}`.
- TV results carry `original_title` / `original_name` as alternate titles.
  Episode metadata is applied only when the parsed season/episode matches the
  query.

### OMDb (`ProviderId::Omdb`, keyed, fallback)

- Endpoints: `s=` search plus one `i=` detail call.
- Key: Settings or `SWARMIO_OMDB_API_KEY`; override `SWARMIO_OMDB_BASE_URL`.
- Local daily budget: 1,000 requests/day (free-plan limit), counted before
  every HTTP attempt including retries and persisted per UTC day.
- No automatic retry (`max_retries = 0`) to protect the small quota.
- Cache keys: `v1:omdb:search:{type}:{normalized_title}:y{year|-}`,
  `v1:omdb:details:{imdb_id}`.
- OMDb returns HTTP 200 with `Response: "False"` for errors; these bodies are
  classified into invalid-key, quota/rate-limit, not-found or generic provider
  errors and are never cached as matches.

### TVmaze (`ProviderId::Tvmaze`, keyless, opt-in)

- Official API: <https://www.tvmaze.com/api> - free public API, no key.
- Endpoints: `/search/shows`, `/shows/{id}/episodes` (both overridable with
  `SWARMIO_TVMAZE_BASE_URL`).
- Opt-in: disabled by default; enabled in Settings, persisted as a non-secret
  flag in `providers.json`.
- Throttle: 600 ms between requests (stays below the documented 20 calls /
  10 s per IP limit). One bounded retry for transient network/5xx failures;
  every attempt is counted in the local usage ledger.
- Episode matching: an episode is applied only when season and episode resolve
  unambiguously; otherwise the match keeps series metadata and records a
  skipped episode note instead of guessing.
- Cache keys: `v1:tvmaze:search:{normalized_title}:y{year|-}`,
  `v1:tvmaze:episodes:{show_id}:{season}`.
- Attribution/licensing: TV metadata from TVmaze is used under **CC BY-SA
  4.0** with attribution. See the review list below.

### AniList (`ProviderId::Anilist`, keyless, opt-in)

- Official API docs: <https://docs.anilist.co/> (GraphQL at
  `https://graphql.anilist.co`, POST JSON; overridable with
  `SWARMIO_ANILIST_BASE_URL`).
- Used only for the **Anime** category.
- Opt-in: disabled by default; persisted as a non-secret flag in
  `providers.json`.
- Queries `Page(media(...))` with search, optional season/year, format
  (`TV` / `MOVIE` with `TV_SHORT`/`ONA`/`OVA`/`SPECIAL` where relevant),
  requesting `id`, `idMal`, `title{romaji,english,native}`, `synonyms`,
  `description`, `genres`, `startDate`, `episodes`, `format`, `coverImage`,
  `bannerImage`, `siteUrl` and `streamingEpisodes`.
- Throttle: 2,000 ms between requests (currently 30 requests/min, matching
  AniList's documented degraded limit; nominal limit is higher). One bounded
  retry for transient failures; all attempts counted.
- Numbering tolerance: season hints from titles (`Season 2`, `2nd Season`,
  `S2`) are scored and wrong-season candidates rejected. Absolute-numbering
  releases (e.g. episode 25 of a series whose AniList entry has fewer episodes)
  keep the series match but skip episode metadata and record
  `skipped_numbering`. `streamingEpisodes` titles are applied only when their
  count matches the series episode count; otherwise they are skipped.
- Alternate-title matching considers romaji, English, native and synonyms.
  `idMal` is stored as an extra external id for the item. The year filter is
  retried once without the year if the filtered query returns no candidates,
  and both attempts are counted.
- Cache keys: `v1:anilist:search:{normalized_title}:y{year|-}:{format}`,
  `v1:anilist:media:{id}`.

### Shared lookup, caching and error handling

- Normalized request identity uses lowercased, punctuation-collapsed titles;
  cache keys always start with `v1:` (`CACHE_SCHEMA_VERSION`). Bump the
  version when the normalization or cached payload shape changes.
- SQLite `provider_cache` (migration v9) stores search responses for 7 days
  (including valid "no confident match" negatives) and details/episodes/
  availability for 30 days / 24 hours respectively. Cache hits cost no quota.
  Provider errors and malformed bodies are never cached.
- One lookup runs at a time (coordinator queue). Items with an existing
  `external_id` or a user correction are skipped.
- Failure classification:
  - 401/403 or provider invalid-key bodies → `KeyRejected` (provider skipped
    until key replaced or a test succeeds);
  - 429 → `RateLimited`, honouring `Retry-After` when present, otherwise
    15 min cooldown;
  - network errors, timeouts, 5xx and malformed/unparseable bodies →
    `Unavailable` / `Timeout` / `ProviderError` / `MalformedResponse`,
    cooling down for 60 s;
  - GraphQL 200 responses with error entries are classified by status/message
    (rate limit, invalid key, generic provider error).
- Error messages never include API keys or request URLs; timeouts and network
  errors strip URLs (`reqwest::Error::without_url`).
- Keys live in `<data_dir>/providers.json` (0600, atomic temp+rename) and are
  excluded from settings, debug snapshots, logs and `.swarmiobackup` backups.
  Removing a key clears that provider's cache and resets failure state.
- Old `providers.json` files without the keyless `enabled` map load unchanged:
  keyed providers stay configured, keyless providers default to disabled.
- No new DB migration was needed for provenance: `MediaItem` is persisted in
  existing JSON payloads with `metadata_provenance` marked `serde(default)`, so
  existing libraries deserialize with `None`.

## Match provenance and matching

`MediaItem.metadata_provenance` records, per matched item:

- provider id and external id, plus extra provider ids (for example
  `anilist` + `mal`);
- matched candidate title and which field matched (`name`, `title`,
  `original_title`, `romaji`, `english`, `native`, `synonym`);
- confidence (0–1);
- supplied fields (`title`, `series_title`, `year`, `genres`, `overview`,
  `poster`, `episode_title`, `category`);
- non-sensitive match evidence: query title/year/prefers-tv/episode, candidate
  title/year/kind, title similarity, year match (`exact`, `close`,
  `mismatch`, `unknown`), season match (`exact`, `unknown_after_season_one`,
  `mismatch`, `not_applicable`), episode metadata outcome (`applied`,
  `skipped_numbering`, `skipped_unverified_order`, `none`), confidence.

User corrections always win: corrected fields are not overwritten, and an item
that was user corrected keeps its existing provenance. Episode titles apply
only to the matching episode.

The media details dialog shows a provenance line ("Matched via …") with the
matched title, field, confidence and supplied fields. No credentials or
request URLs are stored in provenance or shown in the dialog.

## Streaming availability (separate capability)

- Source: TMDB Watch Providers (JustWatch data) at
  `/movie/{id}/watch/providers` or `/tv/{id}/watch/providers`.
- Requires the external metadata master toggle, a TMDB match (`external_id`
  digits only), a TMDB API key and the separate **Streaming availability**
  setting in Services (off by default) with a two-letter region (default
  `US`).
- Response cached 24 h under `v1:tmdb:watch:{movie|tv}:{id}`; the cached
  response is region-independent, so switching regions reuses it.
- The media details dialog lists offers grouped by Stream / Free / Ads / Rent /
  Buy, with a button to open the TMDB-provided watch page in the browser.
  **Offers are links only and never a video source.** Availability is loaded
  when details open and cleared on close; failures show an unavailable message
  without surfacing an app error.
- Attribution: JustWatch attribution and a link to the TMDB-provided watch
  page are shown next to offers; the About settings page carries the TMDB
  notice ("This product uses the TMDB API but is not endorsed or certified by
  TMDB") plus JustWatch and TVmaze attribution.

## Tests and verification

All integration tests use local mock HTTP servers (`tests/providers.rs`); no
live network calls and no real API keys are used:

- TMDB/OMDb cache reuse, fallback, quota skip, 401 key rejection, 429 cooldown,
  OMDb HTTP-200 key errors, masked key storage (0600), redaction, backup
  exclusion.
- TVmaze fallback (opt-in disabled by default, series + episode metadata,
  caching, test endpoint, disable clears cache), malformed body, 429
  `Retry-After`, transient 5xx retry counted in quota.
- AniList alternate-title/season matching, romaji match, absolute-numbering
  tolerance, anime film, year-filter retry cached/counted, GraphQL error class,
  rate-limit body/http and malformed body classification.
- Availability: requires TMDB key, since cached watch response reused across
  regions, region-less data returns no offers, invalid region/id rejected,
  key removal clears cache, attribution constants present.
- Legacy `providers.json` compatibility, redaction in status/debug, user
  correction precedence, episode-title scoping, provenance and availability
  state, Settings/UI rows and media details availability/provenance snapshots
  (`tests/debug_ui.rs`).

Not verified live: TMDB, OMDb, TVmaze and AniList were not called against their
real services in this environment. Live key/provider behavior, exact
production quota responses and regional availability data remain manually
untested.

## Attribution, terms and product-review items

These items need review before shipping publicly; the implementation keeps
attributions visible and endpoints configurable, but legal/terms sign-off is
outside the codebase:

1. **TMDB API**: terms of use, required attribution notice ("This product uses
   the TMDB API but is not endorsed or certified by TMDB"), commercial-use
   approval if applicable, and image/logo usage rules. Configurable via
   `SWARMIO_TMDB_BASE_URL` / `SWARMIO_TMDB_IMAGE_BASE`.
2. **JustWatch via TMDB Watch Providers**: required JustWatch attribution and
   linking back to the TMDB-provided watch page; confirm display rules for
   offers/logos and regional data. Availability is link-only and never playable
   media.
3. **TVmaze**: data is CC BY-SA 4.0; attribution and ShareAlike obligations
   apply to derived databases if TVmaze data is redistributed; confirm how
   cached metadata is handled and whether premium/rate terms are needed at
   scale. Rate limit is configurable in code (currently 600 ms spacing).
4. **AniList**: GraphQL API terms, rate limits (currently degraded to 30/min,
   nominal 90/min), attribution and acceptable-use requirements; confirm
   whether cover images/banner links may be cached/displayed and how user data
   rules apply if account sync is added later. Current spacing is 2,000 ms.
5. **OMDb**: free-plan 1,000 requests/day and terms (including attribution and
   commercial-use restrictions); local daily budget matches the free-plan cap.
   Configurable endpoint allows a different plan proxy.
6. **Provider content**: metadata facts, descriptions and poster URLs come from
   third parties. Confirm caching/derivative-display rules and keep the
   existing user-correction and redaction behavior.

## Deferred integrations

These are intentionally **not** nonfunctional UI stubs. No Settings rows exist
until each capability has a working backend and explicit user consent.

### Subtitles - OpenSubtitles

- **Prerequisite**: app-level OpenSubtitles API consumer key and account/JWT
  flow, per-user quota tracking, subtitle download/caching policy, language
  and hash matching, and a subtitle-selection UX extension. Existing manual
  subtitle delay/language controls stay user-controlled.
- **Staged plan**:
  1. Provider client + credential storage in `providers.json` (separate
     account credential fields), quota ledger and cache keys (`v1:opensubtitles:*`).
  2. Mock-server tests for search/download, quota, 401/429, malformed
     responses, redaction, backup exclusion.
  3. Settings Subtitles capability row (test/remove/enable), subtitle finder
     in media details/player, explicit download action and offset selection.
- **Why deferred**: needs an app-level API key/account model and a new
  subtitle-search UX; not a metadata fallback.

### Skip timestamps - AniSkip

- **Prerequisite**: reliable MAL id from AniList/TMDB matching, skip-marker
  capability flag, opt-in per-user setting, player seek controls and cache
  policy. No account required, but API terms and availability need review.
- **Staged plan**:
  1. AniSkip client keyed by MAL id/episode with short cache and local
     quota/throttle; mock tests for skip intervals and errors.
  2. Persist skip info on media/episode state and expose an opt-in setting.
  3. Player overlay/button ("Skip intro") with user-triggered seek only.
- **Why deferred**: requires player UX changes and MAL-id reliability; not
  part of metadata selection.

### Account sync - Trakt / Simkl / AniList

- **Prerequisite**: OAuth/device-auth account subsystem, encrypted token
  storage separate from `providers.json` (or same 0600 file with token
  redaction), explicit sync consent, scrobbling/history conflict rules,
  network queue/offline handling, and per-service rate limits.
- **Staged plan**:
  1. OAuth device flow + token refresh + logout/revoke; tokens never in logs,
     snapshots or backups.
  2. Watch-history export/import and manual sync controls; conflict strategy
     documented; mock OAuth/sync tests.
  3. Optional scrobbling during playback with explicit user enablement.
- **Why deferred**: an account subsystem with privacy implications, separate
  from metadata lookup.

### Public-domain catalogs - Internet Archive / Open Library / Gutendex

- **Prerequisite**: a separate Discover catalog source (not a metadata
  fallback), browse/search UI, legal review of each catalog's terms and
  torrent/download behavior, and pagination/caching.
- **Staged plan**: catalog adapter interface → read-only browse/search screen
  → optional direct download/play action with source attribution.
- **Why deferred**: different product surface and legal review; not title
  metadata enrichment.

### Other metadata sources

- **TheTVDB / Fanart.tv**: require API keys and terms review; can plug into
  the existing keyed provider pattern later.
- **Wikidata**: keyless SPARQL/API with attribution/rate policy; only useful
  for cross-ids/aliases, needs matching and caching design.
- **Music metadata (MusicBrainz / TheAudioDB / LRCLIB)**: requires music media
  types/classification and audio playback labels; not movies/TV/anime.
- **Community submissions**: needs moderation/review queue, abuse controls and
  storage; a separate feature from provider adapters.

## Environment variables

| Variable | Purpose |
|---|---|
| `SWARMIO_TMDB_API_KEY`, `SWARMIO_OMDB_API_KEY` | Environment fallback keys (status shows "Configured from environment") |
| `SWARMIO_TMDB_BASE_URL`, `SWARMIO_TMDB_IMAGE_BASE` | TMDB API and image base overrides (tests/self-hosted proxy) |
| `SWARMIO_OMDB_BASE_URL`, `SWARMIO_TVMAZE_BASE_URL`, `SWARMIO_ANILIST_BASE_URL` | Provider endpoint overrides |
