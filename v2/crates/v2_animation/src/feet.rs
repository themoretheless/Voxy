//! Feet that stay where they stand, also on ground that moves.

use crate::components::{ContactKey, Foot};
use crate::ik::{Reach, solve_two_bone};
use crate::player::{Moved, Way};
use crate::{Rig, Skeleton, Trs};
use v2_ecs::{Entity, Inactive, Pack, Packer, Parent, TransformComponent, Unpacker, World};
use v2_math::{Affine, DVec3, IVec3, Quat, Ray, Vec3};
use v2_physics::{Layers, PickHit, body_of, collider_box, pick_among};
use v2_world::VoxelWorld;

const MAX_DEPTH: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Support {
    Block(IVec3),
    Object(Entity),
}

/// Where a foot stands: a point with an upward direction in the frame of what it stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Anchor {
    support: Support,
    place: (Vec3, Quat),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FootLock {
    anchor: Option<Anchor>,
    /// It has let go and takes hold again only after it was in the air.
    waits: bool,
}

impl Pack for Support {
    fn pack(&self, to: &mut Packer) {
        let (block, object) = match *self {
            Self::Block(at) => (Some(at), None),
            Self::Object(entity) => (None, Some(entity)),
        };
        (block, object).pack(to);
    }

    fn unpack(from: &mut Unpacker) -> Option<Self> {
        match from.read()? {
            (Some(at), None) => Some(Self::Block(at)),
            (None, Some(entity)) => Some(Self::Object(entity)),
            _ => None,
        }
    }
}

v2_ecs::pack!(Anchor { support, place });
v2_ecs::pack!(FootLock { anchor, waits });

impl FootLock {
    pub fn is_planted(&self) -> bool {
        self.anchor.is_some()
    }

    pub fn waits(&self) -> bool {
        self.waits
    }

    fn release(&mut self, waits: bool) {
        *self = Self {
            anchor: None,
            waits,
        };
    }
}

/// Keys of the clip that a clock runs.
fn keys_of<'a>(
    keys: &'a [ContactKey],
    rig: &'a Rig,
    clip: Option<usize>,
) -> impl Iterator<Item = &'a ContactKey> + Clone {
    let name = rig.clip_name(clip);
    keys.iter()
        .filter(move |k| k.clip == name || k.clip.is_empty() && clip == Some(0))
}

fn weight_at<'a>(keys: impl Iterator<Item = &'a ContactKey> + Clone, phase: f32) -> f32 {
    let before = keys.clone().take_while(|k| k.phase <= phase).last();
    let after = keys.clone().find(|k| k.phase > phase);
    match (before, after) {
        (None, None) => 1.0,
        (Some(key), None) | (None, Some(key)) => key.weight,
        (Some(a), Some(b)) => {
            let t = (phase - a.phase) / (b.phase - a.phase);
            a.weight + (b.weight - a.weight) * (t * t * (3.0 - 2.0 * t))
        }
    }
}

/// Parts of a step, from 0 to 1, in which the keys leave the foot in the air. `share` is the part
/// of the step that the way took.
fn swings<'a>(
    keys: impl Iterator<Item = &'a ContactKey> + Clone,
    way: &Way,
    share: f64,
) -> Vec<[f64; 2]> {
    let length = way.end - way.start;
    if length <= 0.0 {
        let phase = way.start as f32;
        let is_up = weight_at(keys, phase) == 0.0;
        return Vec::from_iter(is_up.then_some([0.0, share]));
    }
    let mut out = Vec::new();
    let mut next = keys.clone().skip(1);
    let (first, last) = (way.start.floor(), way.last());
    for key in keys {
        let next = next.next();
        if key.weight != 0.0 {
            continue;
        }
        // Between two such keys it stays up.
        let end = next
            .filter(|n| n.weight == 0.0)
            .map_or(key.phase, |n| n.phase);
        let mut cycle = first.max(last - 2.0);
        while cycle <= last {
            let from = (cycle + f64::from(key.phase)).max(way.start);
            let to = (cycle + f64::from(end)).min(way.end);
            if to >= from && to > way.start {
                out.push([from, to].map(|at| (at - way.start) / length * share));
            }
            cycle += 1.0;
        }
    }
    out
}

/// How firmly a foot stands, and whether it was in the air at some time of the step. `frozen` is
/// what it was when the pose was kept that a cut fade starts from.
pub(crate) fn contact(
    keys: &[ContactKey],
    rig: &Rig,
    moved: &Moved,
    weight: Option<f32>,
    frozen: f32,
) -> (f32, bool) {
    let own = || keys_of(keys, rig, moved.now.clip);
    let firm = weight_at(own(), moved.now.phase());
    let ups = swings(own(), &moved.now, 1.0);
    let share = f64::from(moved.faded);
    let old = moved.from.map(|way| {
        let keys = keys_of(keys, rig, way.clip);
        (
            weight_at(keys.clone(), way.phase()),
            swings(keys, &way, share),
        )
    });
    let (old_firm, old_ups) = old.unwrap_or_else(|| {
        (
            frozen,
            Vec::from_iter((frozen == 0.0).then_some([0.0, share])),
        )
    });
    let is_up = if share == 0.0 {
        !ups.is_empty()
    } else {
        // While two clips are mixed the foot is up when both have it so.
        let after = ups.iter().any(|up| share < 1.0 && up[1] >= share);
        let meet = |a: &[f64; 2], b: &[f64; 2]| a[0].max(b[0]) <= a[1].min(b[1]);
        after || ups.iter().any(|a| old_ups.iter().any(|b| meet(a, b)))
    };
    let firm = weight.map_or(firm, |w| old_firm + (firm - old_firm) * w);
    (firm, is_up)
}

/// A character's model and the ground it stands on.
pub(crate) struct Stance<'a> {
    pub world: &'a World,
    pub voxels: &'a VoxelWorld,
    pub skeleton: &'a Skeleton,
    pub place: TransformComponent,
    pub offset: Vec3,
    pub body: Entity,
    pub layers: Layers,
    pub grounded: bool,
}

impl Stance<'_> {
    fn to_world(&self, p: Vec3) -> DVec3 {
        let p = self
            .place
            .rotation
            .rotate_vec3((p + self.offset) * self.place.scale);
        self.place.position + p.as_dvec3()
    }

    fn to_model(&self, p: DVec3) -> Vec3 {
        let p = (p - self.place.position).as_vec3();
        let p = self.place.rotation.conjugate().rotate_vec3(p);
        let s = self.place.scale;
        Vec3::new(p.x / s.x, p.y / s.y, p.z / s.z) - self.offset
    }

    fn frame(&self, support: Support) -> Option<TransformComponent> {
        match support {
            Support::Block(at) => {
                (self.voxels.is_solid(at)).then(|| TransformComponent::from_position(at.as_dvec3()))
            }
            Support::Object(e) => {
                let is_there = !self.world.has::<Inactive>(e)
                    && self.holds(e)
                    && collider_box(self.world, e).is_some();
                self.world
                    .get::<TransformComponent>(e)
                    .copied()
                    .filter(|_| is_there)
            }
        }
    }

    /// Point and upward direction of an anchor now.
    fn resolve(&self, anchor: &Anchor) -> Option<(DVec3, Vec3)> {
        let mut place = TransformComponent::default();
        place.set_local_pose(&self.frame(anchor.support)?, anchor.place);
        Some((place.position, place.rotation.rotate_vec3(Vec3::Y)))
    }

    /// Whether the character stands on an object at all.
    fn holds(&self, entity: Entity) -> bool {
        let whole = body_of(self.world, entity).unwrap_or(entity);
        !self.is_own(entity) && self.layers.interacts(Layers::of(self.world, whole))
    }

    fn is_own(&self, entity: Entity) -> bool {
        let above = |e: &Entity| self.world.get::<Parent>(*e).map(|p| p.entity);
        let mut way = std::iter::successors(Some(entity), above).take(MAX_DEPTH);
        way.any(|e| e == self.body)
    }

    fn probe(&self, foot: &Foot, sole: DVec3) -> Option<Anchor> {
        let up = Vec3::Y;
        let from = sole + (up * foot.probe_lift).as_dvec3();
        let ray = Ray::new(from, -up);
        let reach = foot.probe_lift + foot.probe_drop;
        let hit = pick_among(self.world, self.voxels, ray, reach, |e| self.holds(e))?;
        let (support, distance, normal) = match hit {
            PickHit::Entity {
                entity,
                distance,
                normal,
            } => (Support::Object(entity), distance, normal),
            PickHit::Voxel(hit) => (
                Support::Block(hit.block),
                hit.distance,
                hit.normal.as_vec3(),
            ),
        };
        let is_near = (distance - foot.probe_lift).abs() <= foot.plant_distance;
        if !is_near || normal.dot(up) < foot.min_up_dot {
            return None;
        }
        let point = TransformComponent {
            position: from - (up * distance).as_dvec3(),
            rotation: Quat::between(up, normal),
            scale: Vec3::ONE,
        };
        Some(Anchor {
            support,
            place: self.frame(support)?.local_pose(&point),
        })
    }

    /// Moves one leg of `pose` to where the foot stands, and decides whether it stands at all.
    pub fn place_foot(
        &self,
        foot: &Foot,
        lock: &mut FootLock,
        (firm, is_up): (f32, bool),
        pose: &mut [Trs],
        globals: &mut Vec<Affine>,
    ) -> Result<(), String> {
        let find = |name: &str| self.skeleton.find(name);
        let chain = [find(&foot.hip)?, find(&foot.knee)?, find(&foot.ankle)?];
        let weight = firm * foot.weight;
        if is_up || !self.grounded {
            lock.release(false);
        }
        if !self.grounded || weight <= 0.0 {
            lock.release(false);
            return Ok(());
        }
        if lock.waits {
            return Ok(());
        }
        let ankle = globals[chain[2]];
        let sole = ankle.point(foot.sole);
        let in_world = self.to_world(sole);
        let (anchor, held) = match lock.anchor {
            Some(anchor) => {
                let held = self.resolve(&anchor).filter(|(point, normal)| {
                    let far = (*point - in_world).length() as f32;
                    normal.y >= foot.min_up_dot && far <= foot.release_distance
                });
                (Some(anchor), held)
            }
            None => {
                let anchor = self.probe(foot, in_world);
                (anchor, anchor.and_then(|a| self.resolve(&a)))
            }
        };
        let Some((point, normal)) = held else {
            lock.release(lock.anchor.is_some());
            return Ok(());
        };
        lock.anchor = anchor;
        let turn = if foot.align {
            let in_body = self.place.rotation.conjugate().rotate_vec3(normal);
            let wanted = (in_body * self.place.scale).normalize_or_zero();
            // Directions of a surface go the other way round than points.
            let back = ankle.inverse();
            let up = [0, 1, 2].map(|i| back.axis(i).dot(foot.sole_up));
            Quat::between(Vec3::from(up).normalize_or_zero(), wanted)
        } else {
            Quat::IDENTITY
        };
        let reach = Reach {
            target: self.to_model(point) - turn.rotate_vec3(sole - ankle.origin()),
            pole: foot.pole,
            turn: Some(turn),
            weight,
        };
        let before = chain.map(|i| pose[i]);
        if solve_two_bone(self.skeleton, pose, globals, chain, &reach)? {
            for (i, old) in chain.into_iter().zip(before) {
                pose[i] = old;
            }
            lock.release(true);
            return Ok(());
        }
        self.skeleton.globals(pose, globals);
        Ok(())
    }
}

/// Feet that would pull at each other's joints are of no use.
pub(crate) fn check_feet(feet: &[Foot], skeleton: &Skeleton) -> Result<(), String> {
    let mut taken = Vec::new();
    for foot in feet {
        let [hip, knee, ankle] = [&foot.hip, &foot.knee, &foot.ankle].map(|n| skeleton.find(n));
        let chain = [hip?, knee?, ankle?];
        crate::check_chain(skeleton, chain)?;
        for &other in &taken {
            let is_below = |joint, top| joint == top || skeleton.above(joint).any(|j| j == top);
            if is_below(chain[0], other) || is_below(other, chain[0]) {
                return Err(format!("`{}` belongs to two feet", foot.hip));
            }
        }
        taken.push(chain[0]);
    }
    Ok(())
}
