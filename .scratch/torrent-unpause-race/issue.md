# Unpause is not a race

## Problem

`media_pipeline::mixed_torrent_is_confirmed_plays_and_gets_subtitles_and_poster`
failed once under full-suite parallel load with

```
timed out waiting for poster artwork fetched
```

The artwork fetch did not time out — it failed in ~1.6 ms with

```
Torrent error: failed to resume torrent: torrent is already live
```

`Session::unpause` checked `handle.is_paused()` and then called
`session.unpause(...)`. Between the check and the call, another caller
(playback bring-up, a parallel artwork fetch for a sibling file, the download
queue) could make the torrent live, and librqbit then rejected the unpause with
`torrent is already live`. Every caller treats unpause as "make sure it runs",
so the error is spurious.

## Fix

`unpause` now treats that outcome as success: if the handle is no longer paused,
or the engine answers `already live`, it returns `Ok(())`. The intent —
"this torrent should be live" — is already satisfied.

## Test

`tests/torrent_flow.rs::resuming_a_torrent_that_someone_else_made_live_is_not_an_error`
hammers one torrent from 8 threads × 5 rounds through `unpause` while another
task keeps it live, and fails without the fix.

## Coverage

`cargo test --test media_pipeline` also stopped flaking: 10/10 consecutive runs
after the fix.
