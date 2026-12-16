---
name: gortex-gpui-ce-learn-new-interactive-elements
description: "Work in the gpui-ce/learn · new · interactive_elements area — 26 symbols across 1 files (92% cohesion)"
---

# gpui-ce/learn · new · interactive_elements

26 symbols | 1 files | 92% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/learn/interactive_elements.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/learn/interactive_elements.rs` | cx, click_count, main, cx, is_hovered, ... |

## Entry Points

- `examples/reference/gpui-ce/learn/interactive_elements.rs::ClickDemo.render`

## Connected Communities

- **gpui-ce/learn · render · interactive_elements** (1 cross-edges)

## How to Explore

```
analyze(operation:"communities", id:"community-24")
explore(operation:"context", task:"understand gpui-ce/learn · new · interactive_elements", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/learn/interactive_elements.rs::ClickDemo.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
