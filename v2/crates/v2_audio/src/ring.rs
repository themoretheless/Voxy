//! Queue between the thread that mixes and the callback of the device. Neither waits for the other.

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

/// Stereo samples. One thread pushes and one pulls.
#[derive(Debug)]
pub(crate) struct Ring {
    samples: Vec<AtomicU32>,
    /// How many samples have gone in and come out so far.
    pushed: AtomicUsize,
    pulled: AtomicUsize,
    /// The most frames that the device has asked for at once.
    largest: AtomicUsize,
    /// How often it has asked.
    pub calls: AtomicUsize,
    /// Frames that were not there in time.
    pub missing: AtomicU64,
}

impl Ring {
    /// `frames` has to be a power of two.
    pub fn new(frames: usize) -> Self {
        Self {
            samples: (0..2 * frames).map(|_| AtomicU32::new(0)).collect(),
            pushed: AtomicUsize::new(0),
            pulled: AtomicUsize::new(0),
            largest: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
            missing: AtomicU64::new(0),
        }
    }

    /// Frames that wait to be played.
    pub fn frames(&self) -> usize {
        let pulled = self.pulled.load(Ordering::Acquire);
        self.pushed.load(Ordering::Acquire).wrapping_sub(pulled) / 2
    }

    /// How many frames should wait: `least`, or two calls of the device if they are longer.
    pub fn level(&self, least: usize) -> usize {
        let calls = 2 * self.largest.load(Ordering::Relaxed);
        least.max(calls).min(self.samples.len() / 4)
    }

    /// `false` when there is no room.
    pub fn push(&self, stereo: &[f32]) -> bool {
        if 2 * self.frames() + stereo.len() > self.samples.len() {
            return false;
        }
        let at = self.pushed.load(Ordering::Relaxed);
        for (i, x) in stereo.iter().enumerate() {
            let slot = at.wrapping_add(i) & (self.samples.len() - 1);
            self.samples[slot].store(x.to_bits(), Ordering::Relaxed);
        }
        self.pushed
            .store(at.wrapping_add(stereo.len()), Ordering::Release);
        true
    }

    /// Fills the first two of `channels`, or mixes both for a device with one. What is missing is
    /// silence.
    pub fn pull(&self, out: &mut [f32], channels: usize) {
        let frames = out.len() / channels.max(1);
        self.largest.fetch_max(frames, Ordering::Relaxed);
        self.calls.fetch_add(1, Ordering::Relaxed);
        out.fill(0.0);
        let ready = self.frames().min(frames);
        let at = self.pulled.load(Ordering::Relaxed);
        for (i, frame) in out
            .chunks_exact_mut(channels.max(1))
            .take(ready)
            .enumerate()
        {
            let [l, r] = [0, 1].map(|c| {
                let slot = at.wrapping_add(2 * i + c) & (self.samples.len() - 1);
                f32::from_bits(self.samples[slot].load(Ordering::Relaxed))
            });
            match frame {
                [mono] => *mono = 0.5 * (l + r),
                [left, right, ..] => (*left, *right) = (l, r),
                [] => {}
            }
        }
        self.pulled
            .store(at.wrapping_add(2 * ready), Ordering::Release);
        self.missing
            .fetch_add((frames - ready) as u64, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_never_repeats_or_skips() {
        const TOTAL: usize = 400_000;
        let ring = Ring::new(1 << 10);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut next = 1.0;
                while next < TOTAL as f32 {
                    let mut piece = [0.0; 64];
                    for frame in piece.chunks_exact_mut(2) {
                        (frame[0], frame[1]) = (next, -next);
                        next += 1.0;
                    }
                    while !ring.push(&piece) {
                        std::thread::yield_now();
                    }
                }
            });
            let (mut last, mut size, mut missed) = (0.0, 7, 0);
            while last < (TOTAL - 1) as f32 {
                size = (size * 5 + 3) % 97 + 1;
                let mut out = vec![9.0; size * 3];
                ring.pull(&mut out, 3);
                for frame in out.chunks_exact(3) {
                    assert_eq!(frame[2], 0.0);
                    if frame[0] == 0.0 {
                        missed += 1;
                        continue;
                    }
                    assert_eq!((frame[0], frame[1]), (last + 1.0, -last - 1.0));
                    last += 1.0;
                }
            }
            assert_eq!(ring.missing.load(Ordering::Relaxed), missed);
        });
    }

    #[test]
    fn ring_serves_every_kind_of_device() {
        let ring = Ring::new(1 << 12);
        assert!(ring.push(&[0.5, 0.25, 1.0, -1.0]));
        let mut mono = [9.0; 3];
        ring.pull(&mut mono, 1);
        assert_eq!(mono, [0.375, 0.0, 0.0]);
        assert_eq!(ring.missing.load(Ordering::Relaxed), 1);
        // A device that asks for much at once needs more to be ready.
        assert_eq!(ring.level(100), 100);
        ring.pull(&mut [0.0; 1_200], 2);
        assert_eq!(ring.level(100), 1_200);
        assert!(!ring.push(&vec![0.0; 1 << 14]), "too much");
        assert_eq!(ring.frames(), 0);
    }
}
