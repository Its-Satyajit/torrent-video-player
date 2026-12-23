# 04: Recoverable cards in Library and Home

**What to build:** no library item ever renders with no working action. When the
live torrent is gone but the item has a source, the Library media card, the Home
media card and the Home featured hero offer **Re-download** (with a tooltip that
says it re-adds the stored source and downloads only this item). When there is no
source either, they say **Source unavailable** and keep **Details** and
**Remove**. The three surfaces answer from one shared state helper, at desktop and
compact widths.

**Blocked by:** 03 (restore a library item from its stored source).

**Status:** done (2026-12-24)

- [x] One derived display state (Playable / Restorable / Unavailable) replaces
      the three separate playable checks.
- [x] Library media card, Home media card and Home featured hero show
      Re-download for a restorable item and run the restore command.
- [x] An item with no source shows a muted Source unavailable label with an
      explanatory tooltip, and still offers Details and Remove.
- [x] Grouped series and season cards stay actionable through `Episodes`, and
      each row inside the episodes dialog offers Re-download or Source
      unavailable (a series-level Re-download would have to guess which episode
      to fetch, so the choice lives per episode).
- [x] The stored reference is never displayed, copied or sent to search
      plugins.
- [x] UI tests at desktop and 600 px: restorable card shows Re-download and runs
      the command, unavailable card shows the label and no restore action.

## Comments

Tests: `debug_ui::detached_library_items_offer_re_download_or_say_the_source_is_unavailable`
(one Re-download, one Source unavailable, no Play, the click re-adds the stored
source, same at 600 px) and
`debug_ui::detached_home_cards_and_hero_use_the_same_recovery_states`.

Surfaces sharing `AppView::media_item_action`: Library media card, Home media
card, Home featured hero, media item dialog, series episode rows.

2026-12-24 follow-up — the Re-download button made the Library card's action row
(`Re-download` + `Details`) wider than a narrow card, and the card's
`overflow_hidden` clipped the Details button so clicks never reached it (found
while testing dialog close buttons: clicking `library.item.*.details` did
nothing). Library and Home media card action rows now `flex_wrap`, so both
buttons stay inside the card; verified by
`debug_ui::every_dialog_has_a_close_x_in_its_top_right_corner` (which clicks
Details and expects the dialog) and an offscreen card render.
