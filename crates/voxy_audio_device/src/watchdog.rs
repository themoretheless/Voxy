//! Non-blocking native-callback stall detection for the public output statistics.
use crate::OutputStats;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Pcm(OutputStats),
    Callbacks(u64),
}

/// Reports when the device callback counter has not advanced for `interval`.
/// This is a watchdog, not a real-time scheduling guarantee.
#[derive(Clone, Debug)]
pub struct CallbackWatchdog {
    interval: Duration,
    baseline: Option<(Progress, Instant)>,
}
impl Default for CallbackWatchdog {
    fn default() -> Self {
        Self::new(Duration::from_secs(1))
    }
}
impl CallbackWatchdog {
    #[must_use]
    pub fn new(interval: Duration) -> Self {
        Self {
            interval: interval.max(Duration::from_millis(1)),
            baseline: None,
        }
    }
    /// Returns `true` once per stall interval. A counter change, or a new device
    /// error, restarts the interval.
    pub fn poll(&mut self, stats: OutputStats, now: Instant) -> bool {
        self.observe(Progress::Pcm(stats), now)
    }

    /// Detect a stopped device even when deliberate pause/freeze suppresses
    /// PCM counters. Do not poll during a native hardware pause.
    pub fn poll_callbacks(&mut self, callbacks: u64, now: Instant) -> bool {
        self.observe(Progress::Callbacks(callbacks), now)
    }

    fn observe(&mut self, stats: Progress, now: Instant) -> bool {
        let Some((base, since)) = self.baseline else {
            self.baseline = Some((stats, now));
            return false;
        };
        if stats != base {
            self.baseline = Some((stats, now));
            return false;
        }
        if now.saturating_duration_since(since) < self.interval {
            return false;
        }
        self.baseline = Some((stats, now));
        true
    }
    pub fn reset(&mut self) {
        self.baseline = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intentional_pcm_silence_is_not_a_stall_if_callbacks_continue() {
        let now = Instant::now();
        let mut watchdog = CallbackWatchdog::default();
        assert!(!watchdog.poll_callbacks(0, now));
        assert!(!watchdog.poll_callbacks(1, now + Duration::from_secs(2)));
        assert!(watchdog.poll_callbacks(1, now + Duration::from_secs(3)));
        watchdog.reset();
        assert!(!watchdog.poll_callbacks(0, now + Duration::from_secs(4)));
    }

    #[test]
    fn watchdog_reports_exactly_one_stall_per_interval() {
        let start = Instant::now();
        let mut watchdog = CallbackWatchdog::new(Duration::from_millis(500));
        let stats = OutputStats {
            supplied: 10,
            missing: 0,
            errors: 0,
        };
        assert!(!watchdog.poll(stats, start));
        assert!(!watchdog.poll(stats, start + Duration::from_millis(499)));
        assert!(watchdog.poll(stats, start + Duration::from_millis(500)));
        assert!(!watchdog.poll(stats, start + Duration::from_millis(700)));
        assert!(watchdog.poll(stats, start + Duration::from_secs(1)));
        let progressed = OutputStats {
            supplied: 11,
            missing: 0,
            errors: 0,
        };
        assert!(!watchdog.poll(
            progressed,
            start + Duration::from_secs(1) + Duration::from_millis(100)
        ));
        watchdog.reset();
        assert!(!watchdog.poll(
            progressed,
            start + Duration::from_secs(1) + Duration::from_millis(200)
        ));
    }
}
