# 03 — Settings UI: Third-Party Services section

Status: done

## Scope

- `TextInput::with_masked`: paints bullets and never puts the real value in
  the accessibility value or IME range responses.
- New `SettingsCategory::Services` tab ("Services") and section
  `settings.section.services` ("Third-Party Services"):
  - `settings.external_metadata_toggle` (moved from Content) with updated
    description.
  - One row per provider (`settings.provider.tmdb.*`,
    `settings.provider.omdb.*`): status text (Not configured / Configured /
    Configured from environment / Key rejected / Cooling down after rate limit
    / Daily limit reached), usage line (`N requests today`, `N / 1,000
    requests today` for OMDb), masked input for a new key, Save, Test, Remove
    buttons.
  - `settings.provider_cache` row with cached entry count and
    `settings.provider_cache.clear`.
- `AppView`: key input entities with observers, click handlers calling the
  coordinator methods, loading statuses on save/test/remove/startup.
- Component registry entries and debug snapshot (`providers` summary:
  configured/tested/usage only, never keys).
- debug_ui test: configure → status changes → test (mock/unavailable) →
  replace → remove; input never exposes the stored key.

## Comments

Done 2026-12-21.
- `TextInput::with_masked` renders bullets and returns bullets for IME range
  queries and `aria_value` (empty when empty), so snapshots and accessibility
  never see the key. `AppView` keeps one masked input per provider and clears
  it after a successful Save or Remove.
- New `SettingsCategory::Services` ("Services" tab,
  `settings.category.services`) and `settings.section.services`
  ("Third-Party Services") with the moved `settings.external_metadata_toggle`,
  provider rows (`settings.provider.{tmdb,omdb}.status|usage|last_test|key_input|save|test|remove`),
  and the `settings.provider_cache` group with
  `settings.provider_cache.count` + `settings.provider_cache.clear`.
- Component registry entries added; state snapshot has a `providers` summary
  (provider, key_state, usage_today, daily_limit, cached_responses, last_test,
  testing, cache_entries) with no key material.
- `tests/debug_ui.rs::settings_services_manages_provider_keys_without_exposing_them`
  drives the tab, masked typing, save, toggle, remove, and asserts the typed
  key never appears in UI or state snapshots.
