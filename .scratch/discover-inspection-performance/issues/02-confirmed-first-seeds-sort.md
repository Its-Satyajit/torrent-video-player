# 02 — Default Seeds sort keeps confirmed videos on top

Status: done

## Scope

- In `src/search/organize.rs`, default `SearchSort::Seeds` groups results by
  inspection state: `Confirmed` first, then `Pending`/`Resolving`, then
  `NoVideo`/`Unavailable`/`Deferred` when `show_all` displays them.
- Within each group keep seeds descending and original index order as tie-break.
- Add unit tests covering checked lower-seed vs unchecked higher-seed rows and
  ordering as new pending results arrive.

## Comments

`SearchSort::Seeds` now sorts by inspection group first (Confirmed → Pending/Resolving → NoVideo/Unavailable/Deferred), then seeds descending and original index. Added `default_seeds_sort_keeps_confirmed_video_results_on_top` covering lower-seed confirmed rows vs higher-seed pending rows, newly arrived pending rows, and show_all ordering.
