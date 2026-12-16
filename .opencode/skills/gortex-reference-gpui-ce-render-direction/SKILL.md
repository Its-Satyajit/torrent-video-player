---
name: gortex-reference-gpui-ce-render-direction
description: "Work in the reference/gpui-ce · render · direction area — 28 symbols across 4 files (90% cohesion)"
---

# reference/gpui-ce · render · direction

28 symbols | 4 files | 90% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/direction.rs`
- `examples/reference/gpui-ce/learn/motion_showcase.rs`
- `examples/reference/gpui-ce/legacy/inline_layout.rs`
- `examples/reference/gpui-ce/text_system.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/direction.rs` | main |
| `examples/reference/gpui-ce/learn/motion_showcase.rs` | Default |
| `examples/reference/gpui-ce/legacy/inline_layout.rs` | main |
| `examples/reference/gpui-ce/text_system.rs` | label, inline_badge, content, sample_row, title, ... |

## Entry Points

- `examples/reference/gpui-ce/text_system.rs::TextSystemExample.render`
- `examples/reference/gpui-ce/direction.rs::main`

## How to Explore

```
analyze(operation:"communities", id:"community-60")
explore(operation:"context", task:"understand reference/gpui-ce · render · direction", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/text_system.rs::TextSystemExample.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
