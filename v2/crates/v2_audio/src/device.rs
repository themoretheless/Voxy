use crate::ring::Ring;
use crate::{AudioMixer, BLOCK};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{JoinHandle, park_timeout, spawn};
use std::time::{Duration, Instant};

/// Frames that are mixed at once, and that the ring can hold.
const PIECE: usize = 4 * BLOCK;
const RING: usize = 1 << 14;
/// Seconds of sound that wait for the device.
const AHEAD: f32 = 0.025;
/// A device that asks for nothing for so long is gone.
const DEAF: Duration = Duration::from_secs(1);
const REOPEN: Duration = Duration::from_millis(500);

#[derive(Debug, Default)]
struct Shared {
    stop: AtomicBool,
    is_paused: AtomicBool,
    missing: AtomicU64,
}

/// Audio engine wrapping `AudioMixer` + optional live `cpal` output stream.
/// Stays completely silent and safe in headless tests or when no output device exists.
///
/// One thread mixes a little ahead and also opens the device again when it is lost, another one
/// reads long sounds. The callback of the device only copies.
pub struct AudioEngine {
    pub mixer: Arc<Mutex<AudioMixer>>,
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
}

impl std::fmt::Debug for AudioEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioEngine")
            .field("output_active", &self.is_live())
            .finish()
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new_headless()
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        for thread in self.threads.drain(..) {
            thread.thread().unpark();
            let _ = thread.join();
        }
    }
}

impl AudioEngine {
    pub fn new_headless() -> Self {
        Self {
            mixer: Arc::new(Mutex::new(AudioMixer::new(44_100))),
            shared: Arc::default(),
            threads: Vec::new(),
        }
    }

    pub fn is_live(&self) -> bool {
        !self.threads.is_empty()
    }

    /// Starts to play. Without a device it tells so, and goes on when there is one.
    pub fn try_start_output(&mut self) -> Result<(), String> {
        if self.is_live() {
            return Ok(());
        }
        let feeds = {
            let mut mixer = self.mixer.lock().unwrap_or_else(PoisonError::into_inner);
            mixer.is_live = true;
            mixer.feeds.clone()
        };
        let (mixer, shared) = (self.mixer.clone(), self.shared.clone());
        let (tell, told) = channel();
        self.threads
            .push(spawn(move || serve(&mixer, &shared, &tell)));
        let shared = self.shared.clone();
        self.threads.push(spawn(move || feeds.serve(&shared.stop)));
        told.recv().unwrap_or_else(|e| Err(e.to_string()))
    }

    /// Holds all sounds where they are.
    pub fn set_paused(&self, is_paused: bool) {
        self.shared.is_paused.store(is_paused, Ordering::Release);
    }

    /// Frames that the device had to do without since the start.
    pub fn missing_frames(&self) -> u64 {
        self.shared.missing.load(Ordering::Relaxed)
    }
}

/// Plays on one device after the other.
fn serve(mixer: &Mutex<AudioMixer>, shared: &Shared, tell: &Sender<Result<(), String>>) {
    while !shared.stop.load(Ordering::Acquire) {
        match Output::open() {
            Ok(output) => {
                let _ = tell.send(Ok(()));
                output.play(mixer, shared);
            }
            Err(e) => {
                let _ = tell.send(Err(e));
            }
        }
        if !shared.stop.load(Ordering::Acquire) {
            park_timeout(REOPEN);
        }
    }
}

struct Output {
    ring: Arc<Ring>,
    is_lost: Arc<AtomicBool>,
    rate: u32,
    _stream: cpal::Stream,
}

impl Output {
    fn open() -> Result<Self, String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| "no default audio output device".to_string())?;
        let config = device
            .default_output_config()
            .map_err(|e| format!("failed to query audio config: {e}"))?;
        if config.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!(
                "unsupported audio sample format: {:?}",
                config.sample_format()
            ));
        }
        let channels = config.channels() as usize;
        let rate = config.sample_rate().0;
        let ring = Arc::new(Ring::new(RING));
        let is_lost = Arc::new(AtomicBool::new(false));
        let (source, lost) = (ring.clone(), is_lost.clone());
        let stream = device
            .build_output_stream(
                &config.into(),
                move |data: &mut [f32], _| source.pull(data, channels),
                move |_| lost.store(true, Ordering::Release),
                None,
            )
            .map_err(|e| format!("failed to build output stream: {e}"))?;
        stream
            .play()
            .map_err(|e| format!("failed to start audio stream: {e}"))?;
        Ok(Self {
            ring,
            is_lost,
            rate,
            _stream: stream,
        })
    }

    /// Returns when the device is lost or nobody wants to hear anything any more.
    fn play(&self, mixer: &Mutex<AudioMixer>, shared: &Shared) {
        let lock = || mixer.lock().unwrap_or_else(PoisonError::into_inner);
        lock().set_output_rate(self.rate);
        let least = (AHEAD * self.rate as f32) as usize;
        let (mut calls, mut heard_of) = (0, Instant::now());
        let missing_before = shared.missing.load(Ordering::Relaxed);
        let mut volume = 0.0f32;
        while !shared.stop.load(Ordering::Acquire) && !self.is_lost.load(Ordering::Acquire) {
            while self.ring.frames() < self.ring.level(least) {
                let mut piece = [0.0; 2 * PIECE];
                volume = next_piece(&mut piece, shared, volume, |out| lock().render_stereo(out));
                self.ring.push(&piece);
            }
            let now = self.ring.calls.load(Ordering::Relaxed);
            let missing = self.ring.missing.load(Ordering::Relaxed);
            shared
                .missing
                .store(missing_before + missing, Ordering::Relaxed);
            if now != calls {
                (calls, heard_of) = (now, Instant::now());
            } else if heard_of.elapsed() > DEAF {
                return;
            }
            park_timeout(Duration::from_millis(3));
        }
    }
}

/// Mixes the next piece, unless the game is paused. It fades out before a pause and in after it.
/// Returns the volume at the end.
fn next_piece(
    piece: &mut [f32],
    shared: &Shared,
    volume: f32,
    render: impl FnOnce(&mut [f32]),
) -> f32 {
    let goal = !shared.is_paused.load(Ordering::Acquire) as u8 as f32;
    if volume == 0.0 && goal == 0.0 {
        return 0.0;
    }
    render(piece);
    let step = (goal - volume) / (piece.len() / 2) as f32;
    if step != 0.0 {
        for (i, frame) in piece.chunks_exact_mut(2).enumerate() {
            frame
                .iter_mut()
                .for_each(|x| *x *= volume + step * (i + 1) as f32);
        }
    }
    goal
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_fades_and_holds_the_sound() {
        let shared = Shared::default();
        let mut mixed = 0;
        let mut next = |volume| {
            let mut piece = [1.0; 2 * PIECE];
            let volume = next_piece(&mut piece, &shared, volume, |_| mixed += 1);
            (piece[0], piece[2 * PIECE - 1], volume, mixed)
        };
        let step = 1.0 / PIECE as f32;
        assert_eq!(next(0.0), (step, 1.0, 1.0, 1));
        assert_eq!(next(1.0), (1.0, 1.0, 1.0, 2));
        shared.is_paused.store(true, Ordering::Release);
        assert_eq!(next(1.0), (1.0 - step, 0.0, 0.0, 3));
        let (_, _, volume, mixed) = next(0.0);
        assert_eq!((volume, mixed), (0.0, 3), "nothing goes on");
    }
}
