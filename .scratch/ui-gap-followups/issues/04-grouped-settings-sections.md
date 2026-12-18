# 04 — Grouped Settings sections

Status: resolved

## Goal

Present Settings in labelled groups: General, Downloads, Network, Playback and
About.

## Implementation

- Split the single Settings card into section cards with `settings.section.*`
  region IDs: General (download directory), Downloads (max concurrent + resume
  on start), Network (download/upload speed limits), Playback (restore
  position, autoplay) and About (app version, licence, install notes).
- Keep every existing control ID, label and save behaviour unchanged.
- Register the new section IDs in the component registry.

## Acceptance criteria

- Each setting appears in exactly one labelled section.
- Existing settings tests (toggle labels, save) still pass.
- About shows the crate version and GPL-2.0-or-later licence.

## Tests

- Debug snapshot asserts the section IDs exist in order on the Settings screen.

## Comments

Split Settings into General / Downloads / Network / Playback / About section
cards with `settings.section.*` IDs registered in the component registry. All
existing control IDs, labels and save behaviour are unchanged; About shows the
crate version and GPL-2.0-or-later licence. Covered by
`library_filter_chips_and_grouped_settings_sections` in `tests/debug_ui.rs`.

Live X11 verification (debug bridge, 2026-12-18): Settings shows the five
`settings.section.*` components in vertical order with Save Settings pinned in
the header; Library shows the filter/sort chips, filtering to Local removes the
torrent section, and clicking Name sets `toggled=True`. About sits below the
fold on the 1100x760 window and is reachable by scrolling.
Screenshots: `.scratch/ui-gap-followups/live/{library,settings}.png`.
