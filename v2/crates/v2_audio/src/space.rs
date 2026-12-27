//! What direction and distance do to a sound. Nothing here has any state.

use crate::{Occlusion, ReverbZone, Rolloff, Room};
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, LN_10};
use v2_ecs::{Inactive, TransformComponent, World};
use v2_math::{DVec3, Quat, Vec3};

/// Metres per second in air of 20 C.
pub(crate) const SPEED_OF_SOUND: f32 = 343.0;
/// Nothing in a game is meant to be that fast: it was put somewhere else.
const TELEPORT: f32 = 100.0;
const HEAD_RADIUS: f32 = 0.0875;
/// A low-pass at this frequency does nothing that can be heard, and is left out.
pub(crate) const ALL_TONES: f32 = 20_000.0;
/// Loss of a 4 kHz tone per metre of air: ISO 9613-1 for 20 C, 50 % humidity and 101.325 kPa.
const AIR_DB: f32 = 0.029_665_53;
/// Loss per solid block on the way, and what is left behind a solid object.
const BLOCK_DB: f32 = 18.0;
const BEHIND_OBJECT: f32 = 0.5;

/// Where the ears are.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Head {
    pub at: DVec3,
    pub rotation: Quat,
    pub binaural: bool,
}

/// How far a sound carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reach {
    pub rolloff: Rolloff,
    pub min: f32,
    pub max: f32,
}

/// What arrives at the two ears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Heard {
    pub gains: [f32; 2],
    /// Seconds that the sound needs longer to each ear than to the nearer one.
    pub delays: [f32; 2],
    /// How much of the head is between the source and each ear, from 0 to 1.
    pub shadows: [f32; 2],
    /// Cutoff of air and walls.
    pub dull: f32,
    /// Cutoff and depth of the notch that the shape of the ear makes for what is behind or above.
    pub pinna: f32,
    pub notch: f32,
}

impl Heard {
    /// Sound without a place.
    pub fn everywhere() -> Self {
        Self {
            gains: [FRAC_1_SQRT_2; 2],
            delays: [0.0; 2],
            shadows: [0.0; 2],
            dull: ALL_TONES,
            pinna: ALL_TONES,
            notch: 0.0,
        }
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Loudness at a distance. It is zero from `max` on and gets there without a jump.
pub(crate) fn attenuation(reach: Reach, distance: f32) -> f32 {
    let Reach { rolloff, min, max } = reach;
    if distance.is_nan() || distance >= max {
        return 0.0;
    }
    let curve = match rolloff {
        Rolloff::Natural => 1.0 / (1.0 + (distance / 4.0).powi(2)),
        Rolloff::Linear => return ((max - distance) / (max - min).max(1e-3)).min(1.0),
        Rolloff::Inverse => min.max(1e-3) / distance.max(min).max(1e-3),
    };
    curve * smoothstep((max - distance) / (0.2 * max))
}

/// What is left behind a number of solid objects and blocks.
pub fn occlusion(objects: u32, blocks: u32) -> Occlusion {
    let objects = BEHIND_OBJECT.powi(objects.min(4) as i32);
    let blocks = 10f32.powf(-BLOCK_DB / 20.0 * blocks as f32);
    Occlusion(objects.min(blocks))
}

pub(crate) fn hear(head: &Head, at: Option<DVec3>, reach: Reach, occlusion: f32) -> Heard {
    let mut heard = Heard::everywhere();
    let Some(at) = at else { return heard };
    let delta = (at - head.at).as_vec3();
    let distance = delta.length();
    let loudness = attenuation(reach, distance) * occlusion;
    if distance > reach.min {
        // As much loss at 4 kHz as the air makes.
        let ratio = (AIR_DB * distance * LN_10 / 10.0).exp_m1();
        heard.dull = (4_000.0 / ratio.powf(0.25)).clamp(500.0, ALL_TONES);
    }
    if occlusion < 1.0 {
        heard.dull = heard.dull.min((4_800.0 * occlusion).clamp(600.0, 2_400.0));
    }
    let direction = delta / distance.max(1e-6);
    let side = direction.dot(head.rotation.rotate_vec3(Vec3::X));
    let side = side.clamp(-1.0, 1.0);
    heard.gains = [-side, side].map(|s| ((1.0 + s) * 0.5).sqrt() * loudness);
    if !head.binaural || distance < 1e-6 {
        return heard;
    }

    let up = direction.dot(head.rotation.rotate_vec3(Vec3::Y));
    let behind = direction.dot(head.rotation.rotate_vec3(Vec3::Z)).max(0.0);
    let (up, behind) = (up.clamp(-1.0, 1.0), behind.min(1.0));
    let angle = side.abs().asin();
    // Height matters only as far as the ears differ at all.
    let off_center = (10.0 * side.abs()).min(1.0);
    let longer = HEAD_RADIUS / SPEED_OF_SOUND * (angle + angle.sin());
    let longer = (longer + 0.000_12 * up * off_center).clamp(0.0, 0.001);
    let far = if side > 0.0 { 0 } else { 1 };
    heard.delays[far] = longer;
    heard.shadows[far] = angle / FRAC_PI_2;
    let quieter = if up > 0.0 { far } else { 1 - far };
    heard.gains[quieter] *= 10f32.powf(-1.5 / 20.0 * up.abs() * off_center);
    let height = if up > 0.0 { 9_000.0 } else { 13_500.0 } * up.abs();
    heard.pinna = ALL_TONES - height.max(15_000.0 * behind);
    // Rounding must not switch filters on for what is in front.
    if heard.pinna > ALL_TONES - 1.0 {
        heard.pinna = ALL_TONES;
    }
    heard.notch = if behind > 1e-4 { 0.9 * behind } else { 0.0 };
    heard
}

/// Metres per second from one step to the next.
pub(crate) fn velocity(from: Option<DVec3>, to: DVec3, seconds: f32) -> Vec3 {
    let velocity = from.map_or(Vec3::ZERO, |from| (to - from).as_vec3() / seconds);
    if velocity.length() < TELEPORT {
        velocity
    } else {
        Vec3::ZERO
    }
}

/// How much higher a moving source sounds.
pub(crate) fn doppler(source: (DVec3, Vec3), listener: (DVec3, Vec3)) -> f32 {
    let way = (listener.0 - source.0).as_vec3().normalize_or_zero();
    let radial = |v: Vec3| {
        v.dot(way)
            .clamp(-0.9 * SPEED_OF_SOUND, 0.9 * SPEED_OF_SOUND)
    };
    let pitch = (SPEED_OF_SOUND - radial(listener.1)) / (SPEED_OF_SOUND - radial(source.1));
    pitch.clamp(0.25, 4.0)
}

/// The room that somebody at `at` hears: the smallest zone around that place or, outside of all of
/// them, the one that fades out last.
pub fn room_at(world: &World, at: DVec3) -> Option<Room> {
    let mut best: Option<((bool, f32, u32), Room)> = None;
    for (entity, zone) in world.iter::<ReverbZone>() {
        if world.has::<Inactive>(entity) {
            continue;
        }
        let Some(tr) = world.get::<TransformComponent>(entity) else {
            continue;
        };
        let local = tr.rotation.conjugate();
        let local = local.rotate_vec3((at - tr.position).as_vec3());
        let outside = (local.abs() - zone.size * 0.5).max(Vec3::ZERO).length();
        let mut room = zone.room();
        let rank = if outside == 0.0 {
            (false, zone.size.x * zone.size.y * zone.size.z)
        } else if outside < zone.falloff {
            room.wet *= 1.0 - smoothstep(outside / zone.falloff);
            (true, outside / zone.falloff)
        } else {
            continue;
        };
        let rank = (rank.0, rank.1, entity.index);
        if best.is_none_or(|(known, _)| rank < known) {
            best = Some((rank, room));
        }
    }
    best.map(|(_, room)| room)
}
