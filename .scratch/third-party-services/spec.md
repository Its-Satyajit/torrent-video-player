# Third-Party Services: API key settings, quota-aware metadata providers, caching

Status: done (2026-12-21)

## Goal

Let users add, update, test and remove their own API keys for external
metadata services (TMDB, OMDb) from Settings, and use those providers
efficiently: cached, quota-aware, rate-limited, asynchronous, and with
graceful fallback so the app never depends on them.

## Design

- **Key storage** — a separate JSON file `<data_dir>/providers.json`, mode
  `0600` on Unix, written atomically (temp + rename). Keys never live in
  `AppSettings`, the settings table, the `.tvpbackup` archive, logs, UI state,
  debug snapshots or error messages. The UI never reads a stored key back: the
  Settings input only accepts a new key; configured status is a boolean.
  Environment keys (`TVP_TMDB_API_KEY`, new `TVP_OMDB_API_KEY`) keep working
  as fallback; endpoints can still be overridden
  (`TVP_TMDB_BASE_URL`, `TVP_TMDB_IMAGE_BASE`, new `TVP_OMDB_BASE_URL`).
- **Providers** — `ProviderId::{Tmdb, Omdb}`. TMDB first (titles, overview,
  genres, posters, episodes), OMDb as fallback (titles/year/genre/plot/poster
  by IMDb id). A provider is skipped when it has no key, its key was rejected
  (401/403), it is cooling down after a failure/429, or its daily budget is
  spent. TMDB's free API is rate-limited (no daily cap): local minimum
  interval 250 ms. OMDb free plan has 1,000 requests/day: daily budget 1,000.
  Only requests actually sent count; cache hits are free.
- **Caching** — HTTP response bodies are cached in a new SQLite table
  `provider_cache` (migration v9) keyed by provider + endpoint + normalised
  parameters. TTL: 7 days for search responses (including "no match"),
  30 days for season/episode details. Errors are never cached. Cache entries
  for a provider are cleared when its key is removed; the Settings section
  shows the entry count and a Clear cache button; expired rows are purged on
  open/clear.
- **Efficiency** — one shared `reqwest::Client` (connection pooling), one
  provider lookup at a time (queued by the coordinator, already async on the
  tokio runtime), cache checked before any network call, media items already
  enriched (`external_id` present) or user-corrected are not looked up again.
  No synchronous I/O on the UI thread and no blocking waits: keys, quota
  counters and status are cheap in-memory state; HTTP runs on background
  tasks and results arrive as `AppEvent`s.
- **Reliability** — missing key: provider skipped, row shows "Not
  configured". Quota exhausted / 429 / network / 5xx: provider skipped for a
  cooldown (429 honours Retry-After, otherwise 15 min; network/5xx 60 s),
  lookup falls through to the next provider and finally returns "no match"
  without an app error. Invalid keys (401/403) mark the provider rejected
  until the key is replaced. All provider error text is built without URLs or
  query strings (`reqwest::Error::without_url`) and shown only as short
  status text.
- **Settings UI** — new "Services" tab and "Third-Party Services" section:
  master "External metadata lookups" toggle, one row per provider (status,
  requests today / daily limit, masked key input, Save, Test, Remove), and a
  response cache row (count, Clear cache). The old external-metadata toggle
  moves from Content to this section; `settings.external_metadata_toggle`
  keeps its id so existing tests/registry entries still refer to it.

## Tickets

- [x] `issues/01-provider-service.md` — secret store, usage/quota ledger,
  response cache table, sanitized HTTP, TMDB + OMDb lookups, priority and
  fallback.
- [x] `issues/02-coordinator-integration.md` — serial lookup queue,
  cache-first lookup, skip enriched items, status snapshot in state, test
  command/event, key management API.
- [x] `issues/03-settings-ui.md` — masked input, Services tab/section,
  handlers, component registry, debug snapshot.
- [x] `issues/04-docs-and-tests.md` — MEDIA/backup docs, mock-server and UI
  tests, secret-leak assertions.

## Acceptance

- Settings → Services lets a user add, test, replace and remove TMDB and OMDb
  keys; stored keys never appear in `app.log`, debug snapshots, error
  messages, the settings DB table or backup archives.
- A second lookup for the same title is served from cache (zero extra HTTP
  requests); an OMDb budget of 1,000/day is enforced locally and resets daily.
- With TMDB unavailable (no key, rejected, cooling down or out of budget),
  lookups fall through to OMDb; with both unavailable the app behaves as if
  external metadata were off.
- Existing external metadata flow (TMDB via env var, poster fetch) still
  passes `tests/external_metadata.rs`.
