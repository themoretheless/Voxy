//! One sound on its way from the clip to the two ears.

use crate::filter::{Filter, one_pole};
use crate::space::{ALL_TONES, Head, Heard, Reach, hear};
use crate::stream::{Feed, Sound};
use crate::{AudioBus, BLOCK, bounded};
use std::sync::Arc;
use v2_ecs::Entity;
use v2_math::DVec3;

/// Samples that the delay line holds: a millisecond at 192 kHz and a block.
const LINE: usize = 512;
const LONGEST: f32 = 200.0;
/// Blocks of a stream that are kept for fading out when it runs dry: four, and one more because
/// the pitch may rise on the way.
const RESERVE: usize = 5;

/// A value that moves in a straight line during a block, so that nothing jumps.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Ramp {
    value: f32,
    step: f32,
    goal: f32,
}

impl Ramp {
    pub fn begin(&mut self, goal: f32) {
        self.value = self.goal;
        self.step = (goal - self.goal) / BLOCK as f32;
        self.goal = goal;
    }

    /// Goes a part of the way, for things that would be heard to change quickly.
    fn approach(&mut self, goal: f32, close: f32) {
        let way = goal - self.goal;
        self.begin(if way.abs() < close {
            goal
        } else {
            self.goal + way * 0.25
        });
    }

    fn set(&mut self, goal: f32) {
        (self.value, self.step, self.goal) = (goal, 0.0, goal);
    }

    pub fn step(&mut self) -> f32 {
        self.value += self.step;
        self.value
    }

    fn is_at(&self, value: f32) -> bool {
        self.goal == value && self.step == 0.0
    }

    pub fn is_zero(&self) -> bool {
        self.is_at(0.0)
    }
}

/// What the game wants of a sound.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Emitter {
    pub gain: f32,
    pub pitch: f32,
    pub looping: bool,
    pub at: Option<DVec3>,
    pub reach: Reach,
    pub bus: AudioBus,
    pub reverb: f32,
    pub priority: i32,
    pub occlusion: f32,
    pub doppler: f32,
}

/// Which voices matter more: those that are heard, then the more important, then the louder ones.
pub(crate) type Rank = (bool, i32, f32);

/// The same for all voices of a block.
pub(crate) struct Scene {
    pub rate: f32,
    pub head: Head,
    /// Changes whenever the game has moved something.
    pub version: u64,
    pub buses: [f32; 3],
    /// Decode streams here and now, because nobody else does.
    pub decode: bool,
}

pub(crate) struct Mix {
    pub dry: [[f32; BLOCK]; 2],
    pub send: Option<[[f32; BLOCK]; 2]>,
}

#[derive(Debug)]
pub(crate) struct Voice {
    pub sound: Sound,
    feed: Option<Arc<Feed>>,
    /// What has come from the feed and where the current frame is in it.
    pool: Vec<f32>,
    pool_at: usize,
    pub source: Option<Entity>,
    pub emitter: Emitter,
    /// Fades out and ends.
    pub leaving: bool,
    pub rank: Rank,
    frame: usize,
    fraction: f64,
    /// Samples left to play after the end, for the ear that hears it later.
    tail: Option<usize>,
    has_begun: bool,
    /// `emitter.looping` as it was at the start of the block, for which the stream is ready.
    loops: bool,
    /// Whether this block has to be left out because the stream has run dry.
    waits: bool,
    flow: f32,
    heard: Heard,
    version: u64,
    pitch: f32,
    gains: [Ramp; 2],
    reverb: Ramp,
    dull: Filter,
    dull_at: f32,
    notch: Filter,
    notch_depth: Ramp,
    pinna: Ramp,
    pinna_memory: [f32; 2],
    line: [[f32; LINE]; 2],
    line_at: usize,
    delays: [Ramp; 2],
    shadows: [Ramp; 2],
    shadow_memory: [f32; 2],
}

impl Voice {
    pub fn new(sound: Sound, source: Option<Entity>, emitter: Emitter) -> Self {
        let feed = match &sound {
            Sound::Loaded(_) => None,
            Sound::Streamed(stream) => Some(Arc::new(Feed::new(stream.clone()))),
        };
        Self {
            sound,
            feed,
            pool: Vec::new(),
            pool_at: 0,
            source,
            emitter,
            leaving: false,
            rank: (false, 0, 0.0),
            frame: 0,
            fraction: 0.0,
            tail: None,
            has_begun: false,
            loops: false,
            waits: false,
            flow: 0.0,
            heard: Heard::everywhere(),
            version: 0,
            pitch: 1.0,
            gains: Default::default(),
            reverb: Ramp::default(),
            dull: Filter::default(),
            dull_at: ALL_TONES,
            notch: Filter::default(),
            notch_depth: Ramp::default(),
            pinna: Ramp::default(),
            pinna_memory: [0.0; 2],
            line: [[0.0; LINE]; 2],
            line_at: 0,
            delays: Default::default(),
            shadows: Default::default(),
            shadow_memory: [0.0; 2],
        }
    }

    /// How far the sound is: the frame and the way to the next one.
    pub fn progress(&self) -> (usize, f64) {
        (self.frame, self.fraction)
    }

    /// Goes on from there instead of from the start.
    pub fn skip_to(&mut self, (frame, fraction): (usize, f64)) {
        let frames = self.sound.format().0;
        self.frame = frame.min(frames);
        self.fraction = if (0.0..1.0).contains(&fraction) {
            fraction
        } else {
            0.0
        };
        if let Some(feed) = &self.feed {
            feed.start_at(self.frame);
        }
    }

    pub fn feed(&self) -> Option<&Arc<Feed>> {
        self.feed.as_ref()
    }

    pub fn has_begun(&self) -> bool {
        self.has_begun
    }

    fn step(&self, rate: f32) -> f64 {
        self.sound.format().2 as f64 / rate as f64 * self.pitch as f64
    }

    /// Whether the stream has what the next block needs, and something to fade out with.
    fn is_fed(&mut self, scene: &Scene) -> bool {
        let Some(feed) = &self.feed else {
            return true;
        };
        if scene.decode {
            feed.fill();
        }
        let (frames, channels, rate) = self.sound.format();
        let left = if self.loops {
            usize::MAX
        } else {
            frames.saturating_sub(self.frame)
        };
        let mut ready = (self.pool.len() / channels).saturating_sub(self.pool_at);
        let block = (BLOCK as f64 * self.step(scene.rate)) as usize + 3;
        while ready < block.min(left)
            && let Some(more) = feed.take()
        {
            let passed = self.pool_at.min(self.pool.len() / channels);
            self.pool.drain(..passed * channels);
            self.pool_at -= passed;
            self.pool.extend(more);
            ready = (self.pool.len() / channels).saturating_sub(self.pool_at);
        }
        let ahead = ready + feed.frames();
        let is_low = ahead < left.min(block * (1 + RESERVE));
        // After a pause it goes on when there is enough for a while.
        let is_ready = ahead >= left.min(rate as usize / 4);
        let flows = if self.flow > 0.0 { !is_low } else { is_ready };
        self.flow = match (self.has_begun, flows) {
            (false, true) => 1.0,
            (_, true) => (self.flow + 0.25).min(1.0),
            (_, false) => (self.flow - 0.25).max(0.0),
        };
        // The last block of the fade still plays.
        let is_heard = self.flow > 0.0 || self.gains.iter().any(|g| g.goal != 0.0);
        ready >= block.min(left) && is_heard
    }

    /// Prepares the next block. `false` when the voice is over.
    fn begin(&mut self, scene: &Scene) -> bool {
        if self.feed.as_ref().is_some_and(|f| f.has_failed()) {
            return false;
        }
        if self.leaving && (!self.has_begun || self.gains.iter().all(Ramp::is_zero)) {
            return false;
        }
        self.loops = self.emitter.looping;
        let pitch = self.emitter.pitch * self.emitter.doppler;
        let way = pitch - self.pitch;
        let is_close = way.abs() < 1e-4 || !self.has_begun;
        self.pitch = if is_close {
            pitch
        } else {
            self.pitch + way * 0.25
        };
        self.waits = !self.is_fed(scene);
        if self.waits {
            self.gains.iter_mut().for_each(|g| g.set(0.0));
            return true;
        }
        if self.version != scene.version {
            self.version = scene.version;
            let e = &self.emitter;
            self.heard = hear(&scene.head, e.at, e.reach, e.occlusion);
        }

        let (heard, rate) = (self.heard, scene.rate);
        let flow = if self.feed.is_some() { self.flow } else { 1.0 };
        let gain = self.emitter.gain * scene.buses[self.emitter.bus as usize] * flow;
        let gain = if self.leaving { 0.0 } else { gain };
        let gains = heard.gains.map(|g| bounded(g * gain, 0.0, 100.0));
        let was_silent = self.is_silent();
        for (now, goal) in self.gains.iter_mut().zip(gains) {
            now.begin(goal);
        }
        self.reverb.begin(self.emitter.reverb);
        if self.is_silent() {
            if !was_silent {
                self.forget();
            }
            self.has_begun = true;
            return true;
        }
        let delays = heard.delays.map(|d| (d * rate).min(LONGEST));
        let shadows = heard.shadows.map(|s| match s {
            0.0 => 1.0,
            s => one_pole(ALL_TONES - 18_500.0 * s, rate),
        });
        let pinna = match heard.pinna {
            ALL_TONES => 1.0,
            cutoff => one_pole(cutoff, rate),
        };
        // What starts, or was silent, is there at once.
        if !self.has_begun || was_silent {
            if !self.has_begun {
                self.gains
                    .iter_mut()
                    .zip(gains)
                    .for_each(|(g, goal)| g.set(goal));
            }
            self.reverb.set(self.emitter.reverb);
            self.delays
                .iter_mut()
                .zip(delays)
                .for_each(|(d, goal)| d.set(goal));
            self.shadows
                .iter_mut()
                .zip(shadows)
                .for_each(|(s, goal)| s.set(goal));
            self.pinna.set(pinna);
            self.notch_depth.set(heard.notch);
            self.notch.set_notch(4_800.0, 1.4, rate);
            self.dull_at = heard.dull;
            self.dull.set_low_pass(heard.dull, rate);
            self.has_begun = true;
            return true;
        }
        self.delays
            .iter_mut()
            .zip(delays)
            .for_each(|(d, goal)| d.approach(goal, 0.01));
        self.shadows
            .iter_mut()
            .zip(shadows)
            .for_each(|(s, goal)| s.approach(goal, 1e-3));
        self.pinna.approach(pinna, 1e-3);
        self.notch_depth.approach(heard.notch, 1e-3);
        if self.dull_at != heard.dull {
            let ratio = heard.dull / self.dull_at;
            let is_close = (0.99..1.01).contains(&ratio);
            if self.dull_at == ALL_TONES {
                self.dull.prime();
            }
            self.dull_at = if is_close {
                heard.dull
            } else {
                self.dull_at * ratio.powf(0.25)
            };
            self.dull.set_low_pass(self.dull_at, rate);
        }
        true
    }

    fn is_silent(&self) -> bool {
        self.gains.iter().all(Ramp::is_zero)
    }

    /// Starts again at another sample rate.
    pub fn restart(&mut self) {
        self.has_begun = false;
        self.version = 0;
        self.forget();
    }

    /// Drops everything that is still on its way.
    fn forget(&mut self) {
        self.dull.clear();
        self.notch.clear();
        self.pinna_memory = [0.0; 2];
        self.shadow_memory = [0.0; 2];
        self.line = [[0.0; LINE]; 2];
    }

    /// Goes one sample on.
    fn advance(&mut self, step: f64) {
        self.fraction += step;
        let whole = self.fraction as usize;
        self.fraction -= whole as f64;
        self.frame += whole;
        self.pool_at += whole;
    }

    /// Whether there is a current frame. A loop starts again.
    fn is_inside(&mut self, frames: usize) -> bool {
        if self.frame >= frames && self.loops {
            self.frame %= frames;
        }
        self.frame < frames
    }

    /// Fills a block per channel from the clip and tells how far it went.
    fn fetch(&mut self, out: &mut [[f32; BLOCK]; 2], n: usize, step: f64) -> usize {
        let (frames, width, _) = self.sound.format();
        let sound = self.sound.clone();
        let pool = std::mem::take(&mut self.pool);
        let samples = match &sound {
            Sound::Loaded(clip) => &clip.samples,
            Sound::Streamed(_) => &pool,
        };
        let is_loaded = self.feed.is_none();
        let mut done = 0;
        while done < n && self.is_inside(frames) {
            let at = if is_loaded { self.frame } else { self.pool_at };
            if step == 1.0 && self.fraction == 0.0 {
                let run = (n - done).min(frames - self.frame);
                for (c, out) in out[..width.min(2)].iter_mut().enumerate() {
                    let samples = samples[at * width + c..].iter().step_by(width);
                    for (out, sample) in out[done..done + run].iter_mut().zip(samples) {
                        *out = *sample;
                    }
                }
                self.frame += run;
                self.pool_at += run;
                done += run;
                continue;
            }
            let next = match self.frame + 1 < frames {
                true => at + 1,
                false if !self.loops => at,
                false => {
                    if is_loaded {
                        0
                    } else {
                        at + 1
                    }
                }
            };
            let part = self.fraction as f32;
            for (c, out) in out[..width.min(2)].iter_mut().enumerate() {
                let (a, b) = (samples[at * width + c], samples[next * width + c]);
                out[done] = a * (1.0 - part) + b * part;
            }
            self.advance(step);
            done += 1;
        }
        self.pool = pool;
        done
    }

    /// Adds the next `n` samples to `mix`, the first of which is number `phase` of a block. `false`
    /// when the voice is over.
    pub fn render(&mut self, scene: &Scene, mix: &mut Mix, phase: usize, mut n: usize) -> bool {
        if (phase == 0 || !self.has_begun) && !self.begin(scene) {
            return false;
        }
        if self.waits || !self.has_begun {
            return true;
        }
        let step = self.step(scene.rate);
        let (frames, width, _) = self.sound.format();
        if self.is_silent() {
            for _ in 0..n {
                if !self.is_inside(frames) {
                    return false;
                }
                self.advance(step);
            }
            return true;
        }

        let mut blocks = [[0.0; BLOCK]; 2];
        let done = match self.tail {
            None => self.fetch(&mut blocks, n, step),
            Some(_) => 0,
        };
        if done < n {
            let tail = if self.emitter.at.is_some() {
                scene.rate as usize / 500
            } else {
                0
            };
            let left = self.tail.unwrap_or(tail);
            n = n.min(done + left);
            self.tail = Some(left - (n - done));
            if n == 0 {
                return false;
            }
        }
        let channels = width.min(2);
        for (c, block) in blocks[..channels].iter_mut().enumerate() {
            self.filter(c, &mut block[..n], c + 1 == channels);
        }
        self.spread(&mut blocks, channels, n);
        for (e, block) in blocks.iter().enumerate() {
            let (gain, mut reverb) = (&mut self.gains[e], self.reverb);
            let mut heard = [0.0; BLOCK];
            for (heard, x) in heard[..n].iter_mut().zip(block) {
                *heard = x * gain.step();
            }
            for (out, x) in mix.dry[e].iter_mut().zip(&heard[..n]) {
                *out += x;
            }
            if let Some(send) = &mut mix.send
                && !reverb.is_zero()
            {
                for (out, x) in send[e].iter_mut().zip(&heard[..n]) {
                    *out += x * reverb.step();
                }
            }
            if e == 1 {
                self.reverb = reverb;
            }
        }
        self.tail != Some(0)
    }

    /// Walls, air and the shape of the ear.
    fn filter(&mut self, channel: usize, block: &mut [f32], is_last: bool) {
        if self.dull_at < ALL_TONES {
            self.dull.run(channel, block, |_, low, _| low);
        }
        let (mut pinna, mut low) = (self.pinna, self.pinna_memory[channel]);
        if pinna.is_at(1.0) {
            low = block[block.len() - 1];
        } else {
            for x in &mut *block {
                low += (*x - low) * pinna.step();
                *x = low;
            }
        }
        self.pinna_memory[channel] = low;
        let mut depth = self.notch_depth;
        if !depth.is_zero() {
            self.notch
                .run(channel, block, |x, _, notch| x + (notch - x) * depth.step());
        }
        if is_last {
            (self.pinna, self.notch_depth) = (pinna, depth);
        }
    }

    /// Makes the sound of both ears out of one or two channels: it comes later to the far one and
    /// loses its high tones on the way around the head.
    fn spread(&mut self, blocks: &mut [[f32; BLOCK]; 2], channels: usize, n: usize) {
        const MASK: usize = LINE - 1;
        let is_plain = self.delays.iter().all(Ramp::is_zero);
        if is_plain && self.shadows.iter().all(|s| s.is_at(1.0)) {
            if channels == 1 {
                blocks[1] = blocks[0];
            }
            self.shadow_memory = [blocks[0][n - 1], blocks[1][n - 1]];
            // What a delay that begins to grow looks back at.
            let before = (self.line_at + MASK) & MASK;
            for (line, block) in self.line.iter_mut().zip(&*blocks) {
                line[before] = block[n - 1];
            }
            return;
        }
        for (line, block) in self.line.iter_mut().zip(&blocks[..channels]) {
            for (i, x) in block[..n].iter().enumerate() {
                line[(self.line_at + i) & MASK] = *x;
            }
        }
        for (e, block) in blocks.iter_mut().enumerate() {
            let line = &self.line[e.min(channels - 1)];
            let (delay, shadow) = (&mut self.delays[e], &mut self.shadows[e]);
            if delay.is_zero() && shadow.is_at(1.0) {
                // The nearer ear.
                for (i, out) in block[..n].iter_mut().enumerate() {
                    *out = line[(self.line_at + i) & MASK];
                }
                self.shadow_memory[e] = block[n - 1];
                continue;
            }
            let mut low = self.shadow_memory[e];
            for (i, out) in block[..n].iter_mut().enumerate() {
                let late = delay.step();
                let whole = late as usize;
                let at = self.line_at + LINE + i - whole;
                let (a, b) = (line[at & MASK], line[(at - 1) & MASK]);
                let x = a + (b - a) * (late - whole as f32);
                low += (x - low) * shadow.step();
                *out = low;
            }
            self.shadow_memory[e] = low;
        }
        self.line_at = (self.line_at + n) & MASK;
    }
}
