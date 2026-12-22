# Notification placement: reserved banner and clamped player overlay

Status: Done

Findings: F4. Plan: `../spec.md` section 2.

## Acceptance
- Non-player screens render `notification.banner` in the layout flow below the
  top nav, capped at 720 px and never overlapping the page content at 1280 px
  or 600 px widths.
- Player keeps a top-right overlay clamped to `min(420, viewport - 32)`.
- Long messages wrap; dismiss and 4 s auto-dismiss behaviour unchanged.

## Comments

Implemented: `render_notification_banner` renders an in-flow band under the top nav (cap 720px) for non-player screens; `render_notification_overlay` keeps a viewport-clamped overlay on the player. Verified: `debug_ui::debug_notification_banner_reserves_space_and_never_covers_the_page` at 1280px and 600px; regenerated and visually reviewed `05-discover-duplicates` and `10-discover-compact` (banner no longer covers search/tagline).
