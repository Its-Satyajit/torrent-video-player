# Text input editing and clipboard paste

## Goal

Make the application's text fields behave like normal single-line editors:
backspace and delete work, the caret and selection respond to navigation and
select-all keys, and clipboard paste inserts text at the caret or selection.

## Problem

`src/ui/widgets.rs` registers `EntityInputHandler` for typed characters, but
special keys are delivered as GPUI actions rather than text input events. The
widget has no key bindings/action handlers for Backspace/Delete/navigation, no
caret or selection state, and no clipboard paste handler. As a result typing
works but Backspace, Delete, arrow keys and Ctrl/Cmd+V do nothing.

## Scope

- Add a caret + selection model to `TextInput` using UTF-8 byte offsets with
  UTF-16 conversion at the `EntityInputHandler` boundary.
- Bind and handle `backspace`, `delete`, `left`, `right`, `home`, `end`,
  `shift-left`, `shift-right`, `secondary-a`, and `secondary-v` while a text
  field is focused.
- Paste plain text from the clipboard at the caret/selection; normalize pasted
  text to a single line (strip CR/LF/control characters) so copied magnet links
  with trailing newlines work.
- Keep text updates in sync with `EntityInputHandler` range replacement and
  `set_text`.
- Add automated GPUI tests and live verification on X11.

## Out of scope

- Rich text, undo history, mouse drag selection, double-click word selection,
  IME composition styling, multi-line text areas, or a visible paste button.
- Copy/Cut actions (not requested; can be added later).

## Acceptance criteria

- [x] Backspace and Delete remove the character before/after the caret, and
      respect an active selection.
- [x] Typing and pasting replace the active selection and insert at the caret.
- [x] Left/Right/Home/End and Shift+Left/Right move the caret/extend selection;
      Secondary+A selects all.
- [x] Secondary+V pastes clipboard text at the caret/selection, stripping line
      breaks/control characters, and works in live X11.
- [x] Existing text input tests and full test suite pass.
