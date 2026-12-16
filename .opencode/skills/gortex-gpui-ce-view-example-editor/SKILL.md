---
name: gortex-gpui-ce-view-example-editor
description: "Work in the gpui-ce/view_example · Editor area — 98 symbols across 4 files (90% cohesion)"
---

# gpui-ce/view_example · Editor

98 symbols | 4 files | 90% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/view_example/example_editor.rs`
- `examples/reference/gpui-ce/view_example/example_input.rs`
- `examples/reference/gpui-ce/view_example/example_tests.rs`
- `examples/reference/gpui-ce/view_example/example_text_area.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/view_example/example_editor.rs` | cx, _range_utf16, _window, bounds_for_range, cx, ... |
| `examples/reference/gpui-ce/view_example/example_input.rs` | cx, window, render |
| `examples/reference/gpui-ce/view_example/example_tests.rs` | external_writes_clamp_the_cursor, cx, arrows_move_the_cursor, setup, cx, ... |
| `examples/reference/gpui-ce/view_example/example_text_area.rs` | window, cx, render |

## Entry Points

- `examples/reference/gpui-ce/view_example/example_text_area.rs::TextArea.render`
- `examples/reference/gpui-ce/view_example/example_input.rs::Input.render`

## Connected Communities

- **gpui-ce/view_example · prepaint** (2 cross-edges)
- **reference/gpui-ce · render_scrollbar** (2 cross-edges)
- **gpui-ce/view_example · run_example** (1 cross-edges)

## How to Explore

```
analyze(operation:"communities", id:"community-63")
explore(operation:"context", task:"understand gpui-ce/view_example · Editor", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/view_example/example_text_area.rs::TextArea.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
