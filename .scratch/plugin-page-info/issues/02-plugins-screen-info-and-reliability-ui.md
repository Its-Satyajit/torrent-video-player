# 02 — Plugins screen: updated/source info and richer reliability panel

Status: resolved

## Acceptance criteria

- [x] Card meta/details show Updated date, Installed date, labelled update
      source (URL or local-file message) and categories.
- [x] Reliability panel shows Trusted/Learning badge, score bar, ok/failed/
      timed-out breakdown (or legacy search count), average latency, last
      latency and last-run result count in a styled inset panel.
- [x] New stable IDs registered and documented; snapshot exposes new fields.
- [x] Automated UI tests assert the new labels.
- [x] README/docs updated.

## Comments

Implemented migration v10, updated `InstalledPlugin`/`SavedSearchPlugin`
timestamps, extended `Reliability` with success/failure/timeout and last-run
fields (plus `from_stored`, `trusted`, `success_rate`), richer reliability
panel and labelled updated/installed/source rows on plugin cards. Tests cover
model/persistence, update timestamp, card labels, reliability breakdown and
registry lookups; docs and snapshot JSON updated.

Follow-up: the card footer previously put the installed date and all action
buttons (Update / Enable / Reset score / Remove) on one non-wrapping row, so
buttons could spill outside narrow cards. The footer now stacks the installed
date above a wrapping action row, and the card width is clamped to the
available content width on very narrow windows. A UI test asserts every card
child (including all actions with Update + Reset score visible) stays inside
the card bounds.
