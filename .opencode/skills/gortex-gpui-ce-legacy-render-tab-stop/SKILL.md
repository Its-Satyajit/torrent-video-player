---
name: gortex-gpui-ce-legacy-render-tab-stop
description: "Work in the gpui-ce/legacy · render · tab_stop area — 21 symbols across 1 files (98% cohesion)"
---

# gpui-ce/legacy · render · tab_stop

21 symbols | 1 files | 98% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/legacy/tab_stop.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/legacy/tab_stop.rs` | render, window, tab_stop_style, on_tab_prev, T, ... |

## Entry Points

- `examples/reference/gpui-ce/legacy/tab_stop.rs::Example.render`

## How to Explore

```
analyze(operation:"communities", id:"community-55")
explore(operation:"context", task:"understand gpui-ce/legacy · render · tab_stop", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/legacy/tab_stop.rs::Example.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
