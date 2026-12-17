# 01 — Design tokens, bundled fonts, and embedded icon assets

Status: resolved

## Goal

Establish the visual foundation from the product design direction.

## Implementation

- Add `src/ui/theme.rs` with background, sidebar, surface, elevated surface,
  accent, text, muted text, border, success and danger tokens, plus `FONT_UI`
  and `FONT_MONO` constants.
- Add WCAG relative-luminance contrast unit tests for the key token pairs.
- Bundle `assets/fonts/Inter-{Regular,Medium,SemiBold}.ttf` and
  `assets/fonts/IBMPlexMono-{Regular,Medium,SemiBold}.ttf` with
  `OFL-Inter.txt` and `OFL-IBMPlexMono.txt`.
- Register the fonts with `cx.text_system().add_fonts(...)` at app startup.
- Add `src/assets.rs` implementing `gpui::AssetSource` for the Lucide SVGs
  under `assets/icons/`, retaining the Lucide ISC licence.

## Acceptance criteria

- Contrast tests pass.
- `cargo check --all-targets` and the full test suite pass.
- Fonts and icons are embedded in the binary (`include_bytes!`).

## Tests

- Unit tests in `src/ui/theme.rs` compute WCAG contrast ratios.
- Full `cargo test`.

## Comments

Added `src/ui/theme.rs` with tokens, Inter/IBM Plex Mono loading and WCAG
contrast tests; bundled fonts under `assets/fonts/` with OFL notices; added
`src/assets.rs` embedding Lucide SVGs and packaged licence notices.
`cargo test --lib` passes the new `palette_meets_wcag_aa_contrast` test.
