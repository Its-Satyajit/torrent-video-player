# Multi-file torrent selection guidance and Download all videos

Status: Done

Findings: F10. Plan: `../spec.md` section 3.

## Acceptance
- Fresh multi-video torrent shows `details.selection_hint` and
  `details.download_all`; `details.deselect_all_videos` and `details.start`
  are absent until a selection exists.
- `details.download_all` selects all videos and starts the download.
- Manual selection flow and single-video auto-play are unchanged.

## Comments

Implemented: `details.selection_hint`, `details.download_all` primary action for fresh multi-video torrents, `details.deselect_all_videos` hidden when nothing is selected. Verified: `debug_ui::multi_video_torrent_offers_guidance_and_download_all`; existing multi-selection tests pass; `04-torrent-details` baseline unchanged.
