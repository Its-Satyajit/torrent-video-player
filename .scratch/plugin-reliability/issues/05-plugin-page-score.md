# Show the score on the plugin card, with a reset

Status: implemented and verified

## Requirement

The Plugins screen shows each engine's reliability so the ordering is
explainable, and lets the user forget a score that no longer reflects reality.

## Behaviour

- Per card: `Reliability` row with a bar, the percentage, the number of scored
  searches and the average latency (`<engine>.reliability`, Role::Label).
- A plugin that has not finished a search shows `not scored` with
  "fills in after your next search" and no bar fill.
- Colour: green ≥ 60 %, amber ≥ 35 %, red below.
- `Reset score` (`plugins.<engine>.reset_score`) clears the engine's rows in
  memory and in `engine_reliability`, returning it to the neutral prior.
- Which row is shown: the `all`-category score when it has samples, otherwise
  the most-sampled category; untried rows are ignored.

## Verification

- `best_reliability` unit tests (all-category preference, unsampled rows
  ignored, most-sampled fallback, latency formatting).
- `plugins_page_shows_and_resets_reliability_scores` drives the real UI: a
  fresh plugin is unscored with no reset button, one fixture search produces a
  percentage and the reset button, and reset returns it to "not scored" with no
  rows left in the coordinator.
