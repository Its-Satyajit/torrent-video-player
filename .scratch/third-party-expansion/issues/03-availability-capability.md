# 03 — Streaming availability capability (TMDB Watch Providers / JustWatch)

Status: done

## Scope

- `src/media/availability.rs`: region normalization, offer model, watch
  providers parsing, attribution constants, 24 h cache policy.
- Separate coordinator lookup path and `AppEvent::AvailabilityFinished`,
  settings toggle + region, media details section with offers, external TMDB
  link and JustWatch/TMDB attribution. Never a video source.

## Comments

Implemented `src/media/availability.rs` (region normalization, offer grouping model, watch-provider parser, attribution constants, 24 h cache with v1 key), separate coordinator `start_availability_lookup`/`handle_availability_finished`/`AppEvent::AvailabilityFinished`, settings toggle + two-letter region persisted in `AppSettings`, media details offers section with TMDB watch link and JustWatch/TMDB attribution, and clear/idle state on close. Tests cover mock watch-provider responses, cache reuse across regions, key requirement, invalid region/id rejection, and UI details section/provenance snapshots.
