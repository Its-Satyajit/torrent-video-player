---
name: gortex-gpui-ce-view-example-prepaint
description: "Work in the gpui-ce/view_example · prepaint area — 38 symbols across 1 files (90% cohesion)"
---

# gpui-ce/view_example · prepaint

38 symbols | 1 files | 90% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/view_example/example_editor.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/view_example/example_editor.rs` | _inspector_id, _request_layout, prepaint, _inspector_id, window, ... |

## Entry Points

- `examples/reference/gpui-ce/view_example/example_editor.rs::EditorText.prepaint`

## Connected Communities

- **gpui-ce/view_example · Editor** (2 cross-edges)

## How to Explore

```
analyze(operation:"communities", id:"community-62")
explore(operation:"context", task:"understand gpui-ce/view_example · prepaint", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/view_example/example_editor.rs::EditorText.prepaint"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
