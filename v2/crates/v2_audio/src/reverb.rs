//! One room for the whole mix: four combs and two all-passes per ear (Schroeder).

use crate::voice::Ramp;
use crate::{BLOCK, bounded};

/// Lengths at 44.1 kHz.
const COMBS: [usize; 4] = [893, 950, 1022, 1085];
const ALL_PASSES: [usize; 2] = [445, 353];
/// What the right ear gets more, so that the ears differ.
const SPREAD: usize = 23;
const MAX_PRE_DELAY: f32 = 0.25;
/// Values that cannot be heard slow some processors down a lot.
const SILENCE: f32 = 1e-15;

/// How a room sounds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// Seconds until the echo has lost 60 dB.
    pub rt60: f32,
    pub wet: f32,
    /// How much faster high tones die away, from 0 to 1.
    pub damping: f32,
    pub pre_delay: f32,
}

#[derive(Clone, Debug)]
struct Line {
    buffer: Vec<f32>,
    at: usize,
    feedback: f32,
    /// Memory of the low-pass in the loop.
    low: f32,
}

impl Line {
    fn new(length: usize, rate: u32) -> Self {
        let length = (length as f64 * rate as f64 / 44_100.0).round() as usize;
        Self {
            buffer: vec![0.0; length.max(1)],
            at: 0,
            feedback: 0.5,
            low: 0.0,
        }
    }

    /// Takes the oldest sample out, after it has gone into the new one.
    fn turn(&mut self, input: f32, damping: f32) -> f32 {
        let old = self.buffer[self.at];
        self.low = old + (self.low - old) * damping;
        let new = input + self.low * self.feedback;
        self.buffer[self.at] = if new.abs() < SILENCE { 0.0 } else { new };
        self.at += 1;
        if self.at == self.buffer.len() {
            self.at = 0;
        }
        old
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.low = 0.0;
    }
}

#[derive(Clone, Debug)]
struct Ear {
    combs: [Line; 4],
    all_passes: [Line; 2],
    /// The last quarter of a second of the input.
    before: Vec<f32>,
}

/// All memory is taken when it is made.
#[derive(Clone, Debug)]
pub(crate) struct Reverb {
    rate: u32,
    room: Room,
    ears: [Ear; 2],
    wet: Ramp,
    /// Pre-delay in samples: the one that fades out and the one that fades in.
    delays: [usize; 2],
    at: usize,
    is_clear: bool,
}

impl Reverb {
    pub fn new(rate: u32) -> Self {
        let ear = |spread| Ear {
            combs: COMBS.map(|n| Line::new(n + spread, rate)),
            all_passes: ALL_PASSES.map(|n| Line::new(n + spread, rate)),
            before: vec![0.0; ((MAX_PRE_DELAY * rate as f32) as usize + 2).next_power_of_two()],
        };
        let room = Room {
            rt60: 1.0,
            wet: 0.0,
            damping: 0.0,
            pre_delay: 0.0,
        };
        Self {
            rate,
            room,
            ears: [ear(0), ear(SPREAD)],
            wet: Ramp::default(),
            delays: [0; 2],
            at: 0,
            is_clear: true,
        }
    }

    /// Whether anything of the input can be heard in this block.
    pub fn is_on(&self) -> bool {
        !self.is_clear
    }

    /// Starts a block of `BLOCK` samples. The echo of the room before goes on in the new one.
    pub fn begin(&mut self, room: Option<Room>) {
        let wet = room.map_or(0.0, |r| r.wet);
        self.wet.begin(wet);
        self.delays[0] = self.delays[1];
        if wet == 0.0 {
            if self.wet.is_zero() && !self.is_clear {
                for ear in &mut self.ears {
                    ear.combs.iter_mut().for_each(Line::clear);
                    ear.all_passes.iter_mut().for_each(Line::clear);
                    ear.before.fill(0.0);
                }
                self.is_clear = true;
            }
            return;
        }
        let Some(room) = room else { return };
        if self.is_clear || room != self.room {
            for comb in self.ears.iter_mut().flat_map(|e| &mut e.combs) {
                let seconds = comb.buffer.len() as f64 / self.rate as f64;
                let feedback = 10f64.powf(-3.0 * seconds / room.rt60.max(0.01) as f64);
                comb.feedback = feedback.min(0.9999) as f32;
            }
            let delay = room.pre_delay.clamp(0.0, MAX_PRE_DELAY) * self.rate as f32;
            self.delays[1] = delay.round() as usize;
            if self.is_clear {
                self.delays[0] = self.delays[1];
            }
            self.room = room;
            self.is_clear = false;
        }
    }

    /// Adds the echo of `input` to `out`, from sample `phase` of the block on.
    pub fn run(
        &mut self,
        input: &[[f32; BLOCK]; 2],
        out: &mut [[f32; BLOCK]; 2],
        phase: usize,
        n: usize,
    ) {
        let damping = 0.8 * self.room.damping;
        let mask = self.ears[0].before.len() - 1;
        for (e, ear) in self.ears.iter_mut().enumerate() {
            let mut echo = [0.0; BLOCK];
            for (i, echo) in echo[..n].iter_mut().enumerate() {
                let at = self.at + i;
                ear.before[at & mask] = bounded(input[e][i], -1.0, 1.0);
                let then = |delay: usize| ear.before[at.wrapping_sub(delay) & mask];
                *echo = then(self.delays[1]);
                if self.delays[0] != self.delays[1] {
                    let new = (phase + i + 1) as f32 / BLOCK as f32;
                    *echo = *echo * new + then(self.delays[0]) * (1.0 - new);
                }
            }
            let mut sum = [0.0; BLOCK];
            for comb in &mut ear.combs {
                for (sum, x) in sum[..n].iter_mut().zip(&echo) {
                    *sum += comb.turn(*x, damping);
                }
            }
            let mut wet = self.wet;
            for (x, out) in sum[..n].iter().zip(&mut out[e]) {
                let mut x = x * 0.25;
                for pass in &mut ear.all_passes {
                    x = pass.turn(x, 0.0) - x;
                }
                *out += x * wet.step();
            }
            if e == 1 {
                self.wet = wet;
            }
        }
        self.at = (self.at + n) & mask;
    }
}
