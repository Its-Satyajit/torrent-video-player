# 04 — Settings UI, state, snapshot and registry

Status: done

## Scope

- Services rows for TVmaze/AniList (enable/disable, test, status, usage),
  availability toggle + region, attribution in About, cache TTL text.
- AppSettings persistence (`streaming_availability_enabled`,
  `streaming_availability_region`), snapshot fields, component registry IDs.

## Comments

Implemented keyless provider rows for TVmaze/AniList (status, usage, capability line, Enable/Disable, Test), availability toggle + region input, About data-attribution row, cache TTL description, snapshot/state fields (`streaming_availability_enabled`, `streaming_availability_region`, provider requires_key/enabled/capabilities, provenance and availability), and component-registry IDs including details offers/attribution. UI tests in `tests/debug_ui.rs` cover keyless enable/disable, availability save normalization, and details provenance/offers/link.
