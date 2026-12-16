---
name: gortex-gpui-ce-learn-render-corner-smoothing-haptic-feedback
description: "Work in the gpui-ce/learn · render · corner_smoothing · haptic_feedback area — 70 symbols across 3 files (94% cohesion)"
---

# gpui-ce/learn · render · corner_smoothing · haptic_feedback

70 symbols | 3 files | 94% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/learn/corner_smoothing.rs`
- `examples/reference/gpui-ce/learn/haptic_feedback.rs`
- `examples/reference/gpui-ce/learn/motion_showcase.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/learn/corner_smoothing.rs` | Clone |
| `examples/reference/gpui-ce/learn/haptic_feedback.rs` | SliderDrag, render |
| `examples/reference/gpui-ce/learn/motion_showcase.rs` | attention, content, stop, button, primary, ... |

## Entry Points

- `examples/reference/gpui-ce/learn/motion_showcase.rs::MotionShowcase.render`
- `examples/reference/gpui-ce/learn/motion_showcase.rs::changing_pass_duration_preserves_an_active_pulse_phase`

## Connected Communities

- **gpui-ce/learn · Settings** (1 cross-edges)

## How to Explore

```
analyze(operation:"communities", id:"community-27")
explore(operation:"context", task:"understand gpui-ce/learn · render · corner_smoothing · haptic_feedback", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/learn/motion_showcase.rs::MotionShowcase.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
