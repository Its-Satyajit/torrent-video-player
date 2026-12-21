# 02 — Coordinator integration: queue, cache reuse, status, key API

Status: done

## Scope

- Replace `AppCoordinator.external_config` with an `Arc<ProviderService>`
  created from `<data_dir>` and the settings table (`refresh_media_config`
  updates the enabled flag).
- Serial lookup queue: `external_pending: VecDeque<(info_hash, ExternalQuery)>`
  + one in-flight lookup; pump the next when one finishes. Skip lookups for
  info hashes whose media items already have `external_id` or are
  `user_corrected`, and skip a provider when it returns no new info (cache
  handles repeats).
- Coordinator API for the UI: `set_provider_key(provider, key)`,
  `remove_provider_key(provider)`, `test_provider_key(provider, key: Option)`
  (async, result as `AppEvent::ProviderTestFinished`), `clear_provider_cache()`,
  `provider_statuses()` mirrored into `AppState.providers`. Log lines carry
  provider ids and counts, never keys. Test results surface as the row's
  status plus a sanitized notice/error.
- Tests: provider priority/fallback with two local mock servers (TMDB failing
  or keyless → OMDb used; TMDB match → OMDb not called), cache hit avoids the
  second HTTP request, quota exhaustion falls through, replacing/removing a
  key updates statuses, no key text in the coordinator's log lines.

## Comments

Done 2026-12-21.
- `AppCoordinator` now holds `provider_service: Arc<ProviderService>`,
  `external_queue: VecDeque<(info_hash, ExternalQuery)>`, `external_active`
  and `external_inflight`; one lookup runs at a time and `pump_external_lookup`
  starts the next on completion. Items whose media rows already have
  `external_id` or `user_corrected` skip lookup.
- Public API: `provider_statuses()`, `set_provider_key()` (returns stored
  bool), `remove_provider_key()`, `test_provider_key(provider, Option<String>)`
  (spawns async test; `AppEvent::ProviderTestFinished`), `clear_provider_cache()`,
  `set_provider_endpoints()` (test override), `refresh_media_config()` updates
  the enabled flag, drops queued lookups when disabled and resumes queued work
  when re-enabled. `AppState.providers` mirrors status and
  `AppState.provider_testing` drives the "Testing…" label.
- `AppEvent::ProviderTestFinished` is handled with a sanitized notice/error;
  statuses refresh after every key change, test and finished lookup.
