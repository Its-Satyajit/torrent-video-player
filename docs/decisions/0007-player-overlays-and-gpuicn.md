# ADR 0007: Player overlays render through the software video path; gpuicn components are not linked

Status: accepted (2026-12-18)

## Context

The cinematic player needs GPUI controls painted directly over the video
surface, including on X11. The previous X11 path embedded libmpv in a native
child window (`wid`), which always paints above the GPUI window and therefore
hides any GPUI overlay. The Wayland path already uses libmpv's software render
API (`vo=libmpv`) to paint frames into a GPUI `RenderImage`.

The user stack also names gpuicn. `gpuicn` CLI 0.15.3 pins
`gpui-kit = "=1.0.0"` (upstream `gpui` 0.3.0 facade), while this application is
pinned to `gpui-ce = "0.3.0"` and `gpui_ce_platform = "0.3.0"`. Both packages
export the crate name `gpui` but their `App`, `Window`, `IntoElement`, `Rgba`
and element traits are distinct types; installing gpuicn component source
would require migrating the whole application off GPUI-CE.

## Decision

- Keep GPUI-CE and the existing dependency pins. Do not add `gpui-kit` or
  migrate the framework.
- Use `gpui-icons = "=0.11.0"` (already pinned) for every icon through the
  existing `src/assets.rs` asset source.
- Mirror gpuicn's shadcn/Nova token structure and component patterns in the
  project-owned, GPUI-CE-native player components under `src/ui/player/`.
  Document this incompatibility as the reason not to link gpuicn source.
- Use the existing software video renderer path for the player on both X11 and
  Wayland so GPUI overlays paint above frames. The embedded X11 surface code
  remains in the tree for reference but is not used by the default player.
  This keeps the mpv backend, decoder integration, seeking, subtitles, tracks,
  speed and persistence unchanged; it trades the native X11 GPU child surface
  for overlay-capable frames capped by the existing 960 px software limit.

## Consequences

- Overlays, menus, focus rings and captions render over video consistently.
- Real playback can be captured in debug screenshots on X11.
- X11 loses the native embedded GPU surface path; software frame rendering is
  CPU-bound and capped at 960 px by the existing renderer.
- gpuicn CLI/theme updates do not drive component source in this repo until
  the application either adopts `gpui-kit` or a GPUI-CE port of gpuicn is
  available.
