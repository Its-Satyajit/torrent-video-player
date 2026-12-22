# Bulk plugin install progress and compatibility failures

## Goal

- Show immediate live feedback for single and bulk plugin installs instead of
  appearing idle until the whole batch finishes.
- Keep legacy community plugins working when they import the older
  `helpers.headers` dict.
- Make plugin URL downloads resilient to transient HTTP failures and to
  unreachable CDN addresses returned alongside working ones.

## Scope

- Add `PluginProgress` state (`label`, `done`, `total`, `current`) plus
  `AppEvent::PluginProgress`; set initial progress synchronously on install
  commands, stream per-URL progress from the bulk worker, clear on completion.
- Render `plugins.progress` on the Plugins page with progress bar, count and
  current URL; disable install controls while running.
- Add `headers = _headers` compatibility alias to vendored `helpers.py` and
  document the one local adjustment in `UPSTREAM.md`.
- Fetch plugin URLs with manual redirect following, racing DNS addresses via
  TCP probes before the request, and retry transient network/429/5xx failures.
- Tests, snapshot, registry and docs.

## Out of scope

- Cancelling an in-progress install or parallelizing plugin installs.
- Changing plugin execution sandboxing or trust warning behaviour.
