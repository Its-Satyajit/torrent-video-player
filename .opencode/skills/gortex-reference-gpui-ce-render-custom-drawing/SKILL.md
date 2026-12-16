---
name: gortex-reference-gpui-ce-render-custom-drawing
description: "Work in the reference/gpui-ce · render · custom_drawing area — 49 symbols across 3 files (95% cohesion)"
---

# reference/gpui-ce · render · custom_drawing

49 symbols | 3 files | 95% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/learn/custom_drawing.rs`
- `examples/reference/gpui-ce/learn/interactive_elements.rs`
- `examples/reference/gpui-ce/legacy/window_shadow.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/learn/custom_drawing.rs` | colors, _window, points, _window, on_mouse_up, ... |
| `examples/reference/gpui-ce/learn/interactive_elements.rs` | MouseEventsDemo, is_pressed, cx, window, event_log, ... |
| `examples/reference/gpui-ce/legacy/window_shadow.rs` | WindowShadow, main, render, run_example, start, ... |

## Entry Points

- `examples/reference/gpui-ce/legacy/window_shadow.rs::WindowShadow.render`
- `examples/reference/gpui-ce/learn/interactive_elements.rs::MouseEventsDemo.render`
- `examples/reference/gpui-ce/learn/custom_drawing.rs::DrawingCanvas.render`

## How to Explore

```
analyze(operation:"communities", id:"community-19")
explore(operation:"context", task:"understand reference/gpui-ce · render · custom_drawing", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/legacy/window_shadow.rs::WindowShadow.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
