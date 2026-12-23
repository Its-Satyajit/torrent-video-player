# Close (X) on every dialog

Status: implemented and verified (2026-12-24)

## Problem Statement

Some dialogs could only be dismissed from a footer button or Escape: media
details, series episodes, result details, the confirmation dialog and the plugin
trust dialog had no close control in the header, and player popovers had no
visible close at all. A user looking for the conventional top-right X found
nothing.

## Solution

Every dialog has a close (X) icon button in its top-right corner on the title
row. It closes the dialog without running the dialog's action.

## Implementation Decisions

- Header rows are `title (flex_1, truncated) + close` so long titles cannot push
  the X off the edge.
- `dialog_frame` (the shared frame for media item, series and result details)
  takes the close element from its caller, because each dialog clears a different
  piece of state.
- Footers keep their existing labelled Close/Cancel buttons; the X is an
  additional, conventional affordance.
- New ids: `media_details.close_x`, `series_details.close_x`,
  `search_details.close_x`, `confirm.close_x`, `plugin_trust.close_x`,
  `player.menu.close` (header X for every player popover).
- Card action rows gained `flex_wrap` (Library and Home media cards): adding the
  Re-download primary button made the row wider than a narrow card, and the
  card's `overflow_hidden` clipped the Details button so clicks never reached
  it. Wrapping keeps every card button inside the card.

## Testing Decisions

- `debug_ui::every_dialog_has_a_close_x_in_its_top_right_corner` asserts the
  close button's bounds sit in the top-right quarter of each dialog's own box
  (Add Video, media details, confirmation, plugin trust) and that clicking it
  closes the dialog without running the action.
- `debug_ui::player_menus_have_a_close_x_in_the_header` covers the player
  popover.
- Screenshot gate re-seeded for the player episodes menu; the detached Library
  card and the media details dialog were reviewed offscreen.
