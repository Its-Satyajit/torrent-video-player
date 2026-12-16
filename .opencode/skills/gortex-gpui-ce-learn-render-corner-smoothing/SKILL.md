---
name: gortex-gpui-ce-learn-render-corner-smoothing
description: "Work in the gpui-ce/learn · render · corner_smoothing area — 39 symbols across 1 files (93% cohesion)"
---

# gpui-ce/learn · render · corner_smoothing

39 symbols | 1 files | 93% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/learn/corner_smoothing.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/learn/corner_smoothing.rs` | value_text, on_change, value_from_position, _cx, max, ... |

## Entry Points

- `examples/reference/gpui-ce/learn/corner_smoothing.rs::CornerSmoothingExample.render`
- `examples/reference/gpui-ce/learn/corner_smoothing.rs::Slider.render`

## Connected Communities

- **gpui-ce/view_example · Editor** (2 cross-edges)
- **reference/gpui-ce · render · custom_drawing** (1 cross-edges)

## How to Explore

```
analyze(operation:"communities", id:"community-14")
explore(operation:"context", task:"understand gpui-ce/learn · render · corner_smoothing", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/learn/corner_smoothing.rs::CornerSmoothingExample.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
