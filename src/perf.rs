//! Opt-in frame-time probe (`SWARMIO_FRAME_LOG=1`).
//!
//! Collects render build time, time between renders, software video frame
//! time, tick rate and notify rate, and prints a rolling summary every 5 s to
//! stderr and the app log. Off by default with no cost beyond an `enabled`
//! check on the render path.
//!
//! Built with `--features frame-profiler`, the summary also includes GPUI's
//! own histograms (`draw_ms`, `dirty_to_present_ms`, `present_interval_ms`,
//! `input_latency_ms` and the on-time/late frame counts), which cover layout,
//! paint and presentation rather than just the element-tree build.

use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::Instant;

const WINDOW: std::time::Duration = std::time::Duration::from_secs(5);

struct Samples {
    frames: u32,
    intervals_us: Vec<u64>,
    build_us: Vec<u64>,
    sw_frames: u32,
    sw_us: Vec<u64>,
    ticks: u32,
    tick_notifies: u32,
    tick_us: Vec<u64>,
    last_render: Option<Instant>,
    last_report: Option<Instant>,
    screen: &'static str,
    status: &'static str,
    #[cfg(feature = "frame-profiler")]
    prev_frame: Option<gpui::FrameDurationSnapshot>,
    #[cfg(feature = "frame-profiler")]
    prev_latency: Option<gpui::InputLatencySnapshot>,
    #[cfg(feature = "frame-profiler")]
    prev_on_time: u64,
    #[cfg(feature = "frame-profiler")]
    prev_late: u64,
    #[cfg(feature = "frame-profiler")]
    prev_missed: u64,
    /// GPUI journal reader for draw phases and slow view phases (ticket-04
    /// diagnostics: names which phase of a frame costs the time).
    #[cfg(feature = "frame-profiler")]
    phases: PhaseSamples,
}

/// Accumulated draw-phase and per-view timings for one reporting window, read
/// from GPUI's foreground journal.
#[cfg(feature = "frame-profiler")]
struct PhaseSamples {
    collector: Option<gpui::profiler::journal::ForegroundJournalCollector>,
    /// One `(request_layout, prepaint, paint)` triple per drawn frame, in
    /// microseconds.
    draws: Vec<(u64, u64, u64)>,
    /// Per view phase above GPUI's floor: name, phase, total and max self time
    /// in microseconds, and how many frames it showed up in.
    views: Vec<(String, &'static str, u64, u64, u32)>,
}

#[cfg(feature = "frame-profiler")]
impl PhaseSamples {
    const fn new() -> Self {
        Self {
            collector: None,
            draws: Vec::new(),
            views: Vec::new(),
        }
    }

    /// Drain what the journal recorded since the last report and fold it into
    /// this window's per-phase and per-view totals.
    fn drain(&mut self, app: &gpui::App) {
        use gpui::profiler::journal::ForegroundEvent;
        let collector = self
            .collector
            .get_or_insert_with(|| app.foreground_journal().collector());
        for entry in collector.collect_unseen().entries {
            let gpui::profiler::journal::ForegroundJournalEntry::Event(event) = entry else {
                continue;
            };
            match event {
                ForegroundEvent::Draw(timing) => self.draws.push((
                    timing.phases.request_layout.as_micros() as u64,
                    timing.phases.prepaint.as_micros() as u64,
                    timing.phases.paint.as_micros() as u64,
                )),
                ForegroundEvent::View(view) => {
                    let micros = view.self_duration.as_micros() as u64;
                    let phase = view.phase.as_str();
                    match self
                        .views
                        .iter_mut()
                        .find(|(name, p, ..)| *p == phase && *name == view.name)
                    {
                        Some((_, _, total, max, count)) => {
                            *total += micros;
                            *max = (*max).max(micros);
                            *count += 1;
                        }
                        None => self
                            .views
                            .push((view.name.to_string(), phase, micros, micros, 1)),
                    }
                }
                _ => {}
            }
        }
    }

    fn reset(&mut self) {
        self.draws.clear();
        self.views.clear();
    }

    fn summary(&mut self) -> Option<String> {
        if self.draws.is_empty() && self.views.is_empty() {
            return None;
        }
        let mut out = String::new();
        if !self.draws.is_empty() {
            let per_phase = |pick: fn(&(u64, u64, u64)) -> u64| -> String {
                let mut values: Vec<u64> = self.draws.iter().map(pick).collect();
                values.sort_unstable();
                format!(
                    "{:.2}/{:.2}",
                    percentile_us(&values, 0.50),
                    percentile_us(&values, 0.95)
                )
            };
            out.push_str(&format!(
                " phases_ms rl={} pre={} paint={}",
                per_phase(|d| d.0),
                per_phase(|d| d.1),
                per_phase(|d| d.2)
            ));
        }
        if !self.views.is_empty() {
            self.views
                .sort_by(|a, b| (b.2).cmp(&a.2).then_with(|| b.3.cmp(&a.3)));
            let top: Vec<String> = self
                .views
                .iter()
                .take(4)
                .map(|(name, phase, total, max, count)| {
                    format!(
                        "{}:{phase} total={:.1}ms max={:.1}ms n={count}",
                        name,
                        *total as f64 / 1000.0,
                        *max as f64 / 1000.0
                    )
                })
                .collect();
            out.push_str(&format!(" top_views[{}]", top.join(" | ")));
        }
        Some(out)
    }
}

#[cfg(feature = "frame-profiler")]
fn percentile_us(sorted: &[u64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx] as f64 / 1000.0
}

impl Samples {
    const fn new() -> Self {
        Self {
            frames: 0,
            intervals_us: Vec::new(),
            build_us: Vec::new(),
            sw_frames: 0,
            sw_us: Vec::new(),
            ticks: 0,
            tick_notifies: 0,
            tick_us: Vec::new(),
            last_render: None,
            last_report: None,
            screen: "-",
            status: "-",
            #[cfg(feature = "frame-profiler")]
            prev_frame: None,
            #[cfg(feature = "frame-profiler")]
            prev_latency: None,
            #[cfg(feature = "frame-profiler")]
            prev_on_time: 0,
            #[cfg(feature = "frame-profiler")]
            prev_late: 0,
            #[cfg(feature = "frame-profiler")]
            prev_missed: 0,
            #[cfg(feature = "frame-profiler")]
            phases: PhaseSamples::new(),
        }
    }

    fn reset(&mut self, now: Instant) {
        #[cfg(feature = "frame-profiler")]
        self.phases.reset();
        self.frames = 0;
        self.intervals_us.clear();
        self.build_us.clear();
        self.sw_frames = 0;
        self.sw_us.clear();
        self.ticks = 0;
        self.tick_notifies = 0;
        self.tick_us.clear();
        self.last_report = Some(now);
    }
}

fn state() -> Option<&'static Mutex<Samples>> {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    static STATE: OnceLock<Mutex<Samples>> = OnceLock::new();
    let enabled = *ENABLED.get_or_init(|| {
        std::env::var("SWARMIO_FRAME_LOG")
            .map(|v| !matches!(v.as_str(), "" | "0" | "false" | "off"))
            .unwrap_or(false)
    });
    if !enabled {
        return None;
    }
    Some(STATE.get_or_init(|| Mutex::new(Samples::new())))
}

pub fn enabled() -> bool {
    state().is_some()
}

fn pct(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx]
}

fn summary(values: &mut [u64]) -> (u64, u64, u64) {
    values.sort_unstable();
    (
        pct(values, 0.50),
        pct(values, 0.95),
        values.last().copied().unwrap_or(0),
    )
}

fn report_line(s: &mut Samples, secs: f64) -> String {
    let (ip50, ip95, ipmax) = summary(&mut s.intervals_us);
    let (bp50, bp95, bpmax) = summary(&mut s.build_us);
    let (sp50, sp95, spmax) = summary(&mut s.sw_us);
    let (tp50, tp95, tpmax) = summary(&mut s.tick_us);
    format!(
        "frames={:.1}/s interval_ms p50={:.1} p95={:.1} max={:.1} build_ms p50={:.2} p95={:.2} max={:.2} sw_frames={:.1}/s sw_ms p50={:.2} p95={:.2} max={:.2} tick_ms p50={:.2} p95={:.2} max={:.2} ticks={:.1}/s tick_notifies={:.1}/s screen={} status={}",
        s.frames as f64 / secs,
        ip50 as f64 / 1000.0,
        ip95 as f64 / 1000.0,
        ipmax as f64 / 1000.0,
        bp50 as f64 / 1000.0,
        bp95 as f64 / 1000.0,
        bpmax as f64 / 1000.0,
        s.sw_frames as f64 / secs,
        sp50 as f64 / 1000.0,
        sp95 as f64 / 1000.0,
        spmax as f64 / 1000.0,
        tp50 as f64 / 1000.0,
        tp95 as f64 / 1000.0,
        tpmax as f64 / 1000.0,
        s.ticks as f64 / secs,
        s.tick_notifies as f64 / secs,
        s.screen,
        s.status,
    )
}

/// Record one completed `AppView::render` build.
pub fn frame(screen: &'static str, status: &'static str, build: std::time::Duration) {
    let Some(state) = state() else { return };
    let now = Instant::now();
    let Ok(mut s) = state.lock() else { return };
    if let Some(prev) = s.last_render {
        s.intervals_us
            .push(now.duration_since(prev).as_micros() as u64);
    }
    s.last_render = Some(now);
    s.frames += 1;
    s.build_us.push(build.as_micros() as u64);
    s.screen = screen;
    s.status = status;
}

/// Record one software video frame render attempt.
pub fn software_frame(elapsed: std::time::Duration, produced: bool) {
    let Some(state) = state() else { return };
    let Ok(mut s) = state.lock() else { return };
    if produced {
        s.sw_frames += 1;
    }
    s.sw_us.push(elapsed.as_micros() as u64);
}

/// Record one event-tick pass and whether it called `cx.notify()`.
pub fn tick(notified: bool, elapsed: std::time::Duration) {
    let Some(state) = state() else { return };
    let Ok(mut s) = state.lock() else { return };
    s.ticks += 1;
    s.tick_us.push(elapsed.as_micros() as u64);
    if notified {
        s.tick_notifies += 1;
    }
}

/// Print the rolling summary if the 5 s window has elapsed.
pub fn maybe_report(window: &gpui::Window, app: &gpui::App) {
    let Some(state) = state() else { return };
    let now = Instant::now();
    let Ok(mut s) = state.lock() else { return };
    let last = *s.last_report.get_or_insert(now);
    let elapsed = now.duration_since(last);
    if elapsed < WINDOW {
        return;
    }
    #[cfg_attr(not(feature = "frame-profiler"), allow(unused_mut))]
    let mut line = report_line(&mut s, elapsed.as_secs_f64());
    let viewport = window.viewport_size();
    let scale = window.scale_factor();
    line.push_str(&format!(
        " viewport={:.0}x{:.0} scale={:.2}",
        viewport.width.as_f32(),
        viewport.height.as_f32(),
        scale
    ));
    #[cfg(feature = "frame-profiler")]
    {
        line.push(' ');
        line.push_str(&gpui_report(window, app, &mut s));
    }
    #[cfg(not(feature = "frame-profiler"))]
    let _ = (window, app);
    eprintln!("[perf] {line}");
    crate::logging::log("perf", line);
    s.reset(now);
}

#[cfg(feature = "frame-profiler")]
fn gpui_report(window: &gpui::Window, app: &gpui::App, s: &mut Samples) -> String {
    macro_rules! fmt_hist {
        ($label:expr, $h:expr) => {{
            let p50 = $h.value_at_quantile(0.50) as f64 / 1e6;
            let p95 = $h.value_at_quantile(0.95) as f64 / 1e6;
            let max = $h.max() as f64 / 1e6;
            format!("{}_ms p50={:.2} p95={:.2} max={:.2}", $label, p50, p95, max)
        }};
    }
    let current = window.frame_duration_snapshot();
    let latency = window.input_latency_snapshot();
    let (mut draw, mut dirty, mut present) = (
        current.draw_duration_histogram.clone(),
        current.dirty_to_present_histogram.clone(),
        current.present_interval_histogram.clone(),
    );
    let mut lat = latency.latency_histogram.clone();
    if let Some(prev) = &s.prev_frame {
        let _ = draw.subtract(&prev.draw_duration_histogram);
        let _ = dirty.subtract(&prev.dirty_to_present_histogram);
        let _ = present.subtract(&prev.present_interval_histogram);
    }
    if let Some(prev) = &s.prev_latency {
        let _ = lat.subtract(&prev.latency_histogram);
    }
    let mut on_time = 0u64;
    let mut late = 0u64;
    let mut missed = 0u64;
    for bucket in &current.by_refresh_interval {
        on_time += bucket.frames_on_time;
        late += bucket.frames_late;
        missed += bucket.missed_refreshes;
    }
    let d_on_time = on_time.saturating_sub(s.prev_on_time);
    let d_late = late.saturating_sub(s.prev_late);
    let d_missed = missed.saturating_sub(s.prev_missed);
    s.prev_on_time = on_time;
    s.prev_late = late;
    s.prev_missed = missed;
    s.prev_frame = Some(current);
    s.prev_latency = Some(latency);
    let mut line = format!(
        "{} {} {} {} events_per_frame={:.1} on_time={d_on_time} late={d_late} missed_refreshes={d_missed} (cumulative on_time={on_time} late={late} missed={missed})",
        fmt_hist!("draw", draw),
        fmt_hist!("dirty_to_present", dirty),
        fmt_hist!("present_interval", present),
        fmt_hist!("input_latency", lat),
        s.prev_latency
            .as_ref()
            .map(|l| l.events_per_frame_histogram.mean())
            .unwrap_or(0.0),
    );
    s.phases.drain(app);
    if let Some(phases) = s.phases.summary() {
        line.push_str(&phases);
    }
    line
}
