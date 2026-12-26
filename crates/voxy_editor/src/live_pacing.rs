//! The interactive profiler measures completed submissions separately from
//! physical presentation. It never waits for the compositor or a GPU fence.
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, time::Instant};
use voxy_render::{LiveDisplay, RenderOutcome, SceneSurface};

const INTERVALS: usize = 120;
// Leave the newest drawables in flight, even if one of them reported early.
const IN_FLIGHT: usize = 4;
const CAPACITY: usize = INTERVALS + 1 + IN_FLIGHT;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentationSnapshot {
    pub intervals: usize,
    pub submitted_fps_x10: Option<u32>,
    pub submission_p99_us: Option<u64>,
    #[serde(default)]
    pub submission_intervals_us: Vec<u64>,
    pub surface_retries: u32,
    pub display_clock: bool,
    pub display_fps_x10: Option<u32>,
    pub display_p99_us: Option<u64>,
    pub missing: usize,
    pub skipped: usize,
    pub invalid: usize,
}

#[derive(Debug)]
struct Stamp {
    tag: u32,
    at: Instant,
    display: Option<f64>,
    retries: u32,
}

#[derive(Default, Debug)]
pub(crate) struct LivePacing {
    display: Option<LiveDisplay>,
    attempted: bool,
    series: Option<(bool, (u32, u32))>,
    next_tag: u32,
    retries: u32,
    samples: VecDeque<Stamp>,
}

impl LivePacing {
    pub(crate) fn prepare(&mut self, host: &SceneSurface, playing: bool) {
        if !self.attempted {
            self.attempted = true;
            self.display = host.live_display();
        }
        let series = (playing, host.configured_size());
        if self.series != Some(series) {
            self.stop();
            self.series = Some(series);
        }
        self.next_tag = self.next_tag.wrapping_add(1).max(1);
        if let Some(display) = &self.display {
            display.request(self.next_tag);
        }
    }

    pub(crate) fn stop(&mut self) {
        if let Some(display) = &self.display {
            display.request(0);
        }
        self.samples.clear();
        self.retries = 0;
        self.series = None;
    }

    pub(crate) fn observe(&mut self, outcome: RenderOutcome, now: Instant) {
        if self.series.is_none() {
            return;
        }
        if outcome == RenderOutcome::Presented {
            if self.samples.len() == CAPACITY {
                self.samples.pop_front();
            }
            self.samples.push_back(Stamp {
                tag: self.next_tag,
                at: now,
                display: None,
                retries: std::mem::take(&mut self.retries),
            });
        } else {
            self.retries = self.retries.saturating_add(1);
        }
        if let Some(display) = &self.display {
            display.request(0);
            for (tag, time) in display.drain() {
                Self::accept(&mut self.samples, tag, time);
            }
        }
    }

    fn accept(samples: &mut VecDeque<Stamp>, tag: u32, time: f64) {
        if let Some(frame) = samples.iter_mut().rev().find(|f| f.tag == tag) {
            // Duplicate callbacks cannot repair a missing or skipped sample.
            frame.display = Some(if frame.display.is_none() {
                time
            } else {
                f64::NAN
            });
        }
    }

    pub(crate) fn snapshot(&self) -> PresentationSnapshot {
        self.summary(self.display.is_some())
    }

    fn summary(&self, display_clock: bool) -> PresentationSnapshot {
        let n = self.samples.len().saturating_sub(1 + IN_FLIGHT);
        let mut result = PresentationSnapshot {
            intervals: n,
            display_clock,
            ..Default::default()
        };
        if n == 0 {
            return result;
        }
        let mut cpu = [0.; INTERVALS];
        let mut screen = [0.; INTERVALS];
        let mut last = None;
        for (i, frame) in self.samples.iter().take(n + 1).enumerate() {
            if i > 0 {
                cpu[i - 1] = frame
                    .at
                    .saturating_duration_since(self.samples[i - 1].at)
                    .as_secs_f64();
                result.surface_retries = result.surface_retries.saturating_add(frame.retries);
            }
            if !display_clock {
                continue;
            }
            match frame.display {
                None => result.missing += 1,
                Some(0.) => result.skipped += 1,
                Some(t) if !t.is_finite() || t < 0. => result.invalid += 1,
                Some(t) => {
                    if let Some(prior) = last {
                        if t <= prior {
                            result.invalid += 1;
                        }
                        screen[i - 1] = t - prior;
                    }
                }
            }
            last = frame.display;
        }
        result.submission_intervals_us = cpu[..n]
            .iter()
            .map(|seconds| (seconds * 1_000_000.).round() as u64)
            .collect();
        if let Some((rate, p99)) = metrics(&mut cpu[..n]) {
            result.submitted_fps_x10 = Some(rate);
            result.submission_p99_us = Some(p99);
        }
        if display_clock
            && result.skipped + result.missing + result.invalid == 0
            && let Some((rate, p99)) = metrics(&mut screen[..n])
        {
            result.display_fps_x10 = Some(rate);
            result.display_p99_us = Some(p99);
        }
        result
    }
}

fn metrics(intervals: &mut [f64]) -> Option<(u32, u64)> {
    if intervals.is_empty() || intervals.iter().any(|t| !t.is_finite() || *t <= 0.) {
        return None;
    }
    let rate = intervals.len() as f64 * 10. / intervals.iter().sum::<f64>();
    let rank = (99 * intervals.len()).div_ceil(100) - 1;
    let (_, p99, _) = intervals.select_nth_unstable_by(rank, f64::total_cmp);
    Some((rate.round() as u32, (*p99 * 1_000_000.).round() as u64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn session() -> LivePacing {
        let mut meter = LivePacing {
            series: Some((true, (1920, 1080))),
            ..Default::default()
        };
        let start = Instant::now();
        for index in 0..CAPACITY + 10 {
            meter.next_tag = (index + 1) as u32;
            meter.observe(
                RenderOutcome::Presented,
                start + Duration::from_millis(index as u64 * 5),
            );
        }
        for index in (0..CAPACITY).rev() {
            let tag = meter.samples[index].tag;
            LivePacing::accept(&mut meter.samples, tag, 20. + index as f64 / 120.);
        }
        meter
    }

    #[test]
    fn physical_clock_is_independent_of_submission_and_accepts_reordered_callbacks() {
        let mut meter = session();
        assert_eq!(meter.samples.len(), CAPACITY);
        let snap = meter.summary(true);
        assert_eq!(snap.intervals, 120);
        assert_eq!(snap.display_fps_x10, Some(1200));
        assert_eq!(snap.display_p99_us, Some(8333));
        assert_eq!(snap.submitted_fps_x10, Some(2000));
        assert_eq!(snap.submission_p99_us, Some(5000));
        assert!(meter.summary(false).display_fps_x10.is_none());
        meter.stop();
        LivePacing::accept(&mut meter.samples, 4, 1.);
        assert_eq!(meter.snapshot(), PresentationSnapshot::default());
    }

    #[test]
    fn incomplete_or_invalid_display_feedback_cannot_claim_an_fps() {
        for stamp in [None, Some(0.), Some(f64::NAN), Some(-1.), Some(20.)] {
            let mut meter = session();
            meter.samples[60].display = stamp;
            let snap = meter.summary(true);
            assert!(snap.display_fps_x10.is_none() && snap.display_p99_us.is_none());
            assert!(snap.missing + snap.skipped + snap.invalid > 0);
            assert_eq!(snap.submitted_fps_x10, Some(2000));
        }
        let mut meter = session();
        let tag = meter.samples[0].tag;
        LivePacing::accept(&mut meter.samples, tag, 20.);
        assert_eq!(meter.summary(true).invalid, 1);
        meter.samples[0].display = None;
        assert_eq!(meter.summary(true).missing, 1);
    }

    #[test]
    fn skipped_attempts_are_charged_to_the_next_successful_interval() {
        let mut meter = session();
        let latest = meter.samples.back().unwrap().at;
        meter.observe(
            RenderOutcome::Reconfigured,
            latest + Duration::from_millis(1),
        );
        assert_eq!(meter.retries, 1);
        for index in 0..=IN_FLIGHT {
            meter.next_tag += 1;
            meter.observe(
                RenderOutcome::Presented,
                latest + Duration::from_millis(500 + index as u64 * 5),
            );
        }
        let snap = meter.snapshot();
        assert_eq!(snap.surface_retries, 1);
        assert!(snap.submitted_fps_x10.unwrap() < 1200);
    }
}
