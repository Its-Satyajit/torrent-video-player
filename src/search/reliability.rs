//! Reliability scoring for search engines.
//!
//! Every engine is scored per Nova category on the facts of the last searches:
//! did it answer, how fast compared with the other engines of the same search,
//! and how many usable rows did it return. The score steers the engine queue
//! order and the per-engine timeout; it never hides an engine.
//!
//! Blend: outcome 50%, speed 30%, yield 20%. The stored value is an EWMA with
//! `ALPHA`, seeded by the first sample, clamped to `[0, 1]`. Engines with fewer
//! than [`MIN_TRUSTED_SAMPLES`] samples keep the neutral ordering key so one
//! lucky or unlucky search cannot reorder the pool.

use std::time::Duration;

/// Starting score of an engine with no history.
pub const NEUTRAL_SCORE: f32 = 0.5;
/// Samples needed before a score is trusted for ordering.
pub const MIN_TRUSTED_SAMPLES: u32 = 3;
/// EWMA weight of the newest outcome (queue-order score).
pub const ALPHA: f32 = 0.15;
/// EWMA weight of the newest latency sample.
pub const LATENCY_ALPHA: f32 = 0.3;
/// Smallest timeout an engine can be given, however fast it looks.
pub const MIN_ENGINE_TIMEOUT: Duration = Duration::from_secs(5);
/// Multiple of the measured latency an engine is allowed before a timeout.
pub const TIMEOUT_LATENCY_FACTOR: u32 = 3;
/// Completed samples needed before auto-disable treats an engine as unreliable.
pub const AUTO_DISABLE_MIN_SAMPLES: u32 = 5;
/// Success rate below which trained engine history is considered unreliable.
pub const AUTO_DISABLE_MAX_SUCCESS_RATE: f32 = 0.30;

/// Facts about one finished engine run, as reported by the search scheduler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineOutcome {
    /// The process ran and produced parseable output.
    pub ok: bool,
    /// The run hit its timeout (implies `ok == false`).
    pub timed_out: bool,
    pub results: usize,
    /// Rows the parser rejected.
    pub malformed: usize,
    pub elapsed_ms: u64,
    /// Median elapsed time of the engines finished before this one in the same
    /// search; `None` while this is the first engine to finish.
    pub reference_ms: Option<u64>,
}

impl EngineOutcome {
    /// Map the run onto a `[0, 1]` quality value.
    pub fn value(&self) -> f32 {
        let outcome = if self.ok {
            if self.results > 0 { 1.0 } else { 0.35 }
        } else {
            0.0
        };
        let speed = match self.reference_ms {
            Some(reference) if reference > 0 => {
                let limit = (reference as f32 * 2.0).max(1.0);
                1.0 - (self.elapsed_ms as f32 / limit).clamp(0.0, 1.0)
            }
            _ => 0.5,
        };
        let total = (self.results + self.malformed + 1) as f32;
        let yield_score = self.results as f32 / total;
        outcome * 0.5 + speed * 0.3 + yield_score * 0.2
    }
}

/// Persisted reliability of one `(engine, category)` pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reliability {
    pub score: f32,
    pub samples: u32,
    pub latency_ms: u64,
    /// Completed runs that produced parseable output (`ok == true`).
    pub successes: u32,
    /// Runs that failed or timed out (`ok == false`).
    pub failures: u32,
    /// Failed runs that hit the engine timeout.
    pub timeouts: u32,
    /// Elapsed time of the most recent run, in milliseconds.
    pub last_latency_ms: u64,
    /// Result rows returned by the most recent run.
    pub last_results: usize,
}

impl Default for Reliability {
    fn default() -> Self {
        Self::neutral()
    }
}

impl Reliability {
    /// No history: neutral score, no latency, untrusted.
    pub fn neutral() -> Self {
        Self {
            score: NEUTRAL_SCORE,
            samples: 0,
            latency_ms: 0,
            successes: 0,
            failures: 0,
            timeouts: 0,
            last_latency_ms: 0,
            last_results: 0,
        }
    }

    /// Build a row from stored values (`samples == 0` ignores the rest).
    /// Breakdown fields stay at zero so legacy/seeded rows don't invent a
    /// success rate they never recorded.
    pub fn from_parts(score: f32, samples: u32, latency_ms: u64) -> Self {
        if samples == 0 {
            return Self::neutral();
        }
        Self {
            score: score.clamp(0.0, 1.0),
            samples,
            latency_ms,
            successes: 0,
            failures: 0,
            timeouts: 0,
            last_latency_ms: 0,
            last_results: 0,
        }
    }

    /// Build a row from every persisted field.
    #[allow(clippy::too_many_arguments)]
    pub fn from_stored(
        score: f32,
        samples: u32,
        latency_ms: u64,
        successes: u32,
        failures: u32,
        timeouts: u32,
        last_latency_ms: u64,
        last_results: usize,
    ) -> Self {
        if samples == 0 {
            return Self::neutral();
        }
        Self {
            score: score.clamp(0.0, 1.0),
            samples,
            latency_ms,
            successes,
            failures,
            timeouts,
            last_latency_ms,
            last_results,
        }
    }

    /// Whether enough runs exist for the score to steer queue order/timeouts.
    pub fn trusted(&self) -> bool {
        self.samples >= MIN_TRUSTED_SAMPLES
    }

    /// Recorded success share, or `None` for legacy rows with no breakdown.
    pub fn success_rate(&self) -> Option<f32> {
        let total = self.successes + self.failures;
        (total > 0).then(|| self.successes as f32 / total as f32)
    }

    /// Whether this category has enough successful history to protect a
    /// plugin from auto-disable even if another category failed.
    pub fn protects_from_auto_disable(&self) -> bool {
        self.samples >= MIN_TRUSTED_SAMPLES
            && self
                .success_rate()
                .is_some_and(|rate| rate >= AUTO_DISABLE_MAX_SUCCESS_RATE)
    }

    /// Ordering key: the neutral prior until enough samples exist.
    pub fn ordering_key(&self) -> f32 {
        if self.samples < MIN_TRUSTED_SAMPLES {
            NEUTRAL_SCORE
        } else {
            self.score
        }
    }

    /// Fold one finished run into the score, keeping the newest latency.
    pub fn record(&mut self, outcome: &EngineOutcome) {
        if outcome.ok {
            self.successes = self.successes.saturating_add(1);
        } else {
            self.failures = self.failures.saturating_add(1);
            if outcome.timed_out {
                self.timeouts = self.timeouts.saturating_add(1);
            }
        }
        self.last_latency_ms = outcome.elapsed_ms;
        self.last_results = outcome.results;
        let value = outcome.value();
        self.score = if self.samples == 0 {
            value
        } else {
            self.score * (1.0 - ALPHA) + value * ALPHA
        }
        .clamp(0.0, 1.0);
        self.latency_ms = if self.samples == 0 || self.latency_ms == 0 {
            outcome.elapsed_ms
        } else {
            (self.latency_ms as f32 * (1.0 - LATENCY_ALPHA)
                + outcome.elapsed_ms as f32 * LATENCY_ALPHA) as u64
        };
        self.samples = self.samples.saturating_add(1);
    }

    /// Timeout for this engine: three times its measured latency once trusted,
    /// never below [`MIN_ENGINE_TIMEOUT`] and never above `default`.
    pub fn timeout(&self, default: Duration) -> Duration {
        if self.samples < MIN_TRUSTED_SAMPLES || self.latency_ms == 0 {
            return default;
        }
        let measured = Duration::from_millis(
            self.latency_ms
                .saturating_mul(TIMEOUT_LATENCY_FACTOR as u64),
        );
        measured
            .max(MIN_ENGINE_TIMEOUT)
            .min(default)
            .max(MIN_ENGINE_TIMEOUT.min(default))
    }
}

/// Median of an unsorted slice of latencies (even counts take the lower
/// middle value; the value orders engines, it does not need to be exact).
pub fn median_latency(values: &[u64]) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    Some(sorted[(sorted.len() - 1) / 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(results: usize, elapsed_ms: u64, reference_ms: Option<u64>) -> EngineOutcome {
        EngineOutcome {
            ok: true,
            timed_out: false,
            results,
            malformed: 0,
            elapsed_ms,
            reference_ms,
        }
    }

    #[test]
    fn a_fresh_engine_starts_neutral_and_untrusted() {
        let reliability = Reliability::neutral();
        assert_eq!(reliability.score, NEUTRAL_SCORE);
        assert_eq!(reliability.samples, 0);
        assert_eq!(reliability.ordering_key(), NEUTRAL_SCORE);
        assert_eq!(reliability.timeout(Duration::from_secs(30)).as_secs(), 30);
    }

    #[test]
    fn failures_lower_and_successes_raise_the_score() {
        let mut reliability = Reliability::neutral();
        reliability.record(&ok(40, 500, Some(500)));
        let after_success = reliability.score;
        assert!(after_success > NEUTRAL_SCORE, "{after_success}");
        for _ in 0..10 {
            reliability.record(&EngineOutcome {
                ok: false,
                timed_out: true,
                results: 0,
                malformed: 0,
                elapsed_ms: 30_000,
                reference_ms: Some(500),
            });
        }
        assert!(
            reliability.score < 0.3,
            "repeated timeouts must sink the score: {}",
            reliability.score
        );
    }

    #[test]
    fn outcomes_accumulate_success_failure_and_last_run_details() {
        let mut reliability = Reliability::neutral();
        assert!(!reliability.trusted());
        assert_eq!(reliability.success_rate(), None);
        reliability.record(&ok(12, 640, Some(600)));
        assert_eq!(reliability.successes, 1);
        assert_eq!(reliability.failures, 0);
        assert_eq!(reliability.timeouts, 0);
        assert_eq!(reliability.last_latency_ms, 640);
        assert_eq!(reliability.last_results, 12);
        assert!(!reliability.trusted());
        reliability.record(&EngineOutcome {
            ok: false,
            timed_out: true,
            results: 0,
            malformed: 0,
            elapsed_ms: 30_000,
            reference_ms: Some(600),
        });
        assert_eq!(reliability.successes, 1);
        assert_eq!(reliability.failures, 1);
        assert_eq!(reliability.timeouts, 1);
        assert_eq!(reliability.last_latency_ms, 30_000);
        assert_eq!(reliability.last_results, 0);
        assert_eq!(reliability.success_rate(), Some(0.5));
        reliability.record(&ok(4, 500, Some(600)));
        assert!(reliability.trusted());
        let stored = Reliability::from_stored(0.7, 3, 800, 2, 1, 1, 500, 4);
        assert!(stored.trusted());
        assert_eq!(stored.successes, 2);
        assert_eq!(stored.failures, 1);
        assert_eq!(stored.timeouts, 1);
        assert_eq!(stored.last_latency_ms, 500);
        assert_eq!(stored.last_results, 4);
        assert_eq!(Reliability::from_parts(0.7, 3, 800).success_rate(), None);
    }

    #[test]
    fn one_outcome_moves_the_score_by_at_most_the_ewma_weight() {
        let mut reliability = Reliability::from_parts(0.5, 10, 800);
        reliability.record(&EngineOutcome {
            ok: false,
            timed_out: true,
            results: 0,
            malformed: 0,
            elapsed_ms: 30_000,
            reference_ms: Some(800),
        });
        assert!((reliability.score - (0.5 * (1.0 - ALPHA))).abs() < 1e-6);
    }

    #[test]
    fn ordering_ignores_untrusted_scores() {
        let lucky = Reliability::from_parts(1.0, 2, 100);
        assert_eq!(lucky.ordering_key(), NEUTRAL_SCORE);
        let trusted = Reliability::from_parts(0.9, MIN_TRUSTED_SAMPLES, 100);
        assert_eq!(trusted.ordering_key(), 0.9);
    }

    #[test]
    fn adaptive_timeout_uses_the_measured_latency_with_a_floor() {
        let fast = Reliability::from_parts(0.9, 5, 400);
        assert_eq!(fast.timeout(Duration::from_secs(30)).as_secs(), 5);
        let slow = Reliability::from_parts(0.9, 5, 6_000);
        assert_eq!(slow.timeout(Duration::from_secs(30)).as_secs(), 18);
        let very_slow = Reliability::from_parts(0.9, 5, 60_000);
        assert_eq!(very_slow.timeout(Duration::from_secs(30)).as_secs(), 30);
    }

    #[test]
    fn median_latency_handles_empty_and_odd_counts() {
        assert_eq!(median_latency(&[]), None);
        assert_eq!(median_latency(&[900, 100, 500]), Some(500));
    }

    #[test]
    fn auto_disable_thresholds_require_outcome_history() {
        let mut reliability = Reliability::neutral();
        assert_eq!(reliability.success_rate(), None);
        assert!(!reliability.protects_from_auto_disable());
        for _ in 0..AUTO_DISABLE_MIN_SAMPLES {
            reliability.record(&EngineOutcome {
                ok: false,
                timed_out: true,
                results: 0,
                malformed: 0,
                elapsed_ms: 1_000,
                reference_ms: None,
            });
        }
        assert_eq!(reliability.samples, AUTO_DISABLE_MIN_SAMPLES);
        assert_eq!(reliability.success_rate(), Some(0.0));
        assert!(!reliability.protects_from_auto_disable());

        let mut one_success = Reliability::neutral();
        one_success.record(&EngineOutcome {
            ok: true,
            timed_out: false,
            results: 3,
            malformed: 0,
            elapsed_ms: 500,
            reference_ms: None,
        });
        for _ in 0..4 {
            one_success.record(&EngineOutcome {
                ok: false,
                timed_out: false,
                results: 0,
                malformed: 0,
                elapsed_ms: 500,
                reference_ms: None,
            });
        }
        assert_eq!(one_success.samples, 5);
        assert_eq!(one_success.success_rate(), Some(0.2));

        let mut healthy = Reliability::neutral();
        for _ in 0..MIN_TRUSTED_SAMPLES {
            healthy.record(&EngineOutcome {
                ok: true,
                timed_out: false,
                results: 2,
                malformed: 0,
                elapsed_ms: 300,
                reference_ms: None,
            });
        }
        assert!(healthy.protects_from_auto_disable());
        assert!(healthy.success_rate().unwrap() >= AUTO_DISABLE_MAX_SUCCESS_RATE);
    }
}
