# Accessibility: search Enter submit and visible text caret

## Goal

Make two basic keyboard/accessibility behaviours work in every screen that has a
text field:

1. Pressing Enter in the Discover search field runs the search, matching the
   Search button click.
2. Focused text fields draw a blinking insertion caret at the current caret
   position (including masked API key fields and the empty-placeholder state).

## Problem

- `TextInput` has no Enter binding or action handler, and the Discover search
  field is not in a key context that maps Enter to `run_discover_search`. Only
  clicking `search.submit` starts a search, so keyboard users cannot submit.
- `TextInput::render` renders only the text/placeholder. The widget tracks a
  byte-offset caret for editing but never paints it, so no input field shows
  an insertion caret or blinks while focused.

## Scope

- Register a `SearchSubmit` action bound to `enter` in a `DiscoverSearch`
  context; put the Discover query row in that context and handle the action by
  calling `run_discover_search`.
- Render a caret element in `TextInput` when focused, split text around the
  caret (UTF-8 safe, bullets for masked fields), and blink it on a focused-only
  timer. Reset the blink to visible on edits and caret movement.
- Automated tests for Enter-to-search and caret segmentation/blink state.

## Out of scope

- Enter submission in filter fields that update live (library/plugins/settings).
- Discover results list horizontal gutter matching the page header.
- Caret scroll-into-view for long values, selection highlight colours, mouse
  caret placement, or screen-reader announcements for the caret.
- Other accessibility findings not reported yet.

## Acceptance criteria

- [x] Enter in the Discover search input starts a search with the typed query.
- [x] A focused text field draws a caret at the editing caret position, before
      the placeholder when empty and between bullets for masked fields.
- [x] The caret blinks (~530 ms) while focused and disappears on blur.
- [x] Typing, deleting or moving the caret makes the caret visible immediately.
- [x] Existing text input and UI tests still pass; live screenshot shows the
      caret in a focused field.
