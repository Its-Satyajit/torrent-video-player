# Discover: merge duplicate results that have no video

Status: resolved
Type: task

## Problem

`organize_results` merged duplicate search results by inspected infohash only for
`ResultInspection::Confirmed`. The same torrent returned by two providers is
one row while it has video, but with "show all" on the same torrent appeared
twice as `NoVideo` rows (and providers that return one release twice render as
two rows), because magnets dedupe by `btih:` in the raw list but a magnet and a
`.torrent` URL for the same torrent do not.

## Fix

`src/search/organize.rs` — the dedupe pass now takes the infohash from
`Confirmed` **and** `NoVideo` inspections, so both variants merge with the same
provider bookkeeping (`provider_count`, `extra_sources`, better-seeded winner).
`Unavailable` results have no inspection and therefore no infohash; they stay as
they are and still dedupe by link in the raw list.

## Verification

`search::organize::tests::duplicates_without_video_are_merged_by_infohash_too`:
two providers, same infohash, no video → one row, `provider_count == 2`, both
engines in `sources()`, best-seeded provider wins. The existing confirmed-video
dedupe test still passes.
