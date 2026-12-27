//! One or two running clips: their clocks, the fade between them, events and root motion.

use crate::{Rig, Trs, blend};
use v2_math::{Quat, Vec3};

/// A clip at some phase of it. Without a clip it is the bind pose.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Playing {
    pub clip: Option<usize>,
    /// 0 to 1.
    pub phase: f32,
    /// Stops at the end instead of going round.
    pub once: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    /// `None` is the pose that was on the screen when the last fade was cut short.
    pub from: Option<Playing>,
    /// Seconds.
    pub left: f32,
    pub length: f32,
    pub smooth: bool,
}

impl Fade {
    /// Share of the new clip.
    pub fn weight(&self) -> f32 {
        self.weight_at(self.left)
    }

    fn weight_at(&self, left: f32) -> f32 {
        let t = (1.0 - left / self.length).clamp(0.0, 1.0);
        if self.smooth {
            t * t * (3.0 - 2.0 * t)
        } else {
            t
        }
    }
}

/// The way of a clock during a step, in cycles of its clip. It starts between 0 and 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Way {
    pub clip: Option<usize>,
    pub start: f64,
    pub end: f64,
    /// The clip stops at 1, which is not the beginning of another cycle then.
    pub once: bool,
}

/// What happened in a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moved {
    pub now: Way,
    /// The faded clip, up to the end of the fade.
    pub from: Option<Way>,
    /// Share of the step that the fade took.
    pub faded: f32,
    /// Share of the new clip at the beginning of the step and when the fade ended.
    pub weights: [f32; 2],
}

impl Moved {
    /// What a step without any time after this one is like.
    pub(crate) fn rest(&mut self) {
        for way in std::iter::once(&mut self.now).chain(&mut self.from) {
            let phase = f64::from(way.phase());
            (way.start, way.end) = (phase, phase);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Player {
    pub now: Playing,
    pub fade: Option<Fade>,
}

/// The joint whose motion moves the object instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Root {
    pub joint: usize,
    pub axes: [bool; 3],
    /// Upwards in the space of the parent, when turns count as well.
    pub turn: Option<Vec3>,
}

/// Motion in the space of the parent of the root joint, seen from where the joint was heading.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Step {
    pub by: Vec3,
    pub turn: f32,
}

impl Step {
    fn then(self, next: Self, up: Vec3) -> Self {
        Self {
            by: self.by + Quat::from_axis_angle(up, self.turn).rotate_vec3(next.by),
            turn: self.turn + next.turn,
        }
    }
}

/// Angle of the part of a turn that goes about `axis`.
fn angle_about(q: Quat, axis: Vec3) -> f32 {
    let along = Vec3::new(q.x, q.y, q.z).dot(axis);
    let angle = 2.0 * along.atan2(q.w);
    let half = std::f32::consts::PI;
    (angle + half).rem_euclid(2.0 * half) - half
}

impl Root {
    fn chosen(&self, v: Vec3) -> Vec3 {
        let [x, y, z] = self.axes.map(|on| if on { 1.0 } else { 0.0 });
        v * Vec3::new(x, y, z)
    }

    /// The way from one phase of a clip to a later one of the same cycle.
    fn between(&self, rig: &Rig, clip: usize, from: f32, to: f32) -> Step {
        let at = |phase| rig.clips[clip].joint(&rig.skeleton, self.joint, phase);
        let (from, to) = (at(from), at(to));
        let by = self.chosen(to.translation - from.translation);
        let Some(up) = self.turn else {
            return Step { by, turn: 0.0 };
        };
        let bind = rig.skeleton.joints[self.joint].bind.rotation.conjugate();
        let heading = angle_about((from.rotation * bind).normalize(), up);
        let turn = angle_about((to.rotation * from.rotation.conjugate()).normalize(), up);
        Step {
            by: Quat::from_axis_angle(up, -heading).rotate_vec3(by),
            turn,
        }
    }

    /// The way over any part of a clock's way, with as many seams as there are in it.
    fn along(&self, rig: &Rig, way: Way, start: f64, end: f64) -> Step {
        let Some(clip) = way.clip.filter(|_| end > start) else {
            return Step::default();
        };
        let up = self.turn.unwrap_or(Vec3::Y);
        let (first, last) = (start.floor(), end.floor());
        let part = |from, to| self.between(rig, clip, from, to);
        if first == last {
            return part((start - first) as f32, (end - first) as f32);
        }
        let mut sum = part((start - first) as f32, 1.0);
        let whole = part(0.0, 1.0);
        // A clip of a single pose goes round a million times.
        let (mut left, mut rounds) = ((last - first) as u64 - 1, whole);
        while left > 0 {
            if left % 2 == 1 {
                sum = sum.then(rounds, up);
            }
            rounds = rounds.then(rounds, up);
            left /= 2;
        }
        sum.then(part(0.0, (end - last) as f32), up)
    }

    /// How far the clips of a step have gone together.
    pub fn motion(&self, rig: &Rig, moved: &Moved) -> Step {
        let up = self.turn.unwrap_or(Vec3::Y);
        let Way { start, end, .. } = moved.now;
        let middle = start + (end - start) * f64::from(moved.faded);
        let rest = self.along(rig, moved.now, middle, end);
        if moved.faded == 0.0 {
            return rest;
        }
        let weight = (moved.weights[0] + moved.weights[1]) * 0.5;
        let new = self.along(rig, moved.now, start, middle);
        let old = moved.from.map(|w| self.along(rig, w, w.start, w.end));
        let old = old.unwrap_or_default();
        let both = Step {
            by: old.by * (1.0 - weight) + new.by * weight,
            turn: old.turn * (1.0 - weight) + new.turn * weight,
        };
        both.then(rest, up)
    }

    /// Takes out of a pose what `motion` gives to the object.
    pub fn hold(&self, rig: &Rig, pose: &mut [Trs]) {
        let bind = &rig.skeleton.joints[self.joint].bind;
        let joint = &mut pose[self.joint];
        let away = joint.translation - bind.translation;
        joint.translation -= self.chosen(away);
        if let Some(up) = self.turn {
            let heading = (joint.rotation * bind.rotation.conjugate()).normalize();
            let back = Quat::from_axis_angle(up, -angle_about(heading, up));
            joint.rotation = (back * joint.rotation).normalize();
        }
    }
}

impl Playing {
    /// Moves the clock by so many seconds of the clip.
    fn run(&mut self, rig: &Rig, seconds: f64) -> Way {
        let start = f64::from(self.phase);
        let still = Way {
            clip: self.clip,
            start,
            end: start,
            once: self.once,
        };
        let Some(clip) = self.clip.filter(|_| seconds > 0.0) else {
            return still;
        };
        let end = start + seconds / f64::from(rig.clips[clip].duration);
        if self.once {
            self.phase = end.min(1.0) as f32;
            let end = f64::from(self.phase);
            return Way { end, ..still };
        }
        // The next step starts from the rounded phase, so this one has to end there.
        let mut cycles = end.floor();
        self.phase = (end - cycles) as f32;
        if self.phase >= 1.0 {
            (self.phase, cycles) = (0.0, cycles + 1.0);
        }
        Way {
            end: cycles + f64::from(self.phase),
            ..still
        }
    }
}

impl Player {
    /// Starts another clip. The old one keeps running until the fade is over. If there was a fade
    /// already, `true` says that the pose on the screen takes its place and has to be kept.
    pub fn change(&mut self, to: Playing, length: f32, smooth: bool) -> bool {
        let is_cut = length > 0.0 && self.fade.is_some();
        self.fade = (length > 0.0).then_some(Fade {
            from: (!is_cut).then_some(self.now),
            left: length,
            length,
            smooth,
        });
        self.now = to;
        is_cut
    }

    /// Lets `dt` seconds pass. The clips run at `speed`, a fade does not.
    pub fn run(&mut self, rig: &Rig, dt: f32, speed: f32) -> Moved {
        let seconds = f64::from(dt) * f64::from(speed);
        let mut moved = Moved {
            weights: [1.0; 2],
            ..Moved::default()
        };
        if let Some(fade) = &mut self.fade {
            let before = fade.left;
            // What rounding leaves is not worth a step.
            let is_over = before <= dt * 1.001;
            moved.faded = if is_over {
                (before / dt.max(1e-9)).min(1.0)
            } else {
                1.0
            };
            let part = seconds * f64::from(moved.faded);
            moved.from = fade.from.as_mut().map(|from| from.run(rig, part));
            fade.left = if is_over { 0.0 } else { before - dt };
            moved.weights = [fade.weight_at(before), fade.weight()];
            if is_over {
                self.fade = None;
            }
        }
        moved.now = self.now.run(rig, seconds);
        moved
    }

    /// The pose of this moment. `frozen` is the one that a cut fade starts from.
    pub fn pose(&self, rig: &Rig, frozen: &[Trs], scratch: &mut Vec<Trs>, out: &mut Vec<Trs>) {
        let Some(fade) = &self.fade else {
            return rig.sample(self.now.clip, self.now.phase, out);
        };
        match fade.from {
            Some(from) => rig.sample(from.clip, from.phase, out),
            None => {
                out.clear();
                out.extend_from_slice(frozen);
            }
        }
        rig.sample(self.now.clip, self.now.phase, scratch);
        blend(out, scratch, fade.weight());
    }
}

impl Way {
    /// Where the clip is at the end.
    pub fn phase(&self) -> f32 {
        let is_plain = self.once || self.end == self.start;
        (self.end - if is_plain { 0.0 } else { self.end.floor() }) as f32
    }

    /// The last cycle that it has come to.
    pub fn last(&self) -> f64 {
        if self.once { 0.0 } else { self.end.floor() }
    }

    /// Tells `out` of every event whose phase the clock has passed, in the order of time. Those of
    /// the same moment keep their order.
    pub fn events<'a>(&self, events: &'a [(f32, &'a str)], out: &mut Vec<String>) {
        /// A clip of a single pose goes round without end.
        const MAX_CYCLES: f64 = 64.0;
        let mut order: Vec<_> = events.iter().collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let last = self.last();
        let mut cycle = self.start.floor().max(last - MAX_CYCLES);
        while cycle <= last && !order.is_empty() {
            let passed = |phase: f32| {
                let at = cycle + f64::from(phase);
                at > self.start && at <= self.end
            };
            let passed = order.iter().filter(|e| passed(e.0));
            out.extend(passed.map(|e| e.1.to_string()));
            cycle += 1.0;
        }
    }
}
