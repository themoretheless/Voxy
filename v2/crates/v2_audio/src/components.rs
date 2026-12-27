use crate::Room;
use v2_ecs::{Reflect, TypeRegistry};
use v2_math::Vec3;

#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
#[reflect(id = "audio.bus", category = "Audio", persist)]
pub enum AudioBus {
    #[default]
    Sfx,
    Music,
    Ambience,
}

/// How a sound gets quieter with the distance. All of them end at `max_distance`.
#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq)]
#[reflect(id = "audio.rolloff", category = "Audio", persist)]
pub enum Rolloff {
    /// Half at 4 m, whatever `min_distance` is.
    #[default]
    Natural,
    /// Evenly from `min_distance` to `max_distance`.
    Linear,
    /// `min_distance / distance`, like in open air.
    Inverse,
}

#[derive(Reflect, Clone, Debug, PartialEq)]
#[reflect(
    id = "audio.source",
    category = "Audio",
    persist,
    validate = Self::validate,
    doc = "Audio emitter attached to an entity"
)]
pub struct AudioSource {
    #[reflect(doc = "Logical clip name (e.g. chime, dig, place, jump)")]
    pub clip: String,
    #[reflect(range = 0.0..=2.0, speed = 0.05)]
    pub gain: f32,
    #[reflect(range = 0.25..=4.0, speed = 0.05)]
    pub pitch: f32,
    pub looping: bool,
    pub spatial: bool,
    #[reflect(range = 1.0..=200.0, speed = 1.0)]
    pub max_distance: f32,
    pub playing: bool,
    pub bus: AudioBus,
    pub rolloff: Rolloff,
    #[reflect(range = 0.0..=200.0, speed = 0.1, doc = "Full loudness up to here")]
    pub min_distance: f32,
    #[reflect(range = 0.0..=1.0, speed = 0.05, doc = "Share that reverb zones hear")]
    pub reverb: f32,
    #[reflect(doc = "The higher one is kept when there are too many sounds")]
    pub priority: i32,
    #[reflect(doc = "Read while it plays; clips over 10 s always are")]
    pub stream: bool,
}

impl Default for AudioSource {
    fn default() -> Self {
        Self {
            clip: "chime".into(),
            gain: 0.5,
            pitch: 1.0,
            looping: false,
            spatial: true,
            max_distance: 28.0,
            playing: false,
            // As before there was a choice.
            bus: AudioBus::Ambience,
            rolloff: Rolloff::Natural,
            min_distance: 1.0,
            reverb: 1.0,
            priority: 0,
            stream: false,
        }
    }
}

impl AudioSource {
    fn validate(&mut self) -> Result<(), String> {
        self.gain = self.gain.clamp(0.0, 2.0);
        self.pitch = self.pitch.clamp(0.25, 4.0);
        self.max_distance = self.max_distance.clamp(1.0, 200.0);
        self.min_distance = self.min_distance.clamp(0.0, 200.0);
        self.reverb = self.reverb.clamp(0.0, 1.0);
        Ok(())
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "audio.listener",
    category = "Audio",
    persist,
    doc = "Active 3D audio listener attached to the player camera"
)]
pub struct AudioListener {
    #[reflect(range = 0.0..=2.0, speed = 0.05)]
    pub master_gain: f32,
    pub active: bool,
    #[reflect(doc = "Tells left, right, above and behind apart; best with headphones")]
    pub binaural: bool,
    #[reflect(range = 0.0..=1.0, speed = 0.05, doc = "Pitch of what moves")]
    pub doppler: f32,
    #[reflect(doc = "Objects and blocks in the way muffle sounds")]
    pub occlusion: bool,
}

impl Default for AudioListener {
    fn default() -> Self {
        Self {
            master_gain: 0.85,
            active: true,
            binaural: true,
            doppler: 1.0,
            occlusion: true,
        }
    }
}

#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "audio.buses",
    category = "Audio",
    persist,
    doc = "Loudness of all sounds of a kind; the first one in the scene counts"
)]
pub struct AudioBuses {
    #[reflect(range = 0.0..=2.0, speed = 0.05)]
    pub sfx: f32,
    #[reflect(range = 0.0..=2.0, speed = 0.05)]
    pub music: f32,
    #[reflect(range = 0.0..=2.0, speed = 0.05)]
    pub ambience: f32,
}

impl Default for AudioBuses {
    fn default() -> Self {
        Self {
            sfx: 1.0,
            music: 0.7,
            ambience: 0.6,
        }
    }
}

/// Room around a place: whoever listens inside hears its echo. Of several the smallest counts.
#[derive(Reflect, Clone, Copy, Debug, PartialEq)]
#[reflect(
    id = "audio.reverb_zone",
    category = "Audio",
    persist,
    validate = Self::validate,
    doc = "Room whose echo the listener hears inside; turns with the object, its scale does not count"
)]
pub struct ReverbZone {
    #[reflect(speed = 0.1, doc = "Metres, 1 to 20 each")]
    pub size: Vec3,
    #[reflect(range = 0.1..=0.9, speed = 0.01, doc = "What the walls swallow")]
    pub absorption: f32,
    #[reflect(range = 0.0..=1.0, speed = 0.01, doc = "Loudness of the echo")]
    pub wet: f32,
    #[reflect(range = 0.0..=1.0, speed = 0.01, doc = "How much faster high tones die away")]
    pub damping: f32,
    #[reflect(range = 0.0..=0.25, speed = 0.005, doc = "Seconds before the echo")]
    pub pre_delay: f32,
    #[reflect(range = 0.0..=100.0, speed = 0.1, doc = "Metres outside where it still fades")]
    pub falloff: f32,
}

impl Default for ReverbZone {
    fn default() -> Self {
        Self {
            size: Vec3::new(8.0, 3.0, 10.0),
            absorption: 0.3,
            wet: 0.25,
            damping: 0.25,
            pre_delay: 0.02,
            falloff: 2.0,
        }
    }
}

impl ReverbZone {
    fn validate(&mut self) -> Result<(), String> {
        let [x, y, z] = self.size.to_array().map(|x| x.clamp(1.0, 20.0));
        self.size = Vec3::new(x, y, z);
        self.absorption = self.absorption.clamp(0.1, 0.9);
        self.wet = self.wet.clamp(0.0, 1.0);
        self.damping = self.damping.clamp(0.0, 1.0);
        self.pre_delay = self.pre_delay.clamp(0.0, 0.25);
        self.falloff = self.falloff.clamp(0.0, 100.0);
        Ok(())
    }

    /// The echo of such a room (Eyring).
    pub fn room(&self) -> Room {
        let Vec3 { x, y, z } = self.size;
        let surface = 2.0 * (x * y + y * z + z * x);
        let rt60 = 0.161 * x * y * z / (-surface * (1.0 - self.absorption).ln());
        Room {
            rt60: rt60.clamp(0.01, 10.0),
            wet: self.wet,
            damping: self.damping,
            pre_delay: self.pre_delay,
        }
    }
}

/// How much of a source gets through what stands between it and the listener. Whoever knows the
/// world puts it there; without it nothing is in the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Occlusion(pub f32);

/// Transient one-shot sound trigger drained by `sync_audio_world` each simulation tick.
#[derive(Clone, Debug)]
pub struct PlaySoundEvent {
    pub clip: String,
    pub gain: f32,
    pub pitch: f32,
    pub position: Option<v2_math::DVec3>,
    pub bus: AudioBus,
    pub carrier: bool,
}

impl PlaySoundEvent {
    pub fn sfx(clip: impl Into<String>, gain: f32, pitch: f32) -> Self {
        Self {
            clip: clip.into(),
            gain,
            pitch,
            position: None,
            bus: AudioBus::Sfx,
            carrier: true,
        }
    }
}

pub fn spawn_sfx(
    world: &mut v2_ecs::World,
    clip: impl Into<String>,
    gain: f32,
    pitch: f32,
    position: Option<v2_math::DVec3>,
) {
    let e = world.spawn();
    world.insert(
        e,
        PlaySoundEvent {
            clip: clip.into(),
            gain,
            pitch,
            position,
            bus: AudioBus::Sfx,
            carrier: true,
        },
    );
}

pub fn register_audio_types(registry: &mut TypeRegistry) {
    registry.register::<AudioBus>();
    registry.register::<AudioSource>();
    registry.register::<Rolloff>();
    registry.register::<AudioListener>();
    registry.register::<AudioBuses>();
    registry.register::<ReverbZone>();
}
