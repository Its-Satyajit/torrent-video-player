# 01: Close (X) button in every dialog header

**What to build:** every dialog shows a close (X) icon button in its top-right
corner that dismisses it without running its action; card action rows wrap so a
card never clips its own buttons.

**Blocked by:** None (can start immediately).

**Status:** done (2026-12-24)

- [x] Media details, series episodes and result details dialogs carry a header X
      (`media_details.close_x`, `series_details.close_x`, `search_details.close_x`).
- [x] Confirmation and plugin trust dialogs carry a header X
      (`confirm.close_x`, `plugin_trust.close_x`) that cancels without acting.
- [x] Player popovers carry `player.menu.close` in their header row.
- [x] Library and Home media card action rows wrap instead of clipping.
- [x] UI tests check the X is in the top-right quarter of the dialog and closes it.
- [x] Screenshot baselines re-seeded for the player episodes menu; card and dialog
      scenes reviewed visually.
