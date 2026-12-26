//! Pure-Rust procedural sound effect synthesis so games have crisp audio with zero binary blobs.

use std::f32::consts::TAU;
use v2_assets::AudioClip;

const SR: u32 = 44_100;

pub fn synth_dig() -> AudioClip {
    let len = (SR as f32 * 0.12) as usize;
    let mut seed = 0x1234_5678u32;
    let mut samples = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SR as f32;
        let env = (1.0 - i as f32 / len as f32).powf(2.4);
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = (seed as f32 / u32::MAX as f32) * 2.0 - 1.0;
        let thud = (TAU * (150.0 - t * 650.0).max(55.0) * t).sin();
        samples.push((thud * 0.65 + noise * 0.35) * env * 0.6);
    }
    AudioClip {
        sample_rate: SR,
        channels: 1,
        samples,
    }
}

pub fn synth_place() -> AudioClip {
    let len = (SR as f32 * 0.09) as usize;
    let mut samples = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SR as f32;
        let env = (1.0 - i as f32 / len as f32).powf(1.8);
        let freq = 220.0 + t * 1400.0;
        let tone = (TAU * freq * t).sin() + 0.3 * (TAU * freq * 2.0 * t).sin();
        samples.push(tone * env * 0.42);
    }
    AudioClip {
        sample_rate: SR,
        channels: 1,
        samples,
    }
}

pub fn synth_jump() -> AudioClip {
    let len = (SR as f32 * 0.16) as usize;
    let mut samples = Vec::with_capacity(len);
    let mut phase = 0.0f32;
    for i in 0..len {
        let frac = i as f32 / len as f32;
        let freq = 180.0 + frac * 340.0;
        phase += TAU * freq / SR as f32;
        let env = (1.0 - frac).powf(1.5) * (frac * 18.0).min(1.0);
        samples.push(phase.sin() * env * 0.45);
    }
    AudioClip {
        sample_rate: SR,
        channels: 1,
        samples,
    }
}

pub fn synth_chime() -> AudioClip {
    let len = (SR as f32 * 0.9) as usize;
    let mut samples = Vec::with_capacity(len);
    for i in 0..len {
        let t = i as f32 / SR as f32;
        let env = (-t * 3.8).exp() * (t * 80.0).min(1.0);
        let s = (TAU * 523.25 * t).sin() * 0.5
            + (TAU * 659.25 * t).sin() * 0.35
            + (TAU * 783.99 * t).sin() * 0.25;
        samples.push(s * env * 0.35);
    }
    AudioClip {
        sample_rate: SR,
        channels: 1,
        samples,
    }
}
