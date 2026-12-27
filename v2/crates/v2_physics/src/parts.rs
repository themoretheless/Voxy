//! Rigid bodies made of several shapes: which objects belong to a body and how their masses add
//! up. The shapes are the body's own collider and the colliders of the objects below it.
use crate::contact::Material;
use crate::narrow::{UNIT, mul};
use crate::shape::{Shape, axes_of};
use crate::{CharacterController, MeshCollider, RigidBody, Surface, Trigger};
use std::collections::HashMap;
use v2_ecs::{Entity, Parent, TransformComponent, World};
use v2_math::{DVec3, Quat, Vec3};

/// Ends the search in a loop of parents. Pieces that are attached to each other in turn make long
/// chains.
pub(crate) const MAX_DEPTH: usize = 4096;

/// Rigid body that carries `entity` along as one of its parts: the nearest object above it with a
/// `RigidBody`. An object with a `RigidBody` of its own or a character is not a part, and neither
/// is what hangs on a character.
pub fn body_of(world: &World, entity: Entity) -> Option<Entity> {
    let parent = world.get::<Parent>(entity)?.entity;
    if world.has::<RigidBody>(entity) || world.has::<CharacterController>(entity) {
        return None;
    }
    moving_body(world, parent)
}

/// Rigid body that `entity` is or belongs to, if it is able to move.
pub fn moving_body(world: &World, entity: Entity) -> Option<Entity> {
    let mut at = entity;
    for _ in 0..MAX_DEPTH {
        if world.has::<RigidBody>(at) {
            let shape = Shape::of(world, at, Vec3::ONE);
            let is_static = shape.map_or(world.has::<MeshCollider>(at), |s| s.1);
            // A zone does not hold on to anything.
            let is_static = is_static && !world.has::<Trigger>(at);
            let usable = !is_static && world.has::<TransformComponent>(at);
            return usable.then_some(at);
        }
        if world.has::<CharacterController>(at) {
            return None;
        }
        at = world.get::<Parent>(at)?.entity;
    }
    None
}

/// Remembers the bodies of all objects that were asked for, so that nobody has to go up a long
/// chain of parts for each of them.
#[derive(Default)]
pub(crate) struct Bodies(HashMap<Entity, Option<Entity>>);

impl Bodies {
    /// The same as `moving_body`.
    pub fn of(&mut self, world: &World, entity: Entity) -> Option<Entity> {
        let mut way = Vec::new();
        let mut at = entity;
        let body = loop {
            if let Some(&body) = self.0.get(&at) {
                break body;
            }
            let ends = world.has::<RigidBody>(at) || world.has::<CharacterController>(at);
            way.push(at);
            match world.get::<Parent>(at) {
                Some(above) if !ends && way.len() < MAX_DEPTH => at = above.entity,
                _ => break moving_body(world, at).filter(|_| ends),
            }
        };
        self.0.extend(way.into_iter().map(|e| (e, body)));
        body
    }
}

/// An object that moves with a body, with or without a shape.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Attached {
    pub entity: Entity,
    pub body: Entity,
    /// Pose in the frame of the body.
    pub at: Vec3,
    pub turn: Quat,
    /// World pose that was read or written last.
    seen: (DVec3, Quat),
}

v2_ecs::pack!(Attached {
    entity,
    body,
    at,
    turn,
    seen
});
v2_ecs::pack!(Piece {
    entity,
    shape,
    surface,
    at,
    turn,
    offset,
    axes,
    size
});
v2_ecs::pack!(Mass {
    center,
    inv_inertia,
    turn
});

impl Attached {
    /// All parts of all bodies, ordered by entity. `old` is the result of the previous step: a
    /// part that was not moved from outside keeps its exact place in the body.
    pub fn collect(world: &World, old: &[Self]) -> Vec<Self> {
        let mut known = Bodies::default();
        let mut out: Vec<Self> = world
            .iter::<Parent>()
            .filter_map(|(entity, _)| {
                let body = known.of(world, entity).filter(|b| *b != entity)?;
                let tr = world.get::<TransformComponent>(entity)?;
                let seen = (tr.position, tr.rotation);
                let (mut at, mut turn) = world.get::<TransformComponent>(body)?.local_pose(tr);
                // Place and rotation separately: the game may turn a wheel and move the car at once.
                if let Some(o) = Self::find(old, entity).filter(|o| o.body == body) {
                    at = if o.seen.0 == seen.0 { o.at } else { at };
                    turn = if o.seen.1 == seen.1 { o.turn } else { turn };
                }
                Some(Self {
                    entity,
                    body,
                    at,
                    turn,
                    seen,
                })
            })
            .collect();
        out.sort_unstable_by_key(|a| a.entity);
        out
    }

    /// `all` is ordered by entity.
    pub fn find(all: &[Self], entity: Entity) -> Option<&Self> {
        let found = all.binary_search_by_key(&entity, |a| a.entity);
        found.ok().map(|i| &all[i])
    }

    /// Whether both hold the object in the same place of the same body.
    pub fn same(&self, other: &Self) -> bool {
        (self.body, self.at, self.turn) == (other.body, other.at, other.turn)
    }

    /// Moves the object to where its body is now.
    pub fn follow(&mut self, world: &mut World, body: &TransformComponent) {
        if let Some(tr) = world.get_mut::<TransformComponent>(self.entity) {
            tr.set_local_pose(body, (self.at, self.turn));
            self.seen = (tr.position, tr.rotation);
        }
    }
}

/// One shape of a body.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub entity: Entity,
    pub shape: Shape,
    /// What counts instead of the material of the body.
    pub surface: Option<Material>,
    /// Pose in the frame of the body, relative to its centre of mass.
    pub at: Vec3,
    pub turn: Quat,
    /// From the centre of mass to the centre of the shape, world space.
    pub offset: Vec3,
    pub axes: [Vec3; 3],
    /// Half size of the bounds.
    pub size: Vec3,
}

impl Piece {
    pub fn new(entity: Entity, shape: Shape, at: Vec3, turn: Quat) -> Self {
        Self {
            entity,
            shape,
            surface: None,
            at,
            turn,
            offset: Vec3::ZERO,
            axes: [Vec3::ZERO; 3],
            size: Vec3::ZERO,
        }
    }

    /// With what the object has next to its collider. The game can set what the editor refuses.
    pub fn with_surface(mut self, world: &World) -> Self {
        let surface = world.get::<Surface>(self.entity).copied();
        let surface = surface.filter(|&(mut s)| s.validate().is_ok());
        self.surface = surface.map(|s| Material {
            friction: s.friction,
            restitution: s.restitution,
        });
        self
    }

    /// Updates the world space values for a new rotation of the body.
    pub fn place(&mut self, rot: Quat) {
        self.offset = rot.rotate_vec3(self.at);
        self.axes = axes_of(rot * self.turn);
        self.size = self.shape.extents(&self.axes);
    }

    pub fn id(&self) -> u64 {
        (self.entity.index as u64) << 32 | self.entity.generation as u64
    }

    pub fn same(&self, other: &Self) -> bool {
        self.entity == other.entity
            && self.shape == other.shape
            && self.surface == other.surface
            && self.at == other.at
            && self.turn == other.turn
    }
}

/// Mass distribution of a body.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mass {
    /// Centre of mass in the frame of the body.
    pub center: Vec3,
    /// Principal inverse inertia and the axes it refers to.
    pub inv_inertia: Vec3,
    pub turn: Quat,
}

impl Mass {
    /// Spreads `mass` over the shapes by volume. Shapes that overlap count twice.
    pub fn of(pieces: &[Piece], mass: f32) -> Self {
        if let [only] = pieces {
            return Self {
                center: only.at,
                inv_inertia: finite(only.shape.inverse_inertia(mass)),
                turn: only.turn,
            };
        }
        let total: f32 = pieces.iter().map(|p| p.shape.volume()).sum();
        let share = |p: &Piece| {
            if total > 0.0 && total.is_finite() {
                p.shape.volume() / total
            } else {
                1.0 / pieces.len() as f32
            }
        };
        let mut center = Vec3::ZERO;
        for p in pieces {
            center += p.at * share(p);
        }
        let mut inertia = [Vec3::ZERO; 3];
        for p in pieces {
            let m = mass * share(p);
            let own = p.shape.inverse_inertia(m).to_array().map(|x| 1.0 / x);
            let own = tensor(&axes_of(p.turn), finite(Vec3::new(own[0], own[1], own[2])));
            let d = p.at - center;
            for (i, e) in UNIT.into_iter().enumerate() {
                // The part turns around the common centre, not around its own.
                inertia[i] += own[i] + (e * d.length_sq() - d * d.dot(e)) * m;
            }
        }
        let (moments, turn) = principal(&inertia);
        let inv = moments.to_array().map(|x| 1.0 / x);
        Self {
            center,
            inv_inertia: finite(Vec3::new(inv[0], inv[1], inv[2])),
            turn,
        }
    }

    /// The same for a body that can turn only about the Z axis of its frame.
    pub fn flat(mut self) -> Self {
        let z = self.turn.conjugate().rotate_vec3(Vec3::Z);
        let share = |z: f32, inv: f32| if z == 0.0 { 0.0 } else { z * z / inv };
        let inv = self.inv_inertia;
        let moment = share(z.x, inv.x) + share(z.y, inv.y) + share(z.z, inv.z);
        self.inv_inertia = finite(Vec3::Z * (1.0 / moment));
        self.turn = Quat::IDENTITY;
        self
    }
}

/// An object scaled down to nothing must not spoil those it touches or is joined to.
fn finite(v: Vec3) -> Vec3 {
    if v.is_finite() { v } else { Vec3::ZERO }
}

/// Tensor with the given moments along `axes`, symmetric to the last digit.
pub(crate) fn tensor(axes: &[Vec3; 3], diag: Vec3) -> [Vec3; 3] {
    let [a, b, c] = axes;
    let column = |pick: fn(&Vec3) -> f32| {
        (*a * pick(a)) * diag.x + (*b * pick(b)) * diag.y + (*c * pick(c)) * diag.z
    };
    [column(|a| a.x), column(|a| a.y), column(|a| a.z)]
}

/// Moments of a symmetric tensor and the rotation of its principal axes (Jacobi's method).
fn principal(t: &[Vec3; 3]) -> (Vec3, Quat) {
    let mut turn = Quat::IDENTITY;
    for _ in 0..24 {
        let axes = axes_of(turn);
        let along = axes.map(|a| mul(t, a));
        let at = |i: usize, j: usize| axes[i].dot(along[j]);
        let next = |k: usize| ((k + 1) % 3, (k + 2) % 3);
        let off = |k: usize| at(next(k).0, next(k).1).abs();
        let k = (1..3).fold(0, |b, k| if off(k) > off(b) { k } else { b });
        if off(k) <= 1e-7 * (at(0, 0) + at(1, 1) + at(2, 2)) {
            break;
        }
        let (p, q) = next(k);
        let angle = 0.5 * (2.0 * at(p, q)).atan2(at(p, p) - at(q, q));
        turn = (turn * Quat::from_axis_angle(UNIT[k], angle)).normalize();
    }
    let axes = axes_of(turn);
    let moments = axes.map(|a| a.dot(mul(t, a)));
    (Vec3::new(moments[0], moments[1], moments[2]), turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(half: Vec3, at: Vec3, turn: Quat) -> Piece {
        Piece::new(Entity::INVALID, Shape::Box(half), at, turn)
    }

    fn inverse_tensor(m: &Mass) -> [Vec3; 3] {
        tensor(&axes_of(m.turn), m.inv_inertia)
    }

    fn assert_same(a: &Mass, b: &Mass) {
        assert!((a.center - b.center).length() < 1e-5, "{a:?} {b:?}");
        let size = b.inv_inertia.length();
        for (x, y) in inverse_tensor(a).into_iter().zip(inverse_tensor(b)) {
            assert!((x - y).length() < 1e-4 * size, "{a:?} {b:?}");
        }
    }

    #[test]
    fn box_cut_into_pieces_weighs_the_same_as_the_whole() {
        let id = Quat::IDENTITY;
        let turn = Quat::from_axis_angle(Vec3::new(1.0, 2.0, -0.5).normalize(), 0.8);
        let at = Vec3::new(0.3, -2.0, 1.0);
        let whole = Mass::of(&[piece(Vec3::new(1.5, 0.2, 0.4), at, turn)], 3.0);
        // Unequal cuts, so that the shares differ.
        let cut = [(-1.0, 0.5), (0.25, 0.75), (1.25, 0.25)].map(|(x, half)| {
            let offset = turn.rotate_vec3(Vec3::X * x);
            piece(Vec3::new(half, 0.2, 0.4), at + offset, turn)
        });
        assert_same(&Mass::of(&cut, 3.0), &whole);
        // Two crossed bars: the known sum of both tensors.
        let bars = [Vec3::new(1.0, 0.1, 0.1), Vec3::new(0.1, 0.1, 1.0)];
        let cross = Mass::of(&bars.map(|h| piece(h, Vec3::ZERO, id)), 2.0);
        let (long, thin) = (1.01 / 3.0, 0.02 / 3.0);
        let (flat, up) = (1.0 / (long + thin), 0.5 / long);
        let known = Mass {
            center: Vec3::ZERO,
            inv_inertia: Vec3::new(flat, up, flat),
            turn: id,
        };
        assert_same(&cross, &known);
    }

    #[test]
    fn principal_axes_reproduce_the_tensor() {
        for i in 0..200 {
            let r = |k: i32| ((i * 7 + k * 13) as f32 * 1.37).sin();
            let turn = Quat::from_axis_angle(Vec3::new(r(1), r(2), r(3)).normalize(), 3.0 * r(4));
            let wanted = Vec3::new(1.0, 1.0 + r(5).abs() * 3.0, 0.01 + r(6).abs());
            let t = tensor(&axes_of(turn), wanted);
            let (moments, turn) = principal(&t);
            for (a, b) in t.into_iter().zip(tensor(&axes_of(turn), moments)) {
                assert!((a - b).length() < 1e-5 * wanted.length(), "{i}");
            }
        }
    }
}
