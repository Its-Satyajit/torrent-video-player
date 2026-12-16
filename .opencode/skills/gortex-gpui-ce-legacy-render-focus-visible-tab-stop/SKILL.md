---
name: gortex-gpui-ce-legacy-render-focus-visible-tab-stop
description: "Work in the gpui-ce/legacy · render · focus_visible · tab_stop area — 25 symbols across 2 files (97% cohesion)"
---

# gpui-ce/legacy · render · focus_visible · tab_stop

25 symbols | 2 files | 97% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/legacy/focus_visible.rs`
- `examples/reference/gpui-ce/legacy/tab_stop.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/legacy/focus_visible.rs` | cx, cx, window, cx, on_quit, ... |
| `examples/reference/gpui-ce/legacy/tab_stop.rs` | run_example, start, main |

## Entry Points

- `examples/reference/gpui-ce/legacy/focus_visible.rs::Example.render`

## How to Explore

```
analyze(operation:"communities", id:"community-39")
explore(operation:"context", task:"understand gpui-ce/legacy · render · focus_visible · tab_stop", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/legacy/focus_visible.rs::Example.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
