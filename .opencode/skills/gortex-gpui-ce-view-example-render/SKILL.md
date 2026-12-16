---
name: gortex-gpui-ce-view-example-render
description: "Work in the gpui-ce/view_example · render area — 46 symbols across 4 files (89% cohesion)"
---

# gpui-ce/view_example · render

46 symbols | 4 files | 89% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/view_example/example_input.rs`
- `examples/reference/gpui-ce/view_example/example_tests.rs`
- `examples/reference/gpui-ce/view_example/example_text_area.rs`
- `examples/reference/gpui-ce/view_example/view_example_main.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/view_example/example_input.rs` | 0, entity_id, Editor, Input, source, ... |
| `examples/reference/gpui-ce/view_example/example_tests.rs` | Harness, b, _cx, _window, render, ... |
| `examples/reference/gpui-ce/view_example/example_text_area.rs` | value, color, entity_id, new, rows, ... |
| `examples/reference/gpui-ce/view_example/view_example_main.rs` | editor, section, cx, window, new, ... |

## Entry Points

- `examples/reference/gpui-ce/view_example/view_example_main.rs::ViewExample.render`

## Connected Communities

- **gpui-ce/view_example · Editor** (2 cross-edges)

## How to Explore

```
analyze(operation:"communities", id:"community-65")
explore(operation:"context", task:"understand gpui-ce/view_example · render", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/view_example/view_example_main.rs::ViewExample.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
