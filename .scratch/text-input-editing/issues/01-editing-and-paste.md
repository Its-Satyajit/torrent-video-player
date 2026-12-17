# 01 — Single-line editing, navigation and clipboard paste

Status: resolved

## Acceptance criteria

- [x] `TextInput` tracks caret and selection with correct UTF-16/UTF-8
      conversions and handles typed/pasted replacement ranges.
- [x] Editing actions (Backspace, Delete, Left, Right, Home, End, SelectAll,
      SelectLeft, SelectRight, Paste) are bound in the `TextInput` context and
      handled by the widget.
- [x] Secondary+V reads the system clipboard, strips CR/LF/control characters,
      and inserts text at the caret/selection.
- [x] GPUI automated tests cover backspace, delete, caret navigation,
      selection replacement, select-all, paste, and multi-byte text.
- [x] Live X11 verification confirms backspace and clipboard paste in a real
      field.

## Comments

Implemented in `src/ui/widgets.rs` with `TextInput` caret/selection state and
`tvp_text_input` actions (Backspace, Delete, Left, Right, Home/End, SelectAll,
SelectLeft/SelectRight, Paste), bound in the `TextInput` key context from
`src/app.rs`. Selected-range replacement and insert-at-caret use UTF-16 ranges
at the `EntityInputHandler` boundary; pasted text strips CR/LF/control
characters.

Automated coverage added in `tests/debug_ui.rs`
(`text_input_editing_navigation_and_clipboard_paste`) for backspace,
multi-byte backspace, delete/navigation, select-all, paste with newline
stripping, shift-selection replacement, and clipboard paste. Full suite passes
104 tests; clippy/fmt clean.

Live X11 verification: pasted `abc123` via Ctrl+V into `home.torrent_input`,
backspace -> `abc12`, typed `xyz`, Ctrl+A + Ctrl+V replaced with `abc123`.
Repeated with the user's Big Buck Bunny magnet (with trailing newline):
field showed `magnet:<redacted>`, Add Torrent accepted it and entered
TorrentDetails resolving_metadata with no validation error. Real XTEST
Ctrl+V and BackSpace also inserted/removed `xtest123` -> `xtest12`.
