# ADR 0008 - Application-wide design system with GPUI-CE, gpuicn patterns and gpui-icons

Status: accepted (2026-12-18)

## Context

The application-wide UX redesign asks for gpuicn components, theme tokens and
gpui-icons iconography across Home, Discover, Library, Downloads, Plugins,
Settings, the shell and the video player. The project is built on
`gpui-ce = "0.3.0"` with the lib name `gpui`, and must not migrate off it.

Audit of the pinned toolchain (2026-12-18):

- `Cargo.lock` pins `gpui-ce 0.3.0`, `gpui_ce_platform 0.3.0` and
  `gpui-icons 0.11.0`; there is no `gpui-kit` or `gpuicn` runtime crate.
- The installed gpuicn CLI is 0.15.3 (`~/.cargo/bin/gpuicn`, not on `PATH`)
  and `gpuicn.toml` pins registry v0.15.3. Generated component source targets
  `gpui-kit = "=1.0.0"`, which re-exports upstream `gpui 0.3.0` (via
  gpui-base/gpui-component). Its `App`, `Window`, `IntoElement` and `Rgba`
  types are distinct Rust types from `gpui-ce`, so generated components cannot
  compile into this application without replacing GPUI-CE. That migration is
  out of scope and would break the verified playback/windowing architecture.
- `gpui-icons 0.11.0` is data-only (`LucideIcon::from_name` / `asset_path` /
  `svg_bytes`) and is already wired through `src/assets.rs`.

## Decision

1. Keep `gpui-ce 0.3.0` and `gpui-icons = "=0.11.0"`; add no new UI framework
   or gpuicn runtime dependency.
2. Mirror gpuicn's shadcn/Nova design-token hierarchy and component patterns in
   project-owned GPUI-CE primitives under `src/ui/theme.rs` and
   `src/ui/components.rs` (buttons, icon buttons, tabs, switches, section
   headers, media cards, fields, dialogs/popovers, focus-visible states).
3. Use only embedded Lucide icons from `gpui-icons`; no emoji, unicode glyph
   substitutes or ad-hoc SVGs.
4. Use GPUI-CE's native focus model for keyboard accessibility: focusable
   elements via `.focusable().tab_stop(true)`, `.focus_visible(...)`, visible
   focus rings, and GPUI's built-in Enter/Space keyboard activation of
   `.on_click` handlers. Bind Tab/Shift+Tab to `Window::focus_next/prev`.
   Text inputs keep the existing `TextInput` editing/IME behavior.
5. Keep the existing horizontal top navigation (no sidebar) and preserve the
   existing backend, persistence, playback engine, plugin runner and real-data
   contracts.

## Consequences

- The UI remains a native GPUI-CE application with no incompatible dependency
  graph. gpuicn cannot be cited as a linked dependency; design parity is
  maintained through mirrored tokens/primitives and documented in
  `docs/UI_DESIGN.md` and `docs/LICENSE-AUDIT.md`.
- Keyboard traversal and focus rings are available on all redesigned screens
  and shared widgets. Dynamic lists still need per-element focusable wiring.
- GPUI-CE's keyboard activation only handles Enter/Space when the element has
  an `.on_click` listener and is focused; sliders and menus use their own key
  handling.
