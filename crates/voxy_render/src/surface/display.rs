//! Window presentation time is independent of GPU pass duration and CPU submission.
use super::SceneSurface;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::Receiver,
    },
    time::{Duration, Instant},
};

/// Optional, bounded stream in submission order. Callbacks may arrive out of
/// order or after the GPU has completed the last submitted command buffer.
#[derive(Debug)]
pub struct DisplayTimestamps {
    count: u32,
    events: Receiver<(u32, f64)>,
}

impl SceneSurface {
    /// Subscribe once before the first frame in a windowed measurement.
    /// Absence means the backend has no presentation evidence for this run.
    pub fn trace_display(&self, count: u32) -> Option<DisplayTimestamps> {
        DisplayTimestamps::subscribe(&self.surface, count)
    }
}

/// Optional presentation feedback for the interactive profiler. Tag zero
/// never installs a callback. Lost callbacks show up as missing frame tags.
#[derive(Debug)]
pub struct LiveDisplay {
    tag: Arc<AtomicU32>,
    events: Receiver<(u32, f64)>,
}

impl SceneSurface {
    /// Subscribe at most once per surface. This cannot replace benchmark tracing.
    #[cfg(target_os = "macos")]
    #[allow(unsafe_code)]
    pub fn live_display(&self) -> Option<LiveDisplay> {
        // SAFETY: only the tag and bounded sender escape the Metal backend guard.
        let surface = unsafe { self.surface.as_hal::<wgpu_hal::api::Metal>() }?;
        let tag = Arc::<AtomicU32>::default();
        let (send, events) = std::sync::mpsc::sync_channel(256);
        surface
            .observe_tagged_presentations(Arc::clone(&tag), send)
            .then_some(LiveDisplay { tag, events })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn live_display(&self) -> Option<LiveDisplay> {
        None
    }
}

impl LiveDisplay {
    /// Track the next submitted drawable, or disarm on zero.
    pub fn request(&self, tag: u32) {
        self.tag.store(tag, Ordering::Relaxed);
    }

    /// Drain ready feedback without waiting for the GPU or compositor.
    pub fn drain(&self) -> impl Iterator<Item = (u32, f64)> + '_ {
        self.events.try_iter()
    }
}

impl Drop for LiveDisplay {
    fn drop(&mut self) {
        self.request(0);
    }
}

impl DisplayTimestamps {
    /// Attach a single bounded trace to a window managed directly by wgpu.
    /// The capacity includes the anchor drawable before the first interval.
    #[cfg(target_os = "macos")]
    #[allow(unsafe_code)]
    pub fn subscribe(surface: &wgpu::Surface<'_>, count: u32) -> Option<Self> {
        // SAFETY: only borrow the Metal surface while installing a callback.
        // No native texture, surface or backend guard escapes this function.
        let surface = unsafe { surface.as_hal::<wgpu_hal::api::Metal>() }?;
        let events = surface.trace_presentations(count)?;
        Some(DisplayTimestamps { count, events })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn subscribe(_surface: &wgpu::Surface<'_>, _count: u32) -> Option<Self> {
        None
    }

    /// Convert a slice starting with the last warmup drawable into display
    /// intervals. A missing or skipped drawable invalidates the entire series.
    #[must_use]
    pub fn intervals_ms(times: &[Option<f64>]) -> Option<Vec<f64>> {
        if times.len() < 2 {
            return None;
        }
        times
            .windows(2)
            .map(|pair| {
                let (start, end) = (pair[0]?, pair[1]?);
                let ms = (end - start) * 1000.;
                (start > 0. && ms > 0. && ms.is_finite()).then_some(ms)
            })
            .collect()
    }

    /// Read the host seconds reported for each drawable. Missing callbacks stay
    /// `None`. A zero timestamp denotes an explicitly skipped drawable.
    pub fn read(self, timeout: Duration) -> Result<Vec<Option<f64>>, String> {
        let count = self.count;
        self.read_submitted(count, timeout)
    }

    /// For time-limited routes, read exactly the number of submitted frames.
    /// The caller must stop submitting before reading the trace.
    pub fn read_submitted(self, count: u32, timeout: Duration) -> Result<Vec<Option<f64>>, String> {
        if count > self.count {
            return Err("display trace capacity exceeded".into());
        }
        let start = Instant::now();
        let mut times = vec![None; count as usize];
        for _ in 0..count {
            let remaining = timeout.saturating_sub(start.elapsed());
            let Ok((i, time)) = self.events.recv_timeout(remaining) else {
                break;
            };
            let slot = times
                .get_mut(i as usize)
                .ok_or("unexpected drawable index")?;
            if !time.is_finite() || time < 0. || slot.replace(time).is_some() {
                return Err("invalid or duplicate presentation callback".into());
            }
        }
        Ok(times)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn received(values: &[(u32, f64)]) -> Result<Vec<Option<f64>>, String> {
        let (tx, events) = std::sync::mpsc::sync_channel(3);
        for &v in values {
            tx.send(v).unwrap();
        }
        DisplayTimestamps { count: 3, events }.read(Duration::ZERO)
    }

    #[test]
    fn timed_window_requires_the_entire_submitted_prefix() {
        let (tx, events) = std::sync::mpsc::channel();
        tx.send((1, 9.125)).unwrap();
        tx.send((0, 9.0)).unwrap();
        let trace = DisplayTimestamps { count: 10, events };
        assert_eq!(
            trace.read_submitted(2, Duration::ZERO).unwrap(),
            [Some(9.), Some(9.125)]
        );
        let (_, events) = std::sync::mpsc::channel();
        let trace = DisplayTimestamps { count: 10, events };
        assert!(trace.read_submitted(11, Duration::ZERO).is_err());
    }

    #[test]
    fn preserves_submission_order_gaps_and_skips() {
        assert_eq!(
            received(&[(2, 18.25), (0, 0.)]).unwrap(),
            [Some(0.), None, Some(18.25)]
        );
        assert_eq!(
            received(&[(2, 19.), (0, 17.), (1, 18.)]).unwrap(),
            [Some(17.), Some(18.), Some(19.)]
        );
    }

    #[test]
    fn display_intervals_require_an_anchor_and_every_drawable() {
        let intervals = DisplayTimestamps::intervals_ms;
        assert_eq!(intervals(&[]), None);
        assert_eq!(intervals(&[Some(3.)]), None);
        assert_eq!(
            intervals(&[Some(3.), Some(3.125), Some(3.5)]),
            Some(vec![125., 375.])
        );
        for invalid in [
            None,
            Some(0.),
            Some(2.),
            Some(3.),
            Some(f64::INFINITY),
            Some(f64::NAN),
        ] {
            assert_eq!(intervals(&[Some(3.), invalid, Some(3.5)]), None);
        }
    }

    #[test]
    fn malformed_presentation_data_cannot_qualify() {
        for invalid in [(0, 12.), (3, 13.), (1, f64::NAN), (1, -0.1)] {
            assert!(received(&[(0, 11.), invalid]).is_err());
        }
    }
}
