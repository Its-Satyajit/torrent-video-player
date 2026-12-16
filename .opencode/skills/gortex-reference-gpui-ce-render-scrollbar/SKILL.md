---
name: gortex-reference-gpui-ce-render-scrollbar
description: "Work in the reference/gpui-ce · render_scrollbar area — 20 symbols across 2 files (83% cohesion)"
---

# reference/gpui-ce · render_scrollbar

20 symbols | 2 files | 83% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/bench/data_table.rs`
- `examples/reference/gpui-ce/view_example/example_editor.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/bench/data_table.rs` | render_scrollbar, render, drag_position, scroll_height, quotes, ... |
| `examples/reference/gpui-ce/view_example/example_editor.rs` | id |

## Entry Points

- `examples/reference/gpui-ce/bench/data_table.rs::DataTable.render`

## Connected Communities

- **gpui-ce/bench · Quote** (1 cross-edges)

## How to Explore

```
analyze(operation:"communities", id:"community-61")
explore(operation:"context", task:"understand reference/gpui-ce · render_scrollbar", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/bench/data_table.rs::DataTable.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
