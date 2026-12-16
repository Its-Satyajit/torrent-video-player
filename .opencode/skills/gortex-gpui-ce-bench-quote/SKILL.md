---
name: gortex-gpui-ce-bench-quote
description: "Work in the gpui-ce/bench · Quote area — 39 symbols across 1 files (93% cohesion)"
---

# gpui-ce/bench · Quote

39 symbols | 1 files | 93% cohesion

## When to Use

Use this skill when working on files in:
- `examples/reference/gpui-ce/bench/data_table.rs`

## Key Files

| File | Symbols |
|------|---------|
| `examples/reference/gpui-ce/bench/data_table.rs` | market_cap, ttm, dividend_per_share, TableRow, turnover_ratio, ... |

## How to Explore

```
analyze(operation:"communities", id:"community-0")
explore(operation:"context", task:"understand gpui-ce/bench · Quote", format:"gcx")
```

_`format: "gcx"` returns the [GCX1 compact wire format](../../docs/wire-format.md) — round-trippable, ~27% fewer tokens than JSON. Drop it for JSON output; agents using `@gortex/wire` or the Go `github.com/gortexhq/gcx-go` package decode either._
