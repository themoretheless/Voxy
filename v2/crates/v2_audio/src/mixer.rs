use crate::reverb::Reverb;
use crate::space::{Head, Reach, doppler, hear, room_at, velocity};
use crate::stream::{Feeds, Sound};
use crate::voice::{Emitter, Mix, Rank, Scene, Voice};
use crate::{
    AudioBus, AudioBuses, AudioListener, AudioSource, BLOCK, Occlusion, PlaySoundEvent, Rolloff,
    Room, bounded, synth,
};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use v2_assets::AudioClip;
use v2_ecs::{Entity, Inactive, TransformComponent, World};
use v2_math::{DVec3, Quat, Vec3};

const MAX_VOICES: usize = 64;
/// How many of them may read a file while they play.
const MAX_STREAMS: usize = 4;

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

/// Frame of a sound and the way to the next one, or `None` when it has come to its end and the
/// source does not know yet.
pub type Progress = Option<(usize, f64)>;

/// Safe polyphonic stereo mixer with linear resampling, hearing in space, a room and bus gains.
/// It works in blocks of `BLOCK` samples, within which everything moves smoothly.
#[derive(Debug)]
pub struct AudioMixer {
    output_rate: u32,
    pub master_gain: f32,
    pub bus_gains: [f32; 3], // Sfx, Music, Ambience
    /// Seconds between two calls of `sync_audio_world`.
    pub step_seconds: f32,
    head: Head,
    room: Option<Room>,
    reverb: Reverb,
    clips: HashMap<String, Sound>,
    pub(crate) voices: Vec<Voice>,
    /// Sources whose sound came to its end since the last sync, and that sound.
    finished: Vec<(Entity, Sound)>,
    /// Sample of the current block that comes next.
    phase: usize,
    version: u64,
    /// Where the listener and the sources were at the last sync.
    listener: Option<(Entity, DVec3)>,
    places: HashMap<Entity, DVec3>,
    pub(crate) feeds: Arc<Feeds>,
    /// How far the sounds of sources are that go on with the next sync.
    resumed: BTreeMap<Entity, Progress>,
    /// Whether somebody else fills the feeds.
    pub(crate) is_live: bool,
}

impl AudioMixer {
    pub fn new(output_rate: u32) -> Self {
        let mut mixer = Self::empty(output_rate.max(8_000));
        mixer.preload_builtin_sfx();
        mixer
    }

    fn empty(output_rate: u32) -> Self {
        Self {
            output_rate,
            master_gain: 0.85,
            bus_gains: [1.0, 0.7, 0.6],
            step_seconds: 1.0 / 60.0,
            head: Head {
                at: DVec3::ZERO,
                rotation: Quat::IDENTITY,
                binaural: true,
            },
            room: None,
            reverb: Reverb::new(output_rate),
            clips: HashMap::new(),
            voices: Vec::new(),
            finished: Vec::new(),
            phase: 0,
            version: 1,
            listener: None,
            places: HashMap::new(),
            feeds: Arc::default(),
            resumed: BTreeMap::new(),
            is_live: false,
        }
    }

    pub fn output_rate(&self) -> u32 {
        self.output_rate
    }

    pub fn set_output_rate(&mut self, rate: u32) {
        let rate = rate.max(8_000);
        if rate != self.output_rate {
            self.output_rate = rate;
            self.reverb = Reverb::new(rate);
            self.voices.iter_mut().for_each(Voice::restart);
        }
    }

    pub fn preload_builtin_sfx(&mut self) {
        for (name, synth) in BUILTIN_CLIPS {
            self.register_clip(*name, synth());
        }
    }

    pub fn register_clip(&mut self, name: impl Into<String>, clip: impl Into<Sound>) {
        self.clips.insert(name.into(), clip.into());
    }

    pub fn has_clip(&self, name: &str) -> bool {
        self.clips.contains_key(name)
    }

    /// Silence and a listener at the origin, for a world that has just begun. Only the clips stay.
    pub fn start_over(&mut self) {
        let new = Self::empty(self.output_rate);
        *self = Self {
            clips: std::mem::take(&mut self.clips),
            feeds: self.feeds.clone(),
            is_live: self.is_live,
            step_seconds: self.step_seconds,
            phase: self.phase,
            version: self.version + 1,
            ..new
        };
    }

    /// Where the sounds of all sources are, for `resume`. Other sounds are short and are not told.
    pub fn progress(&self) -> BTreeMap<Entity, Progress> {
        let mut all = self.resumed.clone();
        let playing = self.voices.iter().filter(|v| !v.leaving);
        all.extend(playing.filter_map(|v| Some((v.source?, Some(v.progress())))));
        all.extend(self.finished.iter().map(|(e, _)| (*e, None)));
        all
    }

    /// Lets the sources of a world that has just been put back go on where they were.
    pub fn resume(&mut self, progress: BTreeMap<Entity, Progress>) {
        self.resumed = progress;
    }

    pub fn clip(&self, name: &str) -> Option<&Sound> {
        self.clips.get(name)
    }

    pub fn set_bus_gain(&mut self, bus: AudioBus, gain: f32) {
        self.bus_gains[bus as usize] = gain.clamp(0.0, 2.0);
    }

    pub fn set_listener(&mut self, pos: DVec3, rot: Quat) {
        self.head.at = pos;
        self.head.rotation = rot.normalize();
        self.version += 1;
    }

    /// The echo that everything gets, until the next sync.
    pub fn set_room(&mut self, room: Option<Room>) {
        self.room = room;
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| !v.leaving).count()
    }

    pub fn play_one_shot(
        &mut self,
        clip_name: &str,
        gain: f32,
        pitch: f32,
        position: Option<DVec3>,
        bus: AudioBus,
    ) {
        let Some(sound) = self.clips.get(clip_name).cloned() else {
            return;
        };
        let emitter = Emitter {
            gain: bounded(gain, 0.0, 2.0),
            pitch: bounded(pitch, 0.25, 4.0),
            looping: false,
            at: position,
            reach: Reach {
                rolloff: Rolloff::Natural,
                min: 1.0,
                max: 28.0,
            },
            bus,
            reverb: 1.0,
            priority: 0,
            occlusion: 1.0,
            doppler: 1.0,
        };
        self.start(sound, None, emitter);
    }

    fn rank(&self, e: &Emitter) -> Rank {
        let heard = hear(&self.head, e.at, e.reach, e.occlusion);
        let loudness = heard.gains[0].max(heard.gains[1]) * e.gain;
        let loudness = loudness * self.bus_gains[e.bus as usize];
        (loudness > 1e-4, e.priority, loudness)
    }

    /// Starts a voice if there is room or somebody who matters less.
    fn start(&mut self, sound: Sound, source: Option<Entity>, emitter: Emitter) -> bool {
        if sound.format().0 == 0 {
            return false;
        }
        let is_stream = matches!(sound, Sound::Streamed(_));
        let has_place = |voices: &[Voice]| {
            let streams = voices.iter().filter(|v| !v.leaving && v.feed().is_some());
            !is_stream || streams.count() < MAX_STREAMS
        };
        let is_full = self.active_voice_count() >= MAX_VOICES;
        let is_wide = has_place(&self.voices);
        if is_full || !is_wide {
            for i in 0..self.voices.len() {
                self.voices[i].rank = self.rank(&self.voices[i].emitter);
            }
            let rank = self.rank(&emitter);
            // A passing sound takes the place of another one also when they are alike, but never
            // that of a source. The oldest of equals goes.
            let loses = |v: &Voice| match (source, v.source) {
                (None, None) => v.rank <= rank,
                (None, Some(_)) => (v.rank.0, v.rank.1) < (rank.0, rank.1),
                _ => v.rank < rank,
            };
            let others = self
                .voices
                .iter_mut()
                .filter(|v| !v.leaving && (is_wide || v.feed().is_some()) && loses(v));
            let weakest = others.min_by(|a, b| {
                let order = a.rank.partial_cmp(&b.rank);
                order.unwrap_or(std::cmp::Ordering::Equal)
            });
            let Some(weakest) = weakest else {
                return false;
            };
            weakest.leaving = true;
            weakest.source = None;
        }
        let mut voice = Voice::new(sound, source, emitter);
        if let Some(&Some(progress)) = source.and_then(|e| self.resumed.get(&e)) {
            voice.skip_to(progress);
        }
        if let Some(feed) = voice.feed() {
            self.feeds.add(feed);
        }
        self.voices.push(voice);
        true
    }

    pub fn render_stereo(&mut self, out_interleaved: &mut [f32]) {
        out_interleaved.fill(0.0);
        let mut rest = out_interleaved;
        while rest.len() >= 2 {
            let n = (BLOCK - self.phase).min(rest.len() / 2);
            let (now, later) = rest.split_at_mut(2 * n);
            self.render_block(now, n);
            rest = later;
        }
    }

    fn render_block(&mut self, out: &mut [f32], n: usize) {
        if self.phase == 0 {
            self.reverb.begin(self.room);
        }
        let scene = Scene {
            rate: self.output_rate as f32,
            head: self.head,
            version: self.version,
            buses: self.bus_gains.map(|g| g * self.master_gain),
            decode: !self.is_live,
        };
        let mut mix = Mix {
            dry: [[0.0; BLOCK]; 2],
            send: self.reverb.is_on().then_some([[0.0; BLOCK]; 2]),
        };
        let (phase, finished) = (self.phase, &mut self.finished);
        let clips = &mut self.clips;
        self.voices.retain_mut(|voice| {
            let goes_on = voice.render(&scene, &mut mix, phase, n);
            if !goes_on {
                finished.extend(voice.source.map(|e| (e, voice.sound.clone())));
                if voice.feed().is_some_and(|f| f.has_failed()) {
                    // Nobody has to try again before there is a better file.
                    clips.retain(|_, sound| !sound.is_same(&voice.sound));
                }
            }
            goes_on
        });
        if let Some(send) = &mix.send {
            self.reverb.run(send, &mut mix.dry, phase, n);
        }
        // Soft limiter to prevent harsh clipping.
        for (i, frame) in out.chunks_exact_mut(2).enumerate() {
            for (e, out) in frame.iter_mut().enumerate() {
                let x = mix.dry[e][i].tanh();
                *out = if x.is_finite() { x } else { 0.0 };
            }
        }
        self.phase = (phase + n) % BLOCK;
    }
}

/// The listener that counts and where it is.
pub fn active_listener(world: &World) -> Option<(Entity, &AudioListener, &TransformComponent)> {
    let active = world
        .iter::<AudioListener>()
        .filter(|(e, l)| l.active && !world.has::<Inactive>(*e));
    active
        .filter_map(|(e, l)| Some((e, l, world.get::<TransformComponent>(e)?)))
        .next()
}

/// Syncs listener pose, active `AudioSource` emitters, and drains one-shot `PlaySoundEvent`s.
pub fn sync_audio_world(world: &mut World, mixer: &mut AudioMixer) {
    let is_on = |e: Entity| !world.has::<Inactive>(e);
    if let Some((_, buses)) = world.iter::<AudioBuses>().find(|(e, _)| is_on(*e)) {
        mixer.bus_gains = [buses.sfx, buses.music, buses.ambience].map(|g| g.clamp(0.0, 2.0));
    }
    let seconds = mixer.step_seconds.max(1e-4);
    let mut listener = AudioListener {
        doppler: 0.0,
        occlusion: false,
        ..AudioListener::default()
    };
    let mut moves = Vec3::ZERO;
    mixer.room = None;
    if let Some((entity, active, tr)) = active_listener(world) {
        listener = *active;
        let before = mixer.listener.filter(|(e, _)| *e == entity).map(|(_, p)| p);
        moves = velocity(before, tr.position, seconds);
        mixer.listener = Some((entity, tr.position));
        mixer.room = room_at(world, tr.position);
        mixer.master_gain = listener.master_gain;
        mixer.head.binaural = listener.binaural;
        mixer.set_listener(tr.position, tr.rotation);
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

    for (&entity, _) in mixer.resumed.iter().filter(|(_, p)| p.is_none()) {
        let clip = world.get::<AudioSource>(entity).map(|s| &s.clip);
        let sound = clip.and_then(|clip| mixer.clips.get(clip));
        mixer.finished.extend(sound.map(|s| (entity, s.clone())));
    }
    for (entity, sound) in std::mem::take(&mut mixer.finished) {
        // The game may want another sound already.
        let is_over = |now: &Sound| now.is_same(&sound);
        if let Some(src) = world.get_mut::<AudioSource>(entity)
            && mixer.clips.get(&src.clip).is_none_or(is_over)
        {
            src.playing &= src.looping;
        }
    }

    // What the sources want now.
    let mut places = HashMap::new();
    let mut wanted = Vec::new();
    let is_on = |e: Entity| !world.has::<Inactive>(e);
    for (entity, src) in (world.iter::<AudioSource>()).filter(|(e, s)| s.playing && is_on(*e)) {
        let Some(sound) = mixer.clips.get(&src.clip) else {
            continue;
        };
        let place = world.get::<TransformComponent>(entity);
        let at = place.filter(|_| src.spatial).map(|t| t.position);
        let mut pitch = 1.0;
        if let Some(at) = at.filter(|_| listener.doppler > 0.0) {
            let own = velocity(mixer.places.get(&entity).copied(), at, seconds);
            let whole = doppler((at, own), (mixer.head.at, moves));
            pitch += listener.doppler.min(1.0) * (whole - 1.0);
        }
        places.extend(at.map(|at| (entity, at)));
        let occlusion = world
            .get::<Occlusion>(entity)
            .filter(|_| listener.occlusion);
        let emitter = Emitter {
            gain: bounded(src.gain, 0.0, 2.0),
            pitch: bounded(src.pitch, 0.25, 4.0),
            looping: src.looping,
            at,
            reach: Reach {
                rolloff: src.rolloff,
                min: src.min_distance,
                max: src.max_distance,
            },
            bus: src.bus,
            reverb: bounded(src.reverb, 0.0, 1.0),
            priority: src.priority,
            occlusion: occlusion.map_or(1.0, |o| o.0),
            doppler: pitch,
        };
        wanted.push((entity, sound.clone(), emitter));
    }
    mixer.places = places;
    mixer.version += 1;

    // A source that stops, is gone or gets another clip fades out.
    let mut is_known = vec![false; wanted.len()];
    let rows: HashMap<Entity, usize> = wanted.iter().enumerate().map(|(i, w)| (w.0, i)).collect();
    for voice in &mut mixer.voices {
        let Some(entity) = voice.source else { continue };
        let row = rows.get(&entity).copied();
        let row = row.filter(|&i| wanted[i].1.is_same(&voice.sound));
        match row {
            Some(i) => {
                is_known[i] = true;
                voice.emitter = wanted[i].2;
            }
            None => {
                voice.leaving = true;
                voice.source = None;
            }
        }
    }
    // Nobody may ever listen to the mixer, so they must not pile up.
    mixer.voices.retain(|v| !v.leaving || v.has_begun());

    let mut waiting: Vec<_> = wanted
        .into_iter()
        .zip(is_known)
        .filter(|(_, k)| !k)
        .collect();
    if waiting.len() > MAX_VOICES {
        // The most important ones first, and only as many as could get a place.
        waiting.sort_by_cached_key(|((_, _, e), _)| {
            let (is_heard, priority, loudness) = mixer.rank(e);
            std::cmp::Reverse((is_heard, priority, (loudness * 1e6) as u32))
        });
        waiting.truncate(MAX_VOICES);
    }
    for ((entity, sound, emitter), _) in waiting {
        mixer.start(sound, Some(entity), emitter);
    }
    mixer.resumed.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_goes_on_where_it_was() {
        let clip = AudioClip {
            samples: (0..48_000).map(|i| i as f32 / 48_000.0).collect(),
            channels: 1,
            sample_rate: 48_000,
        };
        let mut world = World::new();
        let [e, short] = [0, 0].map(|_| world.spawn());
        for (e, clip) in [(e, "ramp"), (short, "tap")] {
            let source = AudioSource {
                clip: clip.into(),
                playing: true,
                looping: false,
                spatial: false,
                ..AudioSource::default()
            };
            world.insert(e, source);
        }
        let new = || {
            let mut mixer = AudioMixer::new(48_000);
            mixer.register_clip("ramp", clip.clone());
            let samples = vec![0.1; 50];
            mixer.register_clip("tap", AudioClip { samples, ..clip });
            mixer
        };
        let (mut old, mut out) = (new(), [0.0; 2 * BLOCK]);
        sync_audio_world(&mut world, &mut old);
        for _ in 0..40 {
            old.render_stereo(&mut out);
        }
        let progress = old.progress();
        assert_eq!(progress[&e], Some((40 * BLOCK, 0.0)));
        assert_eq!(progress[&short], None);

        let mut mixer = new();
        mixer.resume(progress.clone());
        assert_eq!(mixer.progress(), progress);
        sync_audio_world(&mut world, &mut mixer);
        // The short one is over and does not start again.
        assert!(!world.get::<AudioSource>(short).unwrap().playing);
        assert_eq!(mixer.progress(), [(e, progress[&e])].into());
        // Only the first sound of a source goes on.
        world.get_mut::<AudioSource>(e).unwrap().playing = false;
        sync_audio_world(&mut world, &mut mixer);
        world.get_mut::<AudioSource>(e).unwrap().playing = true;
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.progress()[&e], Some((0, 0.0)));
        mixer.resume([(e, Some((usize::MAX, f64::NAN)))].into());
        mixer.voices.clear();
        sync_audio_world(&mut world, &mut mixer);
        mixer.render_stereo(&mut out);
    }

    #[test]
    fn a_game_without_sound_output_does_not_collect_voices() {
        let (mut world, mut mixer) = (World::new(), AudioMixer::new(48_000));
        let e = world.spawn();
        for i in 0..500 {
            let playing = i % 2 == 0;
            let source = AudioSource {
                playing,
                ..AudioSource::default()
            };
            world.insert(e, source);
            mixer.play_one_shot("dig", 1.0, 1.0, None, AudioBus::Sfx);
            sync_audio_world(&mut world, &mut mixer);
            assert!(mixer.voices.len() <= MAX_VOICES, "{i}");
        }
        assert!(mixer.voices.len() > 60);
    }
}
