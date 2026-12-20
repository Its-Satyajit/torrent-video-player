# Theme tokens, player surface, shell and compatibility audit

Status: implemented and verified (2026-12-20)

Verified: `src/ui/theme.rs`, `src/ui/player.rs`; screenshot `06-player-episodes`.

Record the gpuicn/GPUI-CE compatibility audit and ADR; add player design tokens
to `src/ui/theme.rs`; route the player through the existing software renderer
so GPUI overlays can paint above video on X11 and Wayland; remove the player's
permanent top navigation and panel-layout surface calculations; keep playback
state/engine intact.
