# Auto-disable unreliable search plugins

## Goal

When reliability training shows an enabled plugin repeatedly failing in the
categories it supports, disable it automatically so searches stop waiting on a
dead source. Category-specific plugins must be judged only by the categories
they support.

## Rules

- Minimum evidence: 5 completed, non-cancelled search samples recorded for the
  plugin across its supported categories.
- Unreliable: aggregate success rate below 30% (`successes / (successes + failures)`).
- Supported categories: `all` (the app runs every plugin for an `all` search)
  plus the plugin's declared categories. Reliability rows for undeclared
  categories are ignored.
- A declared/supported category with at least `MIN_TRUSTED_SAMPLES` (3)
  samples and a 30%+ success rate keeps the plugin enabled, even if another
  category failed.
- Legacy rows without outcome breakdown never trigger auto-disable.
- Automatic disabling only runs when the Settings toggle **Auto-disable
  unreliable plugins** is on (default on), after a completed non-cancelled
  search; the disabled state is persisted like a manual disable.
- Notify the user which plugins were disabled, with the categories and
  success counts, and tell them they can re-enable on the Plugins page.
- Manual enable, remove, reset score and plugin updates keep working.

## Out of scope

- Per-category enabling/disabling of a plugin.
- Auto-re-enabling after an update or reset; the user does that explicitly.
