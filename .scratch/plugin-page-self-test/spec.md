# Plugin self-test on the Plugins page

## Goal

Let the user check an installed plugin without running a Discover search, by
querying one predefined search term for each video-related category this app
supports.

## Rules

- Video categories tested: `movies` ("matrix"), `tv` ("breaking bad"),
  `anime` ("naruto"), `music` ("lofi").
- Non-video categories (`books`, `games`, `software`, `pictures`) are ignored
  and never queried.
- Only categories the plugin declares are tested; a plugin that declares no
  categories is tested with `all` ("matrix"), and a plugin that declares only
  non-video categories reports that it has no video-related categories.
- Each category runs in its own Nova process in parallel, reports result count
  and elapsed time or a per-category error, and does not record reliability
  outcomes or change enable/disable state.
- The Plugins page shows the per-category result panel on the plugin row.

## Out of scope

- Editing the predefined queries in the UI.
- Using the self-test result for auto-disable decisions.
