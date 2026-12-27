//! Long sounds are decoded a little ahead of the ear, on a thread of their own.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;
use v2_assets::{AudioClip, WavStream};

/// A sound that the mixer can play.
#[derive(Clone, Debug)]
pub enum Sound {
    Loaded(Arc<AudioClip>),
    Streamed(Arc<WavStream>),
}

impl Sound {
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Loaded(a), Self::Loaded(b)) => Arc::ptr_eq(a, b),
            (Self::Streamed(a), Self::Streamed(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    pub fn is_loaded(&self) -> bool {
        matches!(self, Self::Loaded(_))
    }

    pub fn seconds(&self) -> f32 {
        let (frames, _, rate) = self.format();
        frames as f32 / rate.max(1) as f32
    }

    /// Frames, channels and frames per second.
    pub(crate) fn format(&self) -> (usize, usize, u32) {
        match self {
            Self::Loaded(c) => (c.frame_count(), c.channels as usize, c.sample_rate),
            Self::Streamed(s) => {
                let h = &s.header;
                (h.frames, h.channels as usize, h.sample_rate)
            }
        }
    }
}

impl From<AudioClip> for Sound {
    fn from(clip: AudioClip) -> Self {
        Self::Loaded(Arc::new(clip))
    }
}

impl From<Arc<AudioClip>> for Sound {
    fn from(clip: Arc<AudioClip>) -> Self {
        Self::Loaded(clip)
    }
}

impl From<WavStream> for Sound {
    fn from(stream: WavStream) -> Self {
        Self::Streamed(Arc::new(stream))
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The next half second of one voice. The start of the sound follows its end, so that a loop has
/// no gap; a voice that plays once stops in time.
#[derive(Debug)]
pub(crate) struct Feed {
    stream: Arc<WavStream>,
    /// Frame that is decoded next.
    next: Mutex<usize>,
    ready: Mutex<VecDeque<Vec<f32>>>,
    has_failed: AtomicBool,
}

impl Feed {
    pub fn new(stream: Arc<WavStream>) -> Self {
        Self {
            stream,
            next: Mutex::new(0),
            ready: Mutex::default(),
            has_failed: AtomicBool::new(false),
        }
    }

    /// For a feed that nobody has filled yet.
    pub fn start_at(&self, frame: usize) {
        *lock(&self.next) = frame % self.stream.header.frames.max(1);
    }

    pub fn has_failed(&self) -> bool {
        self.has_failed.load(Ordering::Acquire)
    }

    /// Decodes until there is enough.
    pub fn fill(&self) {
        let header = &self.stream.header;
        let (rate, channels) = (header.sample_rate as usize, header.channels as usize);
        let mut next = lock(&self.next);
        while !self.has_failed() && self.frames() * 2 < rate {
            match self.stream.decode(*next, rate / 8 + 1) {
                Ok(samples) if samples.len() >= channels => {
                    *next = (*next + samples.len() / channels) % header.frames;
                    lock(&self.ready).push_back(samples);
                }
                result => {
                    let problem = result.err().unwrap_or("no sound in it".into());
                    eprintln!("a sound stopped: {problem}");
                    self.has_failed.store(true, Ordering::Release);
                }
            }
        }
    }

    pub fn frames(&self) -> usize {
        let samples: usize = lock(&self.ready).iter().map(Vec::len).sum();
        samples / self.stream.header.channels as usize
    }

    pub fn take(&self) -> Option<Vec<f32>> {
        lock(&self.ready).pop_front()
    }
}

/// All feeds of a mixer.
#[derive(Debug, Default)]
pub(crate) struct Feeds {
    all: Mutex<Vec<Weak<Feed>>>,
    news: Condvar,
}

impl Feeds {
    pub fn add(&self, feed: &Arc<Feed>) {
        lock(&self.all).push(Arc::downgrade(feed));
        self.news.notify_all();
    }

    pub fn fill(&self) {
        let mut feeds = Vec::new();
        lock(&self.all).retain(|feed| {
            let feed = feed.upgrade();
            feeds.extend(feed.clone());
            feed.is_some()
        });
        feeds.iter().for_each(|feed| feed.fill());
    }

    /// Fills them until told to stop.
    pub fn serve(&self, stop: &AtomicBool) {
        while !stop.load(Ordering::Acquire) {
            self.fill();
            let nap = Duration::from_millis(20);
            drop(self.news.wait_timeout(lock(&self.all), nap));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AudioMixer, AudioSource, BLOCK, sync_audio_world};
    use v2_assets::{AssetReader, encode_wav_adpcm, encode_wav_pcm16};
    use v2_ecs::{Entity, World};

    const RATE: u32 = 48_000;

    fn stream(file: Vec<u8>) -> WavStream {
        WavStream::new(AssetReader::from_bytes(file)).unwrap()
    }

    fn play(sound: impl Into<Sound>, pitch: f32, looping: bool) -> (World, Entity, AudioMixer) {
        let mut mixer = AudioMixer::new(RATE);
        mixer.register_clip("music", sound);
        let mut world = World::new();
        let e = world.spawn();
        let source = AudioSource {
            clip: "music".into(),
            gain: 1.0,
            pitch,
            looping,
            spatial: false,
            playing: true,
            ..AudioSource::default()
        };
        world.insert(e, source);
        (world, e, mixer)
    }

    fn noise(frames: usize, channels: u16, rate: u32) -> AudioClip {
        let mut seed = 3u32;
        let samples = (0..frames * channels as usize).map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as f32 / 65_536.0 - 0.5
        });
        AudioClip {
            sample_rate: rate,
            channels,
            samples: samples.collect(),
        }
    }

    #[test]
    fn streamed_equals_loaded() {
        for (channels, rate) in [(1, RATE), (2, RATE), (2, 22_050)] {
            for (pitch, looping) in [(1.0, true), (1.37, true), (0.8, false), (4.0, true)] {
                let clip = noise(60_000, channels, rate);
                let files = [encode_wav_pcm16(&clip), encode_wav_adpcm(&clip)];
                for file in files {
                    let sound = stream(file);
                    let listen = |sound: Sound| {
                        let (mut world, e, mut mixer) = play(sound, pitch, looping);
                        let mut out = vec![0.0; 2 * 800];
                        let mut heard = Vec::new();
                        for _ in 0..230 {
                            sync_audio_world(&mut world, &mut mixer);
                            mixer.render_stereo(&mut out);
                            heard.extend_from_slice(&out);
                        }
                        (heard, world.get::<AudioSource>(e).unwrap().playing)
                    };
                    let loaded = listen(sound.load().unwrap().into());
                    assert!(loaded.1 == looping || rate == 22_050);
                    let why = format!("{channels} {rate} {pitch} {looping}");
                    assert!(loaded == listen(sound.into()), "{why}");
                }
            }
        }
    }

    #[test]
    fn dry_stream_recovers_in_place() {
        // The level tells which frame it is.
        let frames = 5 * RATE as usize;
        let level = |i: usize| 0.1 + 0.3 * i as f32 / frames as f32;
        let clip = AudioClip {
            sample_rate: RATE,
            channels: 1,
            samples: (0..frames).map(level).collect(),
        };
        let (mut world, _, mut mixer) = play(stream(encode_wav_pcm16(&clip)), 1.0, false);
        mixer.is_live = true;
        mixer.master_gain = 1.0;
        mixer.bus_gains = [1.0; 3];
        sync_audio_world(&mut world, &mut mixer);
        let mut out = vec![0.0; 2 * BLOCK];
        let (mut played, mut silent, mut last) = (0, 0, None);
        for block in 0..2_000 {
            // The disk sleeps for a second.
            if !(300..1_050).contains(&block) {
                mixer.feeds.fill();
            }
            mixer.render_stereo(&mut out);
            for x in out.iter().step_by(2) {
                let step = (x - last.unwrap_or(*x)).abs();
                assert!(step < 0.3 * 0.26 / BLOCK as f32, "{block}: a click");
                last = Some(*x);
            }
            if out.iter().all(|&x| x == 0.0) {
                silent += 1;
                continue;
            }
            played += BLOCK;
            if block == 299 || block == 1_999 {
                let heard = out[2 * BLOCK - 2].atanh() * 2.0f32.sqrt();
                assert!((heard - level(played - 1)).abs() < 5e-5, "{block}: {heard}");
            }
        }
        // Half a second or a little more was ready.
        assert!((270..380).contains(&silent), "{silent}");
    }

    #[test]
    fn a_stream_never_stops_with_a_click() {
        // Whatever is left in the queue when the disk falls asleep.
        for rate in [44_100, RATE, 96_000] {
            for extra in (0..64).step_by(6) {
                for pitch in [1.0, 2.5] {
                    let clip = AudioClip {
                        sample_rate: RATE,
                        channels: 1,
                        samples: vec![0.3; 5 * RATE as usize],
                    };
                    let (mut world, _, mut mixer) =
                        play(stream(encode_wav_pcm16(&clip)), pitch, true);
                    mixer.set_output_rate(rate);
                    mixer.is_live = true;
                    sync_audio_world(&mut world, &mut mixer);
                    mixer.feeds.fill();
                    lock(&mixer.voices[0].feed().unwrap().ready)[0].truncate(5_000 + extra);
                    let mut out = vec![0.0; 2 * BLOCK];
                    let mut last = None;
                    for block in 0..900 {
                        mixer.render_stereo(&mut out);
                        for x in out.iter().step_by(2) {
                            let step = (x - last.unwrap_or(*x)).abs();
                            assert!(step < 2e-3, "{rate} {extra} {pitch}: {step} at {block}");
                            last = Some(*x);
                        }
                    }
                    assert_eq!(last, Some(0.0));
                }
            }
        }
    }

    #[test]
    fn a_stream_without_a_place_takes_none_from_others() {
        let file = encode_wav_pcm16(&noise(60_000, 1, RATE));
        let (mut world, first, mut mixer) = play(stream(file), 1.0, true);
        let music = world.get::<AudioSource>(first).unwrap().clone();
        let mut add = |clip: &str, gain, priority| {
            let e = world.spawn();
            let source = AudioSource {
                clip: clip.into(),
                gain,
                priority,
                ..music.clone()
            };
            world.insert(e, source);
        };
        (0..3).for_each(|_| add("music", 1.0, 0));
        (0..60).for_each(|_| add("chime", 0.1, 0));
        // It is more important than the chimes, but not than the music.
        add("music", 0.5, 0);
        let mut out = vec![0.0; 2 * BLOCK];
        // Of so many the last one gets its turn in the second step.
        sync_audio_world(&mut world, &mut mixer);
        for step in 1..6 {
            sync_audio_world(&mut world, &mut mixer);
            assert_eq!(mixer.active_voice_count(), 64, "{step}");
            mixer.render_stereo(&mut out);
        }
    }

    #[test]
    fn a_stream_can_become_a_loop_in_its_last_moment() {
        let file = encode_wav_pcm16(&noise(60_000, 1, RATE));
        for before in 1..70 {
            let (mut world, e, mut mixer) = play(stream(file.clone()), 1.3, false);
            sync_audio_world(&mut world, &mut mixer);
            mixer.render_stereo(&mut vec![0.0; 2 * (46_152 - before)]);
            world.get_mut::<AudioSource>(e).unwrap().looping = true;
            sync_audio_world(&mut world, &mut mixer);
            mixer.render_stereo(&mut [0.0; 1_000]);
        }
    }

    #[test]
    fn a_broken_stream_ends_alone() {
        let path = std::env::temp_dir().join(format!("voxy_v2_cut_{}.wav", std::process::id()));
        let file = encode_wav_pcm16(&noise(60_000, 1, RATE));
        std::fs::write(&path, &file).unwrap();
        let sound = WavStream::new(AssetReader::open(&path).unwrap()).unwrap();
        // The header has promised more than there is now.
        std::fs::write(&path, &file[..70_000]).unwrap();
        let (mut world, e, mut mixer) = play(sound, 1.0, true);
        mixer.play_one_shot("chime", 1.0, 1.0, None, crate::AudioBus::Sfx);
        let mut out = vec![0.0; 2 * 60_000];
        sync_audio_world(&mut world, &mut mixer);
        mixer.render_stereo(&mut out);
        assert!(out[..1_000].iter().any(|&x| x != 0.0));
        assert_eq!(mixer.active_voice_count(), 0);
        // It is not tried again and again, but another file is.
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.active_voice_count(), 0);
        assert!(world.get::<AudioSource>(e).unwrap().playing);
        mixer.register_clip("music", noise(100, 1, RATE));
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.active_voice_count(), 1);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn only_a_few_streams_play_at_once() {
        let file = encode_wav_pcm16(&noise(60_000, 1, RATE));
        let (mut world, first, mut mixer) = play(stream(file), 1.0, true);
        let source = world.get::<AudioSource>(first).unwrap().clone();
        for _ in 0..6 {
            let e = world.spawn();
            world.insert(e, source.clone());
        }
        sync_audio_world(&mut world, &mut mixer);
        assert_eq!(mixer.active_voice_count(), 4);
        // Loaded ones have their own places.
        mixer.play_one_shot("chime", 1.0, 1.0, None, crate::AudioBus::Sfx);
        assert_eq!(mixer.active_voice_count(), 5);
    }

    #[test]
    fn a_thread_keeps_streams_going() {
        let (mut world, _, mut mixer) =
            play(stream(encode_wav_pcm16(&noise(60_000, 1, RATE))), 1.0, true);
        mixer.is_live = true;
        let (feeds, stop) = (mixer.feeds.clone(), Arc::new(AtomicBool::new(false)));
        let is_over = stop.clone();
        let thread = std::thread::spawn(move || feeds.serve(&is_over));
        sync_audio_world(&mut world, &mut mixer);
        let mut out = vec![0.0; 2 * BLOCK];
        let mut heard = 0;
        for _ in 0..500 {
            mixer.render_stereo(&mut out);
            heard += out.iter().any(|&x| x != 0.0) as u32;
            std::thread::sleep(Duration::from_millis(1));
        }
        stop.store(true, Ordering::Release);
        thread.join().unwrap();
        assert!(heard > 300, "{heard}");
    }
}
