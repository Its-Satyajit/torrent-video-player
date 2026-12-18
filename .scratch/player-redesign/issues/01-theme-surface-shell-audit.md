# Theme tokens, player surface, shell and compatibility audit

Status: in progress (2026-12-18)

Record the gpuicn/GPUI-CE compatibility audit and ADR; add player design tokens
to `src/ui/theme.rs`; route the player through the existing software renderer
so GPUI overlays can paint above video on X11 and Wayland; remove the player's
permanent top navigation and panel-layout surface calculations; keep playback
state/engine intact.
