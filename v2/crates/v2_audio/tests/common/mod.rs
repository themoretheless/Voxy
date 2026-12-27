#![allow(dead_code)]
use std::f32::consts::TAU;
use v2_assets::AudioClip;
use v2_audio::{AudioListener, AudioMixer, AudioSource, sync_audio_world};
use v2_ecs::{Entity, TransformComponent, World};
use v2_math::{DVec3, Quat};

pub const RATE: u32 = 48_000;

pub fn mono(samples: Vec<f32>) -> AudioClip {
    AudioClip {
        sample_rate: RATE,
        channels: 1,
        samples,
    }
}

/// Quiet enough for the limiter to leave it alone, and a whole number of waves long.
pub fn tone(hertz: f32) -> AudioClip {
    let wave = |i| (i as f32 * hertz * TAU / RATE as f32).sin() * 0.02;
    mono((0..RATE).map(wave).collect())
}

/// A listener at the origin that looks along -Z, and sources around it.
pub struct Stage {
    pub world: World,
    pub mixer: AudioMixer,
    pub listener: Entity,
}

impl Stage {
    pub fn new() -> Self {
        let mut world = World::new();
        let listener = world.spawn();
        world.insert(listener, TransformComponent::default());
        let ears = AudioListener {
            master_gain: 1.0,
            ..AudioListener::default()
        };
        world.insert(listener, ears);
        let mut mixer = AudioMixer::new(RATE);
        mixer.bus_gains = [1.0; 3];
        Self {
            world,
            mixer,
            listener,
        }
    }

    pub fn ears(&mut self) -> &mut AudioListener {
        self.world.get_mut(self.listener).unwrap()
    }

    pub fn put(&mut self, e: Entity, at: DVec3) {
        if let Some(tr) = self.world.get_mut::<TransformComponent>(e) {
            tr.position = at;
        } else {
            self.world.insert(e, TransformComponent::from_position(at));
        }
    }

    pub fn turn(&mut self, yaw: f32) {
        let tr = self.world.get_mut::<TransformComponent>(self.listener);
        tr.unwrap().rotation = Quat::from_euler_yxz(yaw, 0.0, 0.0);
    }

    pub fn source(&mut self, clip: &str, at: DVec3) -> Entity {
        let e = self.world.spawn();
        self.put(e, at);
        let source = AudioSource {
            clip: clip.into(),
            gain: 1.0,
            looping: true,
            playing: true,
            max_distance: 200.0,
            ..AudioSource::default()
        };
        self.world.insert(e, source);
        e
    }

    pub fn set(&mut self, e: Entity, change: impl FnOnce(&mut AudioSource)) {
        change(self.world.get_mut::<AudioSource>(e).unwrap());
    }

    pub fn is_playing(&self, e: Entity) -> bool {
        self.world.get::<AudioSource>(e).unwrap().playing
    }

    pub fn sync(&mut self) {
        sync_audio_world(&mut self.world, &mut self.mixer);
    }

    /// Both ears during the next frames, with one sync before them.
    pub fn hear(&mut self, frames: usize) -> [Vec<f32>; 2] {
        self.sync();
        let mut out = vec![0.0; 2 * frames];
        self.mixer.render_stereo(&mut out);
        [0, 1].map(|e| out[e..].iter().step_by(2).copied().collect())
    }
}

pub fn power(samples: &[f32]) -> f32 {
    let sum: f64 = samples.iter().map(|&x| x as f64 * x as f64).sum();
    (sum / samples.len() as f64).sqrt() as f32
}

pub fn decibels(ratio: f32) -> f32 {
    20.0 * ratio.log10()
}
