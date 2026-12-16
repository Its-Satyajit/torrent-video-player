---
name: gortex-gpui-ce-learn-block
description: "Work in the gpui-ce/learn · block area — 30 symbols across 1 files (95% cohesion)"
---

# gpui-ce/learn · block

30 symbols | 1 files | 95% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/learn/layout.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/learn/layout.rs` | colors, colors, color, flexbox_justify_example, LayoutExample, ... |

## Entry Points

- `examples/reference/gpui-ce/learn/layout.rs::LayoutExample.render`

## How to Explore

```
analyze(operation:"communities", id:"community-26")
explore(operation:"context", task:"understand gpui-ce/learn · block", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/learn/layout.rs::LayoutExample.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
