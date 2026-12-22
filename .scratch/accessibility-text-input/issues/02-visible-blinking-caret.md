# 02 — Focused text inputs draw a blinking caret

Status: resolved

## Acceptance criteria

- [x] `TextInput` renders a 2px caret at the caret offset when focused.
- [x] Empty focused fields show the caret before the placeholder.
- [x] Masked fields show the caret between bullets without exposing text.
- [x] Caret blinks while focused, stops/hides on blur, and resets to visible on
      edits/navigation.
- [x] Unit tests cover caret segmentation; live screenshot confirms the caret.

## Comments

`TextInput` now tracks focus on render, paints a 2px caret at the UTF-8 caret
offset (`split_display_at_caret`, bullets for masked fields) and blinks it every
530 ms with a focused-only foreground task that is dropped on blur. Edits,
navigation and select-all reset the caret to visible. Unit tests in
`src/ui/widgets.rs` cover segmentation for multi-byte and masked text. A
headless GPUI screenshot of the focused Discover field with "hello" confirmed
the caret renders immediately after the text.
