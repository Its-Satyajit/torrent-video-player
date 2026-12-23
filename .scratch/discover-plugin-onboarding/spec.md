# Discover plugin onboarding: say what a valid install input looks like

Status: implemented and verified (2026-12-24) — closes the actionable half of audit finding F5.

## Problem Statement

Discover's first run is a dead end for a new user. The empty state says the app
bundles no search sources and that the user must install "a small .py search
engine", and it offers an **Install search plugins** button that lands on the
Plugins page — but nothing in the app says what a plugin *is* concretely or what
a valid install input looks like. Users do not know whether they need a URL, a
file, a package name or an account, so the primary feature of the app cannot be
completed without knowledge from outside it.

## Solution

Both surfaces that ask for a plugin now show one concrete example of a valid
install input — a direct link to a `.py` file (`https://example.org/mysite.py`)
or that file itself — next to a one-sentence explanation of what a plugin does
at runtime. The example is plain text, never a clickable link, and the app still
bundles, recommends and links to no plugin source.

## User Stories

1. As a first-time user who opened Discover and saw "No sources connected", I
   want to know what exactly to install, so that I can act instead of closing
   the app.
2. As a user on the Plugins page, I want the setup steps to show a
   representative install input, so that I can tell a URL from a file choice.
3. As a user who is unsure whether a plugin is safe, I want the copy to say the
   plugin runs locally and searches its own site, so that I understand what I am
   trusting.
4. As a user who has Python missing, I want the runtime requirement to stay
   discoverable, so that the example does not send me into a second dead end.
5. As a user reading the empty state, I want the copy short enough to read, so
   that the instruction is not lost in a paragraph.
6. As the person maintaining this app, I want the example to be an obvious
   placeholder domain, so that nothing in the UI points at a real indexer.

## Implementation Decisions

- **One shared hint builder.** Discover's plugin empty state and the Plugins
  page's setup panel render the same example line from one helper, so the
  wording cannot drift.
- **Example values only.** The example uses `example.org` (reserved for
  documentation) and is rendered as monospace text, not a link: no anchor, no
  `https://` string that resolves to a real source, and the string is never
  passed to the URL input.
- **Short bodies.** The Discover empty state body loses its long paragraph and
  states two facts: what a plugin is (a small `.py` search engine the user
  installs themselves, none bundled) and what it does (runs locally, searches its
  own site, returns results to Discover).
- **Empty state gains an optional hint slot.** The shared empty-state builder
  takes an optional hint element so the example sits inside the panel above the
  action, instead of being stapled on from outside.

## Testing Decisions

The existing UI snapshot seam covers this: a debug-UI test opens the app with no
plugins installed and asserts the plugin empty state and the example component
are present on Discover, that the example carries the placeholder domain, and
that the Plugins setup panel shows the same example. Text assertions read the
component's accessible label, not rendered pixels. The screenshot gate must stay
unchanged (its Discover scenes install a fixture plugin first).

## Out of Scope

- Linking to a plugin directory, catalogue or any real indexer, or bundling a
  default source. The project's current position is explicit: nothing is
  bundled, preconfigured, recommended or linked.
- Fetching or validating a plugin URL before the trust dialog.
- Changing the Python runtime setup panel, which already links to python.org and
  offers Re-check.

## Further Notes

This closes the half of F5 the app can honestly close on its own: *what to
paste*. Where a user obtains a plugin stays their choice, made outside the app.
