//! Clips: how joints move over time, and reading them at any phase.

use crate::{Skeleton, Trs};
use std::collections::HashSet;
use v2_assets::{Animation, Interpolation, Property};
use v2_math::{Quat, Vec3, Vec4};

#[derive(Clone, Debug, PartialEq)]
struct Track {
    joint: usize,
    property: Property,
    interpolation: Interpolation,
    /// Place in `Clip::times`.
    times: usize,
    /// One for each time, with a cubic one three.
    values: Vec<Vec4>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    /// Seconds, more than 0.
    pub duration: f32,
    /// Tracks often share their times. Each list is searched once for a pose.
    times: Vec<Vec<f32>>,
    tracks: Vec<Track>,
    /// Joints that leave their bind place.
    moving: Vec<usize>,
}

/// Where a moment lies in a list of times.
#[derive(Clone, Copy)]
struct Between {
    /// The last key that is not later, or the first one.
    key: usize,
    /// Share of the way to the next key, 0 at both ends.
    share: f32,
    /// Seconds between the two.
    gap: f32,
}

impl Between {
    fn new(times: &[f32], time: f32) -> Self {
        let next = times.partition_point(|&t| t <= time);
        let key = next.saturating_sub(1);
        if next == 0 || next == times.len() {
            return Self {
                key,
                share: 0.0,
                gap: 0.0,
            };
        }
        let gap = times[next] - times[key];
        Self {
            key,
            share: (time - times[key]) / gap,
            gap,
        }
    }
}

fn quat(v: Vec4) -> Quat {
    Quat::new(v.x, v.y, v.z, v.w)
}

impl Track {
    fn check(&self, times: &[f32], duration: f32) -> Result<(), String> {
        let is_cubic = self.interpolation == Interpolation::Cubic;
        if times.is_empty() || self.values.len() != times.len() * if is_cubic { 3 } else { 1 } {
            return Err("not one value per key".into());
        }
        if is_cubic && times.len() < 2 {
            return Err("a cubic channel needs two keys".into());
        }
        let is_inside = |t: &f32| (0.0..=duration).contains(t);
        if !times.iter().all(is_inside) || times.windows(2).any(|t| t[0] >= t[1]) {
            return Err("the times do not grow within the clip".into());
        }
        if self.values.iter().any(|v| !v.dot(*v).is_finite()) {
            return Err("a value is not finite".into());
        }
        let keys = self.values.iter().skip(usize::from(is_cubic));
        let mut keys = keys.step_by(if is_cubic { 3 } else { 1 });
        match self.property {
            Property::Translation => {}
            Property::Rotation if keys.all(|q| (quat(*q).length() - 1.0).abs() < 1e-3) => {}
            Property::Rotation => return Err("a rotation is not one".into()),
            Property::Scale if keys.all(|s| s.x != 0.0 && s.y != 0.0 && s.z != 0.0) => {}
            Property::Scale => return Err("a scale is 0".into()),
        }
        Ok(())
    }

    fn value(&self, at: Between) -> Vec4 {
        let Between { key, share, gap } = at;
        if self.interpolation == Interpolation::Cubic {
            let value = self.values[key * 3 + 1];
            if gap == 0.0 {
                return value;
            }
            let (leave, arrive) = (self.values[key * 3 + 2], self.values[key * 3 + 3]);
            let next = self.values[key * 3 + 4];
            let (t, t2) = (share, share * share);
            let t3 = t2 * t;
            return value * (2.0 * t3 - 3.0 * t2 + 1.0)
                + leave * (gap * (t3 - 2.0 * t2 + t))
                + next * (3.0 * t2 - 2.0 * t3)
                + arrive * (gap * (t3 - t2));
        }
        let value = self.values[key];
        if gap == 0.0 || self.interpolation == Interpolation::Step {
            return value;
        }
        let next = self.values[key + 1];
        if self.property == Property::Rotation {
            let q = quat(value).slerp(quat(next), share);
            return Vec4::new(q.x, q.y, q.z, q.w);
        }
        value + (next - value) * share
    }

    fn leaves(&self, bind: &Trs) -> bool {
        let is_near = |a: Vec4, b: Vec3| (a.truncate() - b).length() <= 1e-4 * b.length().max(1.0);
        let stays = |v: &Vec4| match self.property {
            Property::Translation => is_near(*v, bind.translation),
            Property::Scale => is_near(*v, bind.scale),
            Property::Rotation => quat(*v).dot(bind.rotation).abs() > 1.0 - 1e-6,
        };
        if self.interpolation == Interpolation::Cubic {
            let first = self.values[1];
            let is_flat = |k: &[Vec4]| k[0].dot(k[0]) + k[2].dot(k[2]) == 0.0 && k[1] == first;
            return !(self.values.chunks_exact(3).all(is_flat) && stays(&first));
        }
        !self.values.iter().all(stays)
    }

    fn apply(&self, at: Between, out: &mut Trs) {
        let v = self.value(at);
        match self.property {
            Property::Translation => out.translation = v.truncate(),
            Property::Scale => out.scale = v.truncate(),
            Property::Rotation if self.interpolation == Interpolation::Cubic => {
                out.rotation = quat(v).normalize();
            }
            Property::Rotation => out.rotation = quat(v),
        }
    }
}

impl Clip {
    /// `joint_of` gives the joints of the nodes that the channels of `from` move.
    pub fn new(
        from: &Animation,
        skeleton: &Skeleton,
        joint_of: impl Fn(usize) -> Option<usize>,
    ) -> Result<Self, String> {
        let wrong = |e: String| format!("clip `{}`: {e}", from.name);
        if from.name.is_empty() || !from.duration.is_finite() || from.duration < 0.0 {
            return Err(wrong("no name or no length".into()));
        }
        let mut clip = Self {
            name: from.name.clone(),
            // One pose is a clip as well.
            duration: from.duration.max(f32::EPSILON),
            times: Vec::new(),
            tracks: Vec::new(),
            moving: Vec::new(),
        };
        let mut seen = HashSet::new();
        for channel in &from.channels {
            let Some(joint) = joint_of(channel.node) else {
                return Err(wrong(format!("node {} is no joint", channel.node)));
            };
            if !seen.insert((joint, channel.property)) {
                return Err(wrong("two channels for one property".into()));
            }
            let value = |&[x, y, z, w]: &[f32; 4]| Vec4::new(x, y, z, w);
            let mut track = Track {
                joint,
                property: channel.property,
                interpolation: channel.interpolation,
                times: 0,
                values: channel.values.iter().map(value).collect(),
            };
            track.check(&channel.times, clip.duration).map_err(wrong)?;
            let mut times = &channel.times[..];
            let is_still = track.values.iter().all(|v| *v == track.values[0]);
            if is_still && track.interpolation != Interpolation::Cubic {
                track.values.truncate(1);
                times = &times[..1];
            }
            let known = clip.times.iter().position(|t| t == times);
            track.times = known.unwrap_or(clip.times.len());
            if known.is_none() {
                clip.times.push(times.to_vec());
            }
            if track.leaves(&skeleton.joints[joint].bind) {
                clip.moving.push(joint);
            }
            clip.tracks.push(track);
        }
        Ok(clip)
    }

    /// Writes the pose of a phase from 0 to 1. Joints without a channel are at their bind place.
    /// Phase 1 is the last pose, not the first one again.
    pub fn sample(&self, skeleton: &Skeleton, phase: f32, out: &mut Vec<Trs>) {
        out.clear();
        out.extend_from_slice(skeleton.bind());
        let time = phase * self.duration;
        let mut found = [None; 32];
        for track in &self.tracks {
            let times = &self.times[track.times];
            let at = match found.get_mut(track.times) {
                Some(at) => *at.get_or_insert_with(|| Between::new(times, time)),
                None => Between::new(times, time),
            };
            track.apply(at, &mut out[track.joint]);
        }
    }

    /// The place of a single joint.
    pub fn joint(&self, skeleton: &Skeleton, joint: usize, phase: f32) -> Trs {
        let mut out = skeleton.joints[joint].bind;
        for track in self.tracks.iter().filter(|t| t.joint == joint) {
            let times = &self.times[track.times];
            track.apply(Between::new(times, phase * self.duration), &mut out);
        }
        out
    }

    /// Whether the joint ever leaves its bind place.
    pub fn moves(&self, joint: usize) -> bool {
        self.moving.contains(&joint)
    }
}
