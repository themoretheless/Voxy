use v2_ecs::{Reflect, TypeRegistry};

#[derive(Reflect, Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
#[reflect(id = "audio.bus", category = "Audio", persist)]
pub enum AudioBus {
    #[default]
    Sfx,
    Music,
    Ambience,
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
        }
    }
}

impl AudioSource {
    fn validate(&mut self) -> Result<(), String> {
        self.gain = self.gain.clamp(0.0, 2.0);
        self.pitch = self.pitch.clamp(0.25, 4.0);
        self.max_distance = self.max_distance.clamp(1.0, 200.0);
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
}

impl Default for AudioListener {
    fn default() -> Self {
        Self {
            master_gain: 0.85,
            active: true,
        }
    }
}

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
    registry.register::<AudioListener>();
}
