---
name: gortex-gpui-ce-bench-5-dirs
description: "Work in the gpui-ce/bench +5 dirs area — 64 symbols across 8 files (67% cohesion)"
---

# gpui-ce/bench +5 dirs

64 symbols | 8 files | 67% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/bench/data_table.rs`
- `examples/reference/gpui-ce/bench/pattern.rs`
- `examples/reference/gpui-ce/learn/blur.rs`
- `examples/reference/gpui-ce/learn/text.rs`
- `examples/reference/gpui-ce/legacy/svg/svg.rs`
- `examples/reference/gpui-ce/legacy/tree.rs`
- `examples/reference/gpui-ce/text_transform_preview.rs`
- `src/main.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/bench/data_table.rs` | IntoElement |
| `examples/reference/gpui-ce/bench/pattern.rs` | render, PatternExample, _cx, _window |
| `examples/reference/gpui-ce/learn/blur.rs` | frosted_panel, busy_background, adjacent_per_block_blur, text, BlurExample, ... |
| `examples/reference/gpui-ce/learn/text.rs` | content, text_decoration_example, colors, colors, render, ... |
| `examples/reference/gpui-ce/legacy/svg/svg.rs` | _cx, render, _window, SvgExample |
| `examples/reference/gpui-ce/legacy/tree.rs` | main, Tree, start, run_example, render |
| `examples/reference/gpui-ce/text_transform_preview.rs` | _window, render, TextTransformPreview, _cx |
| `src/main.rs` | render, _window, _cx, AppView |

## Entry Points

- `examples/reference/gpui-ce/bench/pattern.rs::PatternExample.render`
- `examples/reference/gpui-ce/text_transform_preview.rs::TextTransformPreview.render`
- `examples/reference/gpui-ce/learn/text.rs::TextExample.render`

## How to Explore

```
analyze(operation:"communities", id:"community-35")
explore(operation:"context", task:"understand gpui-ce/bench +5 dirs", format:"gcx")
relations(operation:"usages", target:{symbol:"examples/reference/gpui-ce/bench/pattern.rs::PatternExample.render"}, format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
