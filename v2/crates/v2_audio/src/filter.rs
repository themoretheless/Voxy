//! Small filters that voices are made of.

use std::f32::consts::{PI, SQRT_2, TAU};

/// Filters stay below this part of the sample rate, half of which is the limit.
const HIGHEST: f32 = 0.45;

/// Share of the way that a one-pole low-pass goes to each new sample.
pub(crate) fn one_pole(cutoff: f32, rate: f32) -> f32 {
    1.0 - (-TAU * (cutoff / rate).min(HIGHEST)).exp()
}

/// Second-order filter for up to two channels. It does not click when its cutoff moves.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Filter {
    slope: f32,
    width: f32,
    memory: [[f32; 2]; 2],
    is_cold: [bool; 2],
}

impl Filter {
    fn set(&mut self, cutoff: f32, width: f32, rate: f32) {
        self.slope = (PI * (cutoff / rate).min(HIGHEST)).tan();
        self.width = width;
    }

    /// Butterworth.
    pub fn set_low_pass(&mut self, cutoff: f32, rate: f32) {
        self.set(cutoff, SQRT_2, rate);
    }

    pub fn set_notch(&mut self, center: f32, q: f32, rate: f32) {
        self.set(center, 1.0 / q, rate);
    }

    pub fn clear(&mut self) {
        self.memory = [[0.0; 2]; 2];
        self.is_cold = [false; 2];
    }

    /// Starts in the middle of a sound, as if it had been there all the time.
    pub fn prime(&mut self) {
        self.is_cold = [true; 2];
    }

    /// Replaces each sample by what `pick` makes of it, the low-pass and the notch.
    pub fn run(
        &mut self,
        channel: usize,
        block: &mut [f32],
        mut pick: impl FnMut(f32, f32, f32) -> f32,
    ) {
        if std::mem::take(&mut self.is_cold[channel]) {
            self.memory[channel] = [0.0, block[0]];
        }
        let (g, k) = (self.slope, self.width);
        let a = 1.0 / (1.0 + g * (g + k));
        let [mut band, mut low] = self.memory[channel];
        for x in block {
            let v = *x - low;
            let mid = a * (band + g * v);
            let out = low + g * mid;
            (band, low) = (2.0 * mid - band, 2.0 * out - low);
            *x = pick(*x, out, *x - k * mid);
        }
        self.memory[channel] = [band, low];
    }
}
