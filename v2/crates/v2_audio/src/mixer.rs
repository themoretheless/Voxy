use crate::{AudioBus, AudioListener, AudioSource, PlaySoundEvent, synth};
use std::collections::HashMap;
use std::sync::Arc;
use v2_assets::AudioClip;
use v2_ecs::{Entity, TransformComponent, World};
use v2_math::{DVec3, Quat, Vec3};

const MAX_VOICES: usize = 64;

type ClipSynth = fn() -> AudioClip;
const BUILTIN_CLIPS: &[(&str, ClipSynth)] = &[
    ("dig", synth::synth_dig),
    ("place", synth::synth_place),
    ("jump", synth::synth_jump),
    ("chime", synth::synth_chime),
];

/// Procedural clips that exist without any asset file.
pub fn is_builtin_clip(name: &str) -> bool {
    BUILTIN_CLIPS.iter().any(|(n, _)| *n == name)
}

#[derive(Clone, Debug)]
struct Voice {
    clip: Arc<AudioClip>,
    source_entity: Option<Entity>,
    pos_frames: f64,
    gain: f32,
    pitch: f32,
    looping: bool,
    position: Option<DVec3>,
    max_distance: f32,
    bus: AudioBus,
}

/// Safe polyphonic stereo mixer with linear resampling, 3D panning/rolloff, and bus gains.
#[derive(Debug)]
pub struct AudioMixer {
    pub output_rate: u32,
    pub master_gain: f32,
    pub bus_gains: [f32; 3], // Sfx, Music, Ambience
    pub listener_pos: DVec3,
    pub listener_rot: Quat,
    clips: HashMap<String, Arc<AudioClip>>,
    voices: Vec<Voice>,
    /// Sources whose sound came to its end since the last sync.
    finished: Vec<Entity>,
}

impl AudioMixer {
    pub fn new(output_rate: u32) -> Self {
        let mut mixer = Self {
            output_rate: output_rate.max(8_000),
            master_gain: 0.85,
            bus_gains: [1.0, 0.7, 0.6],
            listener_pos: DVec3::ZERO,
            listener_rot: Quat::IDENTITY,
            clips: HashMap::new(),
            voices: Vec::new(),
            finished: Vec::new(),
        };
        mixer.preload_builtin_sfx();
        mixer
    }

    pub fn preload_builtin_sfx(&mut self) {
        for (name, synth) in BUILTIN_CLIPS {
            self.register_clip(*name, synth());
        }
    }

    pub fn register_clip(&mut self, name: impl Into<String>, clip: impl Into<Arc<AudioClip>>) {
        self.clips.insert(name.into(), clip.into());
    }

    pub fn has_clip(&self, name: &str) -> bool {
        self.clips.contains_key(name)
    }

    pub fn set_bus_gain(&mut self, bus: AudioBus, gain: f32) {
        self.bus_gains[bus_idx(bus)] = gain.clamp(0.0, 2.0);
    }

    pub fn set_listener(&mut self, pos: DVec3, rot: Quat) {
        self.listener_pos = pos;
        self.listener_rot = rot.normalize();
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.len()
    }

    pub fn play_one_shot(
        &mut self,
        clip_name: &str,
        gain: f32,
        pitch: f32,
        position: Option<DVec3>,
        bus: AudioBus,
    ) {
        let Some(clip) = self.clips.get(clip_name).cloned() else {
            return;
        };
        if self.voices.len() >= MAX_VOICES {
            // The oldest passing sound makes room, not the music.
            let oldest = self.voices.iter().position(|v| v.source_entity.is_none());
            let Some(oldest) = oldest else { return };
            self.voices.remove(oldest);
        }
        self.voices.push(Voice {
            clip,
            source_entity: None,
            pos_frames: 0.0,
            gain: gain.clamp(0.0, 2.0),
            pitch: pitch.clamp(0.25, 4.0),
            looping: false,
            position,
            max_distance: 28.0,
            bus,
        });
    }

    pub fn render_stereo(&mut self, out_interleaved: &mut [f32]) {
        out_interleaved.fill(0.0);
        let frames = out_interleaved.len() / 2;
        let out_rate = self.output_rate as f64;
        let right_axis = self.listener_rot.rotate_vec3(Vec3::X);

        let mut keep = Vec::with_capacity(self.voices.len());
        for mut voice in self.voices.drain(..) {
            let frames_in_clip = voice.clip.frame_count();
            if frames_in_clip == 0 {
                continue;
            }
            let (pan_l, pan_r) = match voice.position {
                Some(p) => {
                    let delta = (p - self.listener_pos).as_vec3();
                    let dist = delta.length();
                    let atten = if dist >= voice.max_distance {
                        0.0
                    } else {
                        1.0 / (1.0 + (dist / 4.0).powi(2))
                    };
                    let pan = if dist > 1e-4 {
                        delta.normalize().dot(right_axis).clamp(-1.0, 1.0)
                    } else {
                        0.0
                    };
                    let angle = (pan + 1.0) * 0.25 * std::f32::consts::PI;
                    (angle.cos() * atten, angle.sin() * atten)
                }
                None => (
                    std::f32::consts::FRAC_1_SQRT_2,
                    std::f32::consts::FRAC_1_SQRT_2,
                ),
            };
            let base_gain = voice.gain * self.bus_gains[bus_idx(voice.bus)] * self.master_gain;
            let step = (voice.clip.sample_rate as f64 / out_rate) * voice.pitch as f64;
            let ch = voice.clip.channels as usize;

            let mut alive = true;
            for f in 0..frames {
                if voice.pos_frames >= frames_in_clip as f64 {
                    if voice.looping {
                        voice.pos_frames %= frames_in_clip as f64;
                    } else {
                        alive = false;
                        break;
                    }
                }
                let i0 = voice.pos_frames as usize;
                let i1 = (i0 + 1).min(frames_in_clip - 1);
                let frac = (voice.pos_frames - i0 as f64) as f32;

                let (sl, sr) = if ch == 1 {
                    let s = voice.clip.samples[i0] * (1.0 - frac) + voice.clip.samples[i1] * frac;
                    (s, s)
                } else {
                    let l = voice.clip.samples[i0 * ch] * (1.0 - frac)
                        + voice.clip.samples[i1 * ch] * frac;
                    let r = voice.clip.samples[i0 * ch + 1] * (1.0 - frac)
                        + voice.clip.samples[i1 * ch + 1] * frac;
                    (l, r)
                };

                out_interleaved[f * 2] += sl * base_gain * pan_l;
                out_interleaved[f * 2 + 1] += sr * base_gain * pan_r;
                voice.pos_frames += step;
            }

            if alive {
                keep.push(voice);
            } else {
                self.finished.extend(voice.source_entity);
            }
        }
        self.voices = keep;

        // Soft limiter to prevent harsh clipping.
        for s in out_interleaved.iter_mut() {
            *s = s.tanh();
        }
    }
}

fn bus_idx(bus: AudioBus) -> usize {
    match bus {
        AudioBus::Sfx => 0,
        AudioBus::Music => 1,
        AudioBus::Ambience => 2,
    }
}

/// Syncs listener pose, active `AudioSource` emitters, and drains one-shot `PlaySoundEvent`s.
pub fn sync_audio_world(world: &mut World, mixer: &mut AudioMixer) {
    for (entity, listener) in world.iter::<AudioListener>() {
        if listener.active
            && let Some(tr) = world.get::<TransformComponent>(entity)
        {
            mixer.master_gain = listener.master_gain;
            mixer.set_listener(tr.position, tr.rotation);
            break;
        }
    }

    // Drain transient one-shot sound events.
    let events: Vec<(Entity, PlaySoundEvent)> = world
        .iter::<PlaySoundEvent>()
        .map(|(e, ev)| (e, ev.clone()))
        .collect();
    for (e, ev) in events {
        mixer.play_one_shot(&ev.clip, ev.gain, ev.pitch, ev.position, ev.bus);
        world.remove::<PlaySoundEvent>(e);
        if ev.carrier {
            let _ = world.despawn(e);
        }
    }

    for entity in std::mem::take(&mut mixer.finished) {
        if let Some(src) = world.get_mut::<AudioSource>(entity) {
            src.playing &= src.looping;
        }
    }
    let is_heard = |v: &Voice| v.source_entity.is_none_or(|e| world.has::<AudioSource>(e));
    mixer.voices.retain(is_heard);

    // Sync looping/active AudioSource components.
    for (entity, src) in world.iter::<AudioSource>() {
        let pos = src
            .spatial
            .then(|| world.get::<TransformComponent>(entity).map(|t| t.position))
            .flatten();
        let existing_idx = mixer
            .voices
            .iter()
            .position(|v| v.source_entity == Some(entity));
        match (src.playing, existing_idx) {
            (true, Some(i)) => {
                if let Some(clip) = mixer.clips.get(&src.clip)
                    && !Arc::ptr_eq(clip, &mixer.voices[i].clip)
                {
                    mixer.voices[i].clip = clip.clone();
                    mixer.voices[i].pos_frames = 0.0;
                }
                mixer.voices[i].gain = src.gain;
                mixer.voices[i].pitch = src.pitch;
                mixer.voices[i].position = pos;
                mixer.voices[i].max_distance = src.max_distance;
                mixer.voices[i].looping = src.looping;
            }
            (true, None) => {
                if let Some(clip) = mixer.clips.get(&src.clip).cloned()
                    && mixer.voices.len() < MAX_VOICES
                {
                    mixer.voices.push(Voice {
                        clip,
                        source_entity: Some(entity),
                        pos_frames: 0.0,
                        gain: src.gain,
                        pitch: src.pitch,
                        looping: src.looping,
                        position: pos,
                        max_distance: src.max_distance,
                        bus: AudioBus::Ambience,
                    });
                }
            }
            (false, Some(i)) => {
                mixer.voices.remove(i);
            }
            (false, None) => {}
        }
    }
}
