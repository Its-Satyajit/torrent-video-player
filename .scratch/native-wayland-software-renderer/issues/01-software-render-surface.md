# 01 — Software render surface and BGRA frame conversion

Status: resolved

## Goal

Add an mpv software-render wrapper that produces GPUI-ready frames, with unit
tests for sizing and a real libmpv frame test.

## Implementation

- Add `src/playback/software_surface.rs` with `SoftwareRenderSurface`,
  `SoftwareFrame`, `software_render_size` and SW render parameter constants.
- Create render context with `MPV_RENDER_API_TYPE_SW`; register an update
  callback backed by an `AtomicBool`; render with `bgr0`, 64-byte aligned
  stride and 8-byte aligned backing storage; set alpha to `0xFF`.
- Free render context before mpv core in `Drop`; cap frame target at 960 px.
- Add `image` 0.25.10 direct dependency (already transitive via `gpui-ce`) to
  construct `RenderImage` frames.
- Add `tests/software_render.rs` covering size math and real frame output.

## Acceptance criteria

- [x] Unit/integration tests pass against system libmpv 0.42.
- [x] No segfaults; render context lifecycle tested by process exit.

## Comments

Implemented `src/playback/software_surface.rs`; fixed SW_POINTER to pass the
surface pointer directly (void* parameter). `tests/software_render.rs` verifies
a real MP4 frame at 320x180 is non-flat BGRA with opaque alpha and converts to
`RenderImage`.
