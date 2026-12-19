# Warn about the same release under another infohash

Status: resolved
Type: task

## Problem

Two search results for the same release re-uploaded by different people are
different torrents by design (different infohashes), so nothing in the app
noticed them: the user could download the same 4 GB twice.

## Fix

Deliberately a warning, never a merge — content matching is heuristic and a
wrong merge would hide a result or drop a provider.

- `Inspection::content_key()`: the normalized classification title (lowercase,
  alphanumerics only) plus the total video bytes of the torrent. Coarse on
  purpose: two uploads of one release match, a 1080p and a 720p release do not.
- `organize_results` counts entries sharing a content key among confirmed
  results and sets `DiscoverEntry::same_content` (1 = no likely duplicate).
- `src/ui/discover_card.rs` renders a `search.result.<n>.duplicate` badge (`×N`
  with a copy icon, aria label "Likely the same release as N other results")
  next to the confirmed tick. Both results stay in the list and stay playable.

## Verification

- `search::organize::tests::warns_about_the_same_release_under_another_infohash`:
  two infohashes, same title and video bytes → two separate entries, both
  `same_content == 2`; changing the size/provider title to a different release
  clears the flag.
- `debug_ui::debug_gpui_discover_warns_about_likely_duplicate_releases`: injected
  confirmed results render two cards, each with the "Likely the same release as
  1 other result" badge, and both keep their Play action.
