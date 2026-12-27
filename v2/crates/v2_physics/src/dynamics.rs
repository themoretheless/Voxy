//! Owns everything that has to survive between steps: contact impulses and the last known pose
//! of every collider, which is how sleeping bodies notice that their support has changed.
use crate::character::{Walker, step_characters};
use crate::contact::{Body, Cached, Contact, MAX_SPEED, MAX_SPIN, Material, SLOP};
use crate::contact::{limited, pressed, solve};
use crate::joint::{Link, rotation_vector};
use crate::mesh::{Finder, SAME};
use crate::narrow::{ContactPoint, Manifold, Posed, UNIT, collide};
use crate::parts::{Attached, MAX_DEPTH, Mass, Piece, tensor};
use crate::ride::step_movers;
use crate::shape::{Shape, axes_of, colliders, middle, widest_axis};
use crate::trigger::{Moving, report};
use crate::{CharacterController, CollisionMesh, GRAVITY, Layers, RigidBody, Trigger};
use std::ops::Range;
use v2_ecs::{Entity, Inactive, Pack, Packer, Parent, TransformComponent, Unpacker, World};
use v2_math::{DVec3, IVec3, Quat, Ray, Vec3};
use v2_world::{CHUNK_SIZE, ChunkPos, VoxelWorld, raycast_voxels};

/// Distance at which contacts are created before the surfaces meet.
const MARGIN: f32 = 0.02;
/// Width of the strip along block edges that is treated with care.
const LIP: f32 = 0.02;
/// Most poses that are looked at to tell whether a body really runs into something ahead.
const MAX_STOPS: usize = 16;
/// Largest first step of a static that counts as the start of a motion.
const NUDGE: f32 = 0.02;
/// How far behind the surface of a contact a body looks whether there really is something.
const PROBE: f32 = 2.0 * SLOP;
/// Depth up to which it is not sure that a body really runs into a surface.
const SCRATCH: f32 = 0.002;
/// How often the way out of the ground is looked for one block further.
const MAX_BURIED: usize = 8;
const SLEEP_SPEED: f32 = 0.08;
const SLEEP_TIME: f32 = 0.5;
const VOXELS: u64 = u64::MAX;
/// Greatest acceleration that a character gives to a body: 20 times that of its fall. With more
/// it would press light bodies into each other.
const PUSH: f32 = 400.0;
/// The same for statics that the game moves. It lifts 100 times the weight of the lowest body.
const LIFT: f32 = 2000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Static,
    Character,
    Dynamic,
}

v2_ecs::pack!(Kind [Static, Character, Dynamic]);

/// Why a contact may be none.
#[derive(Clone, Copy, PartialEq)]
enum Doubt {
    /// The body is about to run into it, so its way shows what it meets.
    Ahead,
    /// The body touches it, but does not move there. A little further on it would be in it.
    Beside,
}

#[derive(Clone, Copy, Debug)]
struct Proxy {
    entity: Entity,
    kind: Kind,
    /// Position of the object, which differs from the centre of mass when it has parts.
    origin: DVec3,
    pos: DVec3,
    rot: Quat,
    /// Principal axes in the middle of the step, as far as the spin alone turns them.
    half: Quat,
    mass: Mass,
    /// Range of its shapes in `Physics::pieces`.
    first: u32,
    end: u32,
    /// Largest distance from the centre of mass.
    radius: f32,
    /// Smallest inner radius of its shapes.
    core: f32,
    /// Half size of the bounds around the centre of mass.
    size: Vec3,
    /// The same, grown by this step's motion.
    reach: Vec3,
    /// Motion that the contact margin has to cover.
    travel: f32,
    /// The part of this step that a character has gone already.
    way: Vec3,
    /// Greatest force with which a character pushes.
    strength: f32,
    /// Static that has moved or sleeper that it has woken.
    lifts: bool,
    /// It comes near terrain that is not loaded, so nobody knows where it would go.
    held: bool,
    layers: Layers,
    rb: RigidBody,
    /// Pose that it has not left since it became still.
    rest: (DVec3, Quat),
    voxel_stamp: u64,
}

v2_ecs::pack!(Proxy {
    entity,
    kind,
    origin,
    pos,
    rot,
    half,
    mass,
    first,
    end,
    radius,
    core,
    size,
    reach,
    travel,
    way,
    strength,
    lifts,
    held,
    layers,
    rb,
    rest,
    voxel_stamp
});

impl Proxy {
    fn awake(&self) -> bool {
        self.kind == Kind::Dynamic && !self.rb.sleeping && !self.held
    }

    /// Whether this is a static that the game keeps moving.
    fn driven(&self) -> bool {
        self.kind == Kind::Static && self.travel > 0.0
    }

    /// Whether it wakes the sleepers that it touches.
    fn disturbs(&self) -> bool {
        let moving = self.kind != Kind::Static && !self.rb.sleeping && self.speed() > SLEEP_SPEED;
        (moving || self.lifts) && !self.held
    }

    fn speed(&self) -> f32 {
        self.rb.velocity.length() + self.rb.angular_velocity.length() * self.radius
    }

    /// Whether it has a speed but does not get anywhere, like a plank that rocks by a hair.
    fn trembles(&self) -> bool {
        let turned = rotation_vector(self.rot * self.rest.1.conjugate()).length();
        (self.pos - self.rest.0).length() as f32 + turned * self.radius < SLOP
    }

    fn overlaps(&self, other: &Self) -> bool {
        let d = other.pos - self.pos;
        let r = self.reach + other.reach;
        d.x.abs() <= r.x as f64 && d.y.abs() <= r.y as f64 && d.z.abs() <= r.z as f64
    }

    fn same_place(&self, other: &Self) -> bool {
        self.kind == other.kind && self.origin == other.origin && self.rot == other.rot
    }

    /// What makes a body that rests start to move.
    fn same_forces(&self, other: &Self) -> bool {
        let forces = |p: &Self| (p.rb.mass, p.rb.gravity_scale, p.rb.friction, p.layers);
        forces(self) == forces(other) && self.rb.flat == other.rb.flat
    }

    /// Speed and spin of a static that has come from here to a new pose in a step, and whether that
    /// is a motion. A jump to another place is none: it is much faster than the static was before
    /// and not repeated.
    fn motion(&self, (pos, rot): (DVec3, Quat), dt: f32) -> (Vec3, Vec3, bool) {
        let v = (pos - self.pos).as_vec3() / dt;
        let w = rotation_vector(rot * self.rot.conjugate()) / dt;
        let speed = |v: Vec3, w: Vec3| v.length() + w.length() * self.radius;
        let starts = speed(v, w) * dt < NUDGE;
        let goes_on = self.driven() && speed(v, w) < 4.0 * self.speed();
        let change = speed(v - self.rb.velocity, w - self.rb.angular_velocity);
        (v, w, starts || goes_on || change < 0.5 * speed(v, w))
    }

    /// Lets a static that moves go its way from the old place like a body, so that it carries what
    /// lies on it and pushes what it meets.
    fn drive(&mut self, old: &Self, sure: bool, dt: f32) {
        self.lifts = true;
        let (v, w, moves) = old.motion((self.pos, self.rot), dt);
        (self.rb.velocity, self.rb.angular_velocity) = (v, w);
        if moves || sure {
            (self.pos, self.rot) = (old.pos, old.rot);
            self.travel = self.speed() * dt;
            self.reach += Vec3::splat(self.travel);
        }
    }

    /// What counts for a piece on ground that has no surface of its own.
    fn material(&self, piece: &Piece) -> Material {
        piece.surface.unwrap_or(Material {
            friction: self.rb.friction,
            restitution: self.rb.restitution,
        })
    }

    /// Material of a contact between a piece of this body and one of `other`. A static with a
    /// surface decides alone how much things rub on it.
    fn against(&self, piece: &Piece, other: &Self, theirs: &Piece) -> Material {
        let own = self.material(piece);
        let (ground, friction): (_, fn(f32, f32) -> f32) = match other.kind {
            Kind::Dynamic => (Some(other.material(theirs)), f32::max),
            Kind::Static => (theirs.surface, |_, ground| ground),
            Kind::Character => (None, f32::max),
        };
        ground.map_or(own, |ground| Material {
            friction: friction(own.friction, ground.friction),
            restitution: own.restitution.max(ground.restitution),
        })
    }

    /// How far it falls from rest in a step. The way up counts below zero.
    fn fall(&self, dt: f32) -> f32 {
        let scale = self.gravity_scale(dt);
        fall(dt) * scale.abs().max(1.0) * scale.signum()
    }

    /// No body gets faster in one step than it can be at all.
    fn gravity_scale(&self, dt: f32) -> f32 {
        let most = MAX_SPEED / (GRAVITY.abs() * dt);
        self.rb.gravity_scale.clamp(-most, most)
    }

    fn range(&self) -> Range<usize> {
        self.first as usize..self.end as usize
    }

    /// The same body as seen from the static `ground`, which may move.
    fn seen_from(&self, ground: &Self, dt: f32) -> Self {
        let mut seen = *self;
        if ground.driven() {
            let d = (self.pos - ground.pos).as_vec3();
            seen.rb.velocity -= ground.rb.velocity + ground.rb.angular_velocity.cross(d);
            seen.rb.angular_velocity -= ground.rb.angular_velocity;
            seen.travel = seen.speed() * dt + self.fall(dt).abs();
        }
        seen
    }

    /// Whether it takes a closer look to tell that a piece is stopped by a contact. A body that
    /// slides over the seam between two parts of a floor comes to lie on the second one, whose
    /// edge must not stop it before. The points of the contact are given relative to `from`, seen
    /// from the body.
    fn doubts(&self, m: &Manifold, from: Vec3, piece: &Piece, dt: f32) -> Option<Doubt> {
        let (v, w) = (self.rb.velocity * dt, self.rb.angular_velocity * dt);
        let into = |p: &ContactPoint| {
            let way = (v + w.cross(p.pos + from)).dot(m.normal);
            way < -1e-4 && p.separation + way < SLOP
        };
        if m.depth() <= -SLOP {
            None
        } else if m.found().iter().any(into) {
            (self.stops(piece) <= MAX_STOPS).then_some(Doubt::Ahead)
        } else {
            Some(Doubt::Beside)
        }
    }

    /// Whether a piece gets by what is in doubt. `later` tells what it meets elsewhere.
    fn passes(
        &self,
        doubt: Doubt,
        m: &Manifold,
        piece: &Piece,
        dt: f32,
        later: impl Fn(Posed, Vec3) -> Option<Manifold>,
    ) -> bool {
        let met = |shift: Vec3, axes: &[Vec3; 3]| {
            let shape = &piece.shape;
            let fall = self.fall(dt);
            later(Posed { shape, axes }, shift)
                .is_some_and(|l| bears_out(m.normal, &l, piece, fall))
        };
        match doubt {
            Doubt::Ahead => !self.way(piece, dt).any(|(shift, axes)| met(shift, &axes)),
            Doubt::Beside => !met(behind(m, piece), &piece.axes),
        }
    }

    /// Number of poses to look at so that a piece cannot jump over anything between two of them.
    fn stops(&self, piece: &Piece) -> usize {
        ((self.travel.max(PROBE) / piece.shape.inner_radius()) as usize).saturating_add(1)
    }

    /// Where a piece comes along in this step if nothing stops it: shift and axes. A slow body
    /// needs longer until it can be told what it meets.
    fn way(&self, piece: &Piece, dt: f32) -> impl Iterator<Item = (Vec3, [Vec3; 3])> {
        let (v, w) = (self.rb.velocity, self.rb.angular_velocity);
        let (offset, axes, stops) = (piece.offset, piece.axes, self.stops(piece));
        let dt = dt * (PROBE / (self.speed() * dt)).max(1.0);
        (1..=stops).map(move |k| {
            let t = dt * k as f32 / stops as f32;
            let turn = spun(w, t);
            let shift = v * t + turn.rotate_vec3(offset) - offset;
            (shift, axes.map(|a| turn.rotate_vec3(a)))
        })
    }

    /// Brings the shapes and bounds in line with the rotation.
    fn place(&mut self, pieces: &mut [Piece]) {
        self.size = Vec3::ZERO;
        for piece in &mut pieces[self.range()] {
            piece.place(self.rot);
            self.size = self.size.max(piece.offset.abs() + piece.size);
        }
    }
}

/// Whether a contact that a piece has further on bears out the one with the normal `n` that seems
/// to lie ahead. Who only scratches an edge could just as well come to lie on it.
fn bears_out(n: Vec3, m: &Manifold, piece: &Piece, fall: f32) -> bool {
    let scratch = SCRATCH.min(0.5 * piece.shape.inner_radius());
    let least = match m.normal.dot(n) {
        // The same face. If the body does not reach it on its own, it can still fall on it.
        same if same > 1.0 - 1e-6 => (n.y * fall).max(0.0) - scratch,
        same if same > SAME => -scratch,
        _ => -SLOP,
    };
    m.depth() < least
}

/// Way of a piece into what it touches, far enough to tell whether there really is something, but
/// not through it.
fn behind(m: &Manifold, piece: &Piece) -> Vec3 {
    m.normal * -(m.depth().max(0.0) + PROBE.min(piece.shape.inner_radius()))
}

/// How something turns that has the spin `w` for the time `t`.
fn spun(w: Vec3, t: f32) -> Quat {
    Quat::from_axis_angle(w, t * w.length())
}

/// How far a body at rest falls in a step when its gravity is not scaled.
fn fall(dt: f32) -> f32 {
    GRAVITY.abs() * dt * dt
}

fn posed(piece: &Piece) -> Posed<'_> {
    Posed {
        shape: &piece.shape,
        axes: &piece.axes,
    }
}

/// Rigid body simulation of one world.
#[derive(Debug, Default)]
pub struct Physics {
    seen: Vec<Proxy>,
    seen_pieces: Vec<Piece>,
    cache: Vec<Cached>,
    proxies: Vec<Proxy>,
    pieces: Vec<Piece>,
    /// Objects carried by bodies, ordered by entity.
    attached: Vec<Attached>,
    old_attached: Vec<Attached>,
    pairs: Vec<(u32, u32)>,
    order: Vec<(f64, f64, u32)>,
    contacts: Vec<Contact>,
    bodies: Vec<Body>,
    finder: Finder,
    later: Finder,
    links: Vec<Link>,
    old_links: Vec<Link>,
    /// Proxies tied by a joint, which do not collide with each other.
    joined: Vec<(u32, u32)>,
    /// Bodies and the statics that they can run into, ordered by body.
    near: Vec<(u32, u32)>,
    /// Statics that a `Mover` has moved in this step.
    moved: Vec<Entity>,
}

impl Physics {
    /// Writes what the next step takes from this one. The rest is made anew in every step.
    pub fn pack(&self, to: &mut Packer) {
        self.seen.pack(to);
        self.seen_pieces.pack(to);
        self.cache.pack(to);
        self.attached.pack(to);
        self.links.pack(to);
    }

    /// Reads it again for a world with the same objects, whose mesh colliders have their geometry.
    pub fn unpack(from: &mut Unpacker, world: &World) -> Option<Self> {
        let mut physics = Self {
            seen: from.read()?,
            seen_pieces: from.read()?,
            cache: from.read()?,
            attached: from.read()?,
            links: from.read()?,
            ..Self::default()
        };
        for piece in &mut physics.seen_pieces {
            if let Shape::Mesh { mesh, .. } = &mut piece.shape
                && let Some(known) = world.get::<CollisionMesh>(piece.entity)
            {
                mesh.clone_from(&known.0);
            }
        }
        // Everything is looked up by halves, and the pieces by their places.
        let has_pieces = |p: &Proxy| physics.seen_pieces.get(p.range()).is_some();
        let is_sound = physics.seen.iter().all(has_pieces)
            && physics.seen.is_sorted_by_key(|p| p.entity)
            && physics.cache.is_sorted_by_key(Cached::key)
            && physics.attached.is_sorted_by_key(|a| a.entity)
            && physics.links.is_sorted_by_key(|l| l.owner);
        is_sound.then_some(physics)
    }

    pub fn step(&mut self, world: &mut World, voxels: &VoxelWorld, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        if dt == 0.0 {
            return;
        }
        self.moved = step_movers(world, voxels, dt, |e| self.ground(e).is_some());
        let walkers = step_characters(world, voxels, dt, |e, to| self.motion(e, to, dt));

        self.gather(world, voxels, &walkers, dt);
        self.gather_joints(world);
        self.wake_disturbed(voxels, dt);
        self.wake_joined();
        self.find_pairs();
        while self.wake_hit() {
            self.wake_joined();
            self.find_pairs();
        }
        self.build_bodies(dt);
        self.build_contacts(voxels, dt);
        self.attach_joints(dt);
        solve(&mut self.bodies, &mut self.contacts, &mut self.links, dt);
        self.finish(world, voxels, dt);
    }

    /// A static as it was in the last step.
    fn ground(&self, entity: Entity) -> Option<&Proxy> {
        let i = self.seen.binary_search_by_key(&entity, |p| p.entity).ok()?;
        Some(&self.seen[i]).filter(|p| p.kind == Kind::Static)
    }

    /// Pose from which a static has moved to the new one in this step, if that was a motion.
    fn motion(&self, entity: Entity, (pos, rot): (DVec3, Quat), dt: f32) -> Option<(DVec3, Quat)> {
        let old = self.ground(entity)?;
        if (pos, rot) == (old.origin, old.rot) {
            return None;
        }
        let middle = pos + rot.rotate_vec3(old.mass.center).as_dvec3();
        let sure = self.moved.binary_search(&entity).is_ok();
        (sure || old.motion((middle, rot), dt).2).then_some((old.origin, old.rot))
    }

    fn gather(&mut self, world: &World, voxels: &VoxelWorld, walkers: &[Walker], dt: f32) {
        self.proxies.clear();
        self.pieces.clear();
        std::mem::swap(&mut self.attached, &mut self.old_attached);
        self.attached = Attached::collect(world, &self.old_attached);
        let mut parts: Vec<(Entity, Piece)> = Vec::new();
        for a in &self.attached {
            let scale = world.get::<TransformComponent>(a.entity).map(|t| t.scale);
            if let Some((shape, _)) = scale.and_then(|s| Shape::solid(world, a.entity, s))
                && !shape.is_mesh()
            {
                let piece = Piece::new(a.entity, shape, a.at, a.turn);
                parts.push((a.body, piece.with_surface(world)));
            }
        }
        parts.sort_unstable_by_key(|(body, piece)| (*body, piece.entity));
        let parts_of = |body: Entity| {
            let start = parts.partition_point(|p| p.0 < body);
            let len = parts[start..].partition_point(|p| p.0 == body);
            &parts[start..start + len]
        };
        for group in parts.chunk_by(|a, b| a.0 == b.0) {
            let body = group[0].0;
            // A body with a collider of its own comes up below.
            if let (Some(tr), Some(&rb)) = (world.get(body), world.get::<RigidBody>(body))
                && usable(tr, rb)
                && Shape::solid(world, body, tr.scale).is_none()
            {
                self.push(world, body, Kind::Dynamic, None, group, tr, rb, dt);
            }
        }
        for (entity, tr, shape, is_static) in colliders(world) {
            if self.part(entity).is_some() {
                continue;
            }
            let (kind, rb) = match world.get::<RigidBody>(entity) {
                _ if is_static => (Kind::Static, RigidBody::default()),
                Some(&rb) if usable(tr, rb) => (Kind::Dynamic, rb),
                _ => continue,
            };
            let center = shape.center();
            let own = Piece::new(entity, shape, center, Quat::IDENTITY).with_surface(world);
            self.push(world, entity, kind, Some(own), parts_of(entity), tr, rb, dt);
        }
        for walker in walkers {
            let entity = walker.entity;
            let (Some(tr), Some(cc)) = (
                world.get::<TransformComponent>(entity),
                world.get::<CharacterController>(entity),
            ) else {
                continue;
            };
            let rb = RigidBody {
                velocity: walker.push,
                ..RigidBody::default()
            };
            let shape = Shape::Box(cc.half_extents);
            let own = Piece::new(entity, shape, Vec3::ZERO, Quat::IDENTITY);
            let upright = TransformComponent::from_position(tr.position);
            let kind = Kind::Character;
            self.push(world, entity, kind, Some(own), &[], &upright, rb, dt);
            if let Some(p) = self.proxies.last_mut() {
                (p.way, p.strength) = (walker.way, walker.strength);
            }
        }
        if voxels.window().is_some() {
            for p in self.proxies.iter_mut().filter(|p| p.kind == Kind::Dynamic) {
                p.held = !is_loaded(voxels, p.pos, p.reach);
            }
        }
        // Results must not depend on the order of component storage.
        self.proxies.sort_unstable_by_key(|p| p.entity);
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        world: &World,
        entity: Entity,
        kind: Kind,
        own: Option<Piece>,
        parts: &[(Entity, Piece)],
        tr: &TransformComponent,
        mut rb: RigidBody,
        dt: f32,
    ) {
        let first = self.pieces.len();
        self.pieces.extend(own);
        self.pieces.extend(parts.iter().map(|p| p.1.clone()));
        let pieces = &mut self.pieces[first..];
        let (mut mass, mut rotation) = (Mass::of(pieces, rb.mass), tr.rotation);
        if rb.flat {
            (rb.velocity.z, rb.angular_velocity.x, rb.angular_velocity.y) = (0.0, 0.0, 0.0);
            (mass, rotation) = (mass.flat(), about_z(rotation));
            rb.sleeping &= rotation == tr.rotation;
        }
        rb.velocity = limited(rb.velocity, MAX_SPEED);
        rb.angular_velocity = limited(rb.angular_velocity, MAX_SPIN);
        let (mut radius, mut core) = (0.0f32, f32::MAX);
        for piece in pieces {
            piece.at -= mass.center;
            radius = radius.max(piece.at.length() + piece.shape.outer_radius());
            core = core.min(piece.shape.inner_radius());
        }
        // The velocity is that of the centre of mass, which moves when parts come and go.
        if rb.angular_velocity != Vec3::ZERO
            && let Ok(i) = self.seen.binary_search_by_key(&entity, |o| o.entity)
            && self.seen[i].kind == kind
        {
            let shift = mass.center - self.seen[i].mass.center;
            rb.velocity += rb.angular_velocity.cross(rotation.rotate_vec3(shift));
        }
        let pos = tr.position + rotation.rotate_vec3(mass.center).as_dvec3();
        let layers = Layers::of(world, entity);
        let mut p = Proxy {
            entity,
            kind,
            origin: tr.position,
            pos,
            rot: rotation,
            half: rotation * mass.turn,
            mass,
            first: first as u32,
            end: self.pieces.len() as u32,
            radius,
            core,
            size: Vec3::ZERO,
            reach: Vec3::ZERO,
            travel: 0.0,
            way: Vec3::ZERO,
            strength: 0.0,
            lifts: false,
            held: false,
            layers,
            rb,
            rest: (pos, rotation),
            voxel_stamp: 0,
        };
        p.place(&mut self.pieces);
        p.reach = p.size + Vec3::splat(MARGIN);
        if kind != Kind::Static && !rb.sleeping {
            p.travel = p.speed() * dt + p.fall(dt).abs();
            // The spin changes on the way there. Fast tumbling sticks would lose their momentum if
            // that were not repeated.
            let (start, mut w) = (p.half, rb.angular_velocity);
            for _ in 0..if w.length() < 2.0 { 1 } else { 4 } {
                let turn = spun(w, 0.5 * dt);
                p.half = turn * start;
                w = carry(rb.angular_velocity, start, p.half, p.mass.inv_inertia);
            }
            p.reach += Vec3::splat(p.travel);
        }
        self.proxies.push(p);
    }

    /// Wakes bodies that were pushed or moved from outside, and everything around a collider
    /// that appeared, disappeared or changed.
    fn wake_disturbed(&mut self, voxels: &VoxelWorld, dt: f32) {
        if self.seen.is_empty() {
            for p in self.proxies.iter_mut().filter(|p| p.rb.sleeping) {
                p.voxel_stamp = voxel_stamp(voxels, p);
            }
            return;
        }
        let mut changed: Vec<Proxy> = Vec::new();
        let mut old = self.seen.iter().peekable();
        for p in &mut self.proxies {
            while let Some(gone) = old.next_if(|o| o.entity < p.entity) {
                changed.push(*gone);
            }
            let before = old.next_if(|o| o.entity == p.entity);
            if p.kind == Kind::Character {
                // What sleeps on it notices when the game takes it away or makes it smaller.
                let from = p.pos - p.way.as_dvec3();
                let stays = |o: &&Proxy| {
                    let stays = (from - o.pos).length() < 1e-3 && o.layers == p.layers;
                    stays && (p.size - o.size).length() < 1e-3
                };
                changed.extend(before.filter(|o| !stays(o)));
                // However slowly it goes, from time to time what sleeps on it has to come along.
                p.rest = before.map_or(p.rest, |o| o.rest);
                if (p.pos - p.rest.0).length() > 0.01 {
                    p.rest.0 = p.pos;
                    p.lifts = true;
                }
                continue;
            }
            match before {
                Some(o)
                    if o.same_place(p) && o.same_forces(p) && {
                        let (a, b) = (&self.seen_pieces[o.range()], &self.pieces[p.range()]);
                        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.same(b))
                    } =>
                {
                    (p.rest, p.voxel_stamp) = (o.rest, o.voxel_stamp);
                    let is_new = || voxel_stamp(voxels, p) != o.voxel_stamp;
                    if p.rb.sleeping && (p.speed() > 0.0 || is_new()) {
                        wake(p);
                    }
                }
                _ => {
                    if let Some(o) = before.filter(|o| [o.kind, p.kind] == [Kind::Static; 2]) {
                        p.drive(o, self.moved.binary_search(&p.entity).is_ok(), dt);
                        p.place(&mut self.pieces);
                    }
                    if !p.driven() {
                        changed.extend(before);
                        changed.push(*p);
                    }
                    wake(p);
                }
            }
        }
        changed.extend(old);
        for p in self.proxies.iter_mut().filter(|p| p.rb.sleeping) {
            let near = changed.iter().filter(|c| c.overlaps(p));
            if let Some(lifts) = near.map(|c| c.lifts).max() {
                wake(p);
                p.lifts = lifts;
            }
        }
    }

    fn proxy(&self, entity: Entity) -> Option<usize> {
        let found = self.proxies.binary_search_by_key(&entity, |p| p.entity);
        found.ok()
    }

    fn part(&self, entity: Entity) -> Option<&Attached> {
        Attached::find(&self.attached, entity)
    }

    /// Body that an object belongs to, as itself or as a part.
    fn carrier(&self, entity: Entity) -> Option<usize> {
        self.proxy(self.part(entity).map_or(entity, |a| a.body))
    }

    /// Pose of an object in the frame of its body, relative to the centre of mass.
    fn frame_in(&self, body: usize, entity: Entity) -> (Vec3, Quat) {
        let part = self.part(entity);
        let (at, turn) = part.map_or((Vec3::ZERO, Quat::IDENTITY), |a| (a.at, a.turn));
        (at - self.proxies[body].mass.center, turn)
    }

    /// Reads the joints and wakes the bodies of those that were added, removed, edited or whose
    /// immovable end was moved.
    fn gather_joints(&mut self, world: &World) {
        std::mem::swap(&mut self.links, &mut self.old_links);
        let mut links = std::mem::take(&mut self.links);
        Link::collect(world, &mut links);
        let mut disturbed: Vec<Entity> = Vec::new();
        self.joined.clear();
        let old_links = std::mem::take(&mut self.old_links);
        let mut old = old_links.iter().peekable();
        for l in &mut links {
            while let Some(gone) = old.next_if(|o| o.owner < l.owner) {
                disturbed.extend(gone.ends.map(|e| e.entity));
            }
            let before = old.next_if(|o| o.owner == l.owner);
            let ends = l.ends.map(|e| self.carrier(e.entity));
            if let [Some(a), Some(b)] = ends {
                self.joined.push((a.min(b) as u32, a.max(b) as u32));
            }
            if let Some(o) = before {
                l.continue_from(o);
                l.driven = (0..2).any(|i| {
                    let body = ends[i].is_some_and(|p| self.proxies[p].kind == Kind::Dynamic);
                    !body && l.ends[i] != o.ends[i]
                });
            }
            // The object that holds the joint may have been moved in its body or left it.
            let old_places = l.ends.map(|e| Attached::find(&self.old_attached, e.entity));
            let places = l.ends.map(|e| self.part(e.entity));
            let replaced = (0..2).any(|i| match (places[i], old_places[i]) {
                (Some(new), Some(old)) => !new.same(old),
                (new, old) => new.is_some() != old.is_some(),
            });
            if replaced || l.driven || before.is_none_or(|o| o.joint != l.joint || l.reattached(o))
            {
                disturbed.extend(old_places.iter().flatten().map(|a| a.body));
                disturbed.extend(l.ends.map(|e| e.entity));
                disturbed.extend(before.map(|o| o.ends[0].entity));
            }
        }
        disturbed.extend(old.flat_map(|o| o.ends.map(|e| e.entity)));
        // Bodies that were saved asleep stay asleep in the first step.
        if !self.seen.is_empty() {
            for entity in disturbed {
                if let Some(i) = self.carrier(entity) {
                    wake(&mut self.proxies[i]);
                }
            }
        }
        self.joined.sort_unstable();
        (self.links, self.old_links) = (links, old_links);
    }

    /// Joined bodies are either all awake or all asleep.
    fn wake_joined(&mut self) {
        if self.joined.is_empty() {
            return;
        }
        let mut root: Vec<usize> = (0..self.proxies.len()).collect();
        let dynamic = |i: u32| self.proxies[i as usize].kind == Kind::Dynamic;
        for &(a, b) in self.joined.iter().filter(|p| dynamic(p.0) && dynamic(p.1)) {
            unite(&mut root, a as usize, b as usize);
        }
        let mut awake = vec![false; root.len()];
        for i in 0..root.len() {
            awake[find(&mut root, i)] |= self.proxies[i].awake();
        }
        for i in 0..root.len() {
            if self.proxies[i].rb.sleeping && awake[find(&mut root, i)] {
                wake(&mut self.proxies[i]);
            }
        }
    }

    /// Finds the bodies of every joint. An end without a rigid body gets one of its own, which
    /// moves along with it.
    fn attach_joints(&mut self, dt: f32) {
        for i in 0..self.links.len() {
            let mut link = self.links[i];
            let ends = link.ends.map(|e| self.carrier(e.entity));
            let character = |&&p: &&usize| self.proxies[p].kind == Kind::Character;
            if let Some(&p) = ends.iter().flatten().find(character) {
                link.strength = self.proxies[p].strength;
            }
            let ends = ends.map(|p| p.filter(|&p| self.proxies[p].kind == Kind::Dynamic));
            let awake = ends.iter().flatten().any(|&p| self.proxies[p].awake());
            // Parts of one body cannot move apart.
            if !awake || ends[0] == ends[1] {
                continue;
            }
            let old = self
                .old_links
                .binary_search_by_key(&link.owner, |l| l.owner);
            let old = old.ok().map(|o| self.old_links[o].ends);
            let (mut bodies, mut origins) = ([0; 2], [DVec3::ZERO; 2]);
            let mut frames = [(Vec3::ZERO, Quat::IDENTITY); 2];
            for side in 0..2 {
                (bodies[side], origins[side]) = match ends[side] {
                    Some(p) => {
                        frames[side] = self.frame_in(p, link.ends[side].entity);
                        (p, self.proxies[p].pos)
                    }
                    None => {
                        let before = old.as_ref().map(|o| &o[side]);
                        let before = before.filter(|o| o.entity == link.ends[side].entity);
                        let (origin, body) = link.driven_body(side, before, dt);
                        self.bodies.push(body);
                        (self.bodies.len() - 1, origin)
                    }
                };
            }
            let flat = |p: &usize| self.proxies[*p].rb.flat;
            link.flat = ends.iter().flatten().any(flat);
            link.attach(bodies, origins, frames);
            self.links[i] = link;
        }
    }

    /// Sweep along the axis on which the colliders are spread the most.
    fn find_pairs(&mut self) {
        self.pairs.clear();
        self.order.clear();
        let axis = widest_axis(self.proxies.iter().map(|p| p.pos));
        for (i, p) in self.proxies.iter().enumerate() {
            let (x, r) = (p.pos.to_array()[axis], p.reach.to_array()[axis] as f64);
            self.order.push((x - r, x + r, i as u32));
        }
        self.order
            .sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        // Two things that are not bodies never make a pair, and most are walls and floors.
        let moves = |o: &&(f64, f64, u32)| self.proxies[o.2 as usize].kind == Kind::Dynamic;
        let bodies: Vec<_> = self.order.iter().filter(moves).copied().collect();
        let mut before = 0;
        for (i, &(_, max, pi)) in self.order.iter().enumerate() {
            let a = &self.proxies[pi as usize];
            let others = if a.kind == Kind::Dynamic {
                before += 1;
                &self.order[i + 1..]
            } else {
                &bodies[before..]
            };
            for &(min, _, pj) in others {
                if min > max {
                    break;
                }
                let b = &self.proxies[pj as usize];
                // Something here has to be able to move, or to be woken by a character.
                let relevant = a.awake() || b.awake() || a.disturbs() || b.disturbs();
                let pair = (pi.min(pj), pi.max(pj));
                let relevant = relevant && a.layers.interacts(b.layers);
                if relevant && a.overlaps(b) && self.joined.binary_search(&pair).is_err() {
                    self.pairs.push(pair);
                }
            }
        }
        self.pairs.sort_unstable();
    }

    /// What lies on a static that moves wakes up as a whole. Otherwise the lowest body would be
    /// squeezed between that and those that still sleep.
    fn wake_hit(&mut self) -> bool {
        let mut woken = false;
        for &(a, b) in &self.pairs {
            for (x, y) in [(a as usize, b as usize), (b as usize, a as usize)] {
                if self.proxies[x].disturbs() && self.proxies[y].rb.sleeping && self.may_touch(x, y)
                {
                    wake(&mut self.proxies[y]);
                    self.proxies[y].lifts = self.proxies[x].lifts;
                    woken = true;
                }
            }
        }
        woken
    }

    /// Whether anything of a mesh comes near a body. Most of what is within its bounds may be air.
    fn may_touch(&self, ground: usize, body: usize) -> bool {
        let (g, p) = (&self.proxies[ground], &self.proxies[body]);
        let mut shapes = self.pieces[g.range()].iter();
        shapes.any(|piece| {
            let Shape::Mesh { mesh, scale, .. } = &piece.shape else {
                return true;
            };
            let d = (p.pos - g.pos).as_vec3() - piece.offset;
            let reach = p.reach + Vec3::splat(g.travel + MARGIN);
            mesh.meets((*scale, &piece.axes), d, reach)
        })
    }

    fn build_bodies(&mut self, dt: f32) {
        self.bodies.clear();
        for p in &self.proxies {
            let mut body = Body {
                rot: p.rot,
                ..Body::default()
            };
            if p.kind == Kind::Character || p.driven() {
                (body.v, body.w) = (p.rb.velocity, p.rb.angular_velocity);
                body.half = spun(body.w, 0.5 * dt);
            } else if p.awake() {
                let (inv, frame) = (p.mass.inv_inertia, p.rot * p.mass.turn);
                body.inv_mass = 1.0 / p.rb.mass;
                body.half = p.half * frame.conjugate();
                body.inv_inertia = tensor(&axes_of(p.half), inv);
                body.v = p.rb.velocity;
                body.w = carry(p.rb.angular_velocity, frame, p.half, inv);
                body.gravity = Vec3::Y * (GRAVITY * p.gravity_scale(dt));
                body.linear_damping = p.rb.linear_damping;
                body.angular_damping = p.rb.angular_damping;
                body.flat = p.rb.flat;
            }
            self.bodies.push(body);
        }
        // This body stands for all voxels. Immovable ends of joints follow it.
        self.bodies.push(Body::default());
    }

    fn build_contacts(&mut self, voxels: &VoxelWorld, dt: f32) {
        self.contacts.clear();
        let deep = |m: &Manifold, piece: &Piece| m.depth() < -0.5 * piece.shape.inner_radius();
        let mut grounds = Vec::new();
        for &(i, j) in &self.pairs {
            // What cannot move comes first.
            let fixed = self.proxies[j as usize].kind != Kind::Dynamic;
            let (i, j) = if fixed { (j, i) } else { (i, j) };
            let (a, b) = (&self.proxies[i as usize], &self.proxies[j as usize]);
            if self.pieces[a.first as usize].shape.is_mesh() {
                grounds.push((i, j));
                continue;
            }
            let d = (b.pos - a.pos).as_vec3();
            let margin = MARGIN + a.travel + b.travel;
            let flat = a.rb.flat || b.rb.flat;
            // Nothing beside its plane can ever come in the way of a flat body.
            let across = if flat { -SLOP } else { margin };
            let first = self.contacts.len();
            let seen = b.seen_from(a, dt);
            for pa in &self.pieces[a.range()] {
                for pb in &self.pieces[b.range()] {
                    let between = d + pb.offset - pa.offset;
                    let gap = between.abs() - pa.size - pb.size;
                    if gap.x.max(gap.y) > margin || gap.z > across {
                        continue;
                    }
                    let m = collide(posed(pa), posed(pb), between, margin);
                    let Some(mut m) = level(m, flat) else {
                        continue;
                    };
                    for point in &mut m.points[..m.count] {
                        point.pos += pa.offset;
                    }
                    let later = |pose: Posed, shift| {
                        collide(posed(pa), pose, between + shift, b.fall(dt).abs())
                    };
                    // What carried a load in the last step lies there and is no seam ahead.
                    if a.kind == Kind::Static
                        && let Some(doubt) = seen.doubts(&m, -d, pb, dt)
                        && !pressed(&self.cache, (pa.id(), pb.id()), m.normal)
                        && seen.passes(doubt, &m, pb, dt, later)
                    {
                        continue;
                    }
                    self.bodies[j as usize].deep |= a.kind == Kind::Static && deep(&m, pb);
                    let contact = Contact::new(
                        (i as usize, j as usize),
                        (pa.id(), pb.id()),
                        &m,
                        d,
                        [pa.shape.round(), pb.shape.round()],
                        b.against(pb, a, pa),
                        &self.bodies,
                        0.2 * pa.shape.inner_radius().min(pb.shape.inner_radius()),
                        &self.cache,
                    );
                    if a.kind == Kind::Character {
                        let ground = self.proxies.len();
                        self.contacts.extend(contact.split(ground, &self.bodies));
                    } else {
                        self.contacts.push(contact);
                    }
                }
            }
            if a.kind == Kind::Character {
                let force = a.strength.min(PUSH * b.rb.mass);
                Contact::limit(&mut self.contacts[first..], force, dt);
            } else if a.driven() {
                Contact::limit(&mut self.contacts[first..], LIFT * b.rb.mass, dt);
            }
            let shared = self.contacts.len() > first + 1;
            for contact in &mut self.contacts[first..] {
                contact.shared = shared;
            }
        }
        // Immovable ground goes last, so that its answer is the final one.
        for (ground, body) in grounds {
            let first = self.contacts.len();
            let (ground, body) = (ground as usize, body as usize);
            let (g, p) = (&self.proxies[ground], &self.proxies[body]);
            let (seen, fall) = (p.seen_from(g, dt), p.fall(dt));
            let mesh = &self.pieces[g.first as usize];
            let ways = [body, ground].map(|i| self.bodies[i].v * dt);
            let motion = ways[0] - ways[1];
            let margin = MARGIN + p.travel + g.travel - ways[0].length() - ways[1].length();
            let between = (p.pos - g.pos).as_vec3();
            // Only when the mesh turns it matters how far its centre is.
            let arm = if g.driven() { between } else { Vec3::ZERO };
            for piece in &self.pieces[p.range()] {
                let d = between + piece.offset;
                let found = self
                    .finder
                    .touch(posed(mesh), posed(piece), d, motion, margin);
                for m in found.iter_mut().filter(|_| p.rb.flat) {
                    match m.leveled() {
                        Some(level) => *m = level,
                        None => m.count = 0,
                    }
                }
                for m in found.iter_mut() {
                    self.bodies[body].deep |= deep(m, piece);
                    for point in &mut m.points[..m.count] {
                        point.pos += piece.offset + arm;
                    }
                }
                // One bit for each contact that nothing bears out so far.
                let (mut open, mut ahead) = (0u64, 0u64);
                for (i, m) in found.iter().enumerate().take(64) {
                    let Some(doubt) = seen.doubts(m, -arm, piece, dt) else {
                        continue;
                    };
                    if pressed(&self.cache, (mesh.id(), piece.id()), m.normal) {
                        continue;
                    }
                    if doubt == Doubt::Ahead {
                        ahead |= 1 << i;
                        continue;
                    }
                    let later = &mut self.later;
                    let at = d + behind(m, piece);
                    let later = later.touch(posed(mesh), posed(piece), at, Vec3::ZERO, fall.abs());
                    let met = later
                        .iter()
                        .any(|later| bears_out(m.normal, later, piece, fall));
                    open |= (!met as u64) << i;
                }
                if ahead != 0 {
                    for (shift, axes) in seen.way(piece, dt) {
                        let (shape, axes) = (&piece.shape, &axes);
                        let shape = Posed { shape, axes };
                        let later = &mut self.later;
                        let later =
                            later.touch(posed(mesh), shape, d + shift, Vec3::ZERO, fall.abs());
                        for (i, m) in found.iter().enumerate().take(64) {
                            let met = later
                                .iter()
                                .any(|later| bears_out(m.normal, later, piece, fall));
                            ahead &= !((met as u64) << i);
                        }
                    }
                    open |= ahead;
                }
                for (i, m) in found.iter().enumerate() {
                    if m.count == 0 || i < 64 && open >> i & 1 == 1 {
                        continue;
                    }
                    self.contacts.push(Contact::new(
                        (ground, body),
                        (mesh.id(), piece.id()),
                        m,
                        arm,
                        [None, piece.shape.round()],
                        p.against(piece, g, mesh),
                        &self.bodies,
                        0.2 * piece.shape.inner_radius(),
                        &self.cache,
                    ));
                }
            }
            if g.driven() {
                Contact::limit(&mut self.contacts[first..], LIFT * p.rb.mass, dt);
            }
        }
        let mut blocks = Vec::new();
        let awake = self.proxies.iter().enumerate().filter(|(_, p)| p.awake());
        for (i, p, piece) in
            awake.flat_map(|(i, p)| self.pieces[p.range()].iter().map(move |x| (i, p, x)))
        {
            let at = p.pos + piece.offset.as_dvec3();
            let margin = MARGIN + p.travel;
            solid_boxes(voxels, at, piece.size + Vec3::splat(margin), &mut blocks);
            for &found in &blocks {
                let Some((m, half, d)) = touch_blocks(voxels, found, at, piece, margin) else {
                    continue;
                };
                let Some(m) = level(Some(m), p.rb.flat) else {
                    continue;
                };
                let block = Posed {
                    shape: &Shape::Box(half),
                    axes: &UNIT,
                };
                let later = |pose: Posed, shift| collide(block, pose, d + shift, p.fall(dt).abs());
                if let Some(doubt) = p.doubts(&m, piece.offset - d, piece, dt)
                    && !pressed(&self.cache, (VOXELS, piece.id()), m.normal)
                    && p.passes(doubt, &m, piece, dt, later)
                {
                    continue;
                }
                self.bodies[i].deep |= deep(&m, piece);
                self.contacts.push(Contact::new(
                    (self.proxies.len(), i),
                    (VOXELS, piece.id()),
                    &m,
                    d - piece.offset,
                    [None, piece.shape.round()],
                    p.material(piece),
                    &self.bodies,
                    0.2 * piece.shape.inner_radius(),
                    &self.cache,
                ));
            }
        }
        // What presses bodies against a wall must not win.
        if self.proxies.iter().any(Proxy::driven) {
            let driven = |i: usize| self.proxies.get(i).is_some_and(Proxy::driven);
            self.contacts.sort_by_key(|c| !driven(c.a));
        }
    }

    fn finish(&mut self, world: &mut World, voxels: &VoxelWorld, dt: f32) {
        // Bodies that touch or are joined fall asleep together.
        let mut root: Vec<usize> = (0..self.proxies.len()).collect();
        // One more for the voxels, which can be on either side of a contact.
        let mut grounded = vec![false; self.bodies.len()];
        for c in self.contacts.iter().filter(|c| c.touching) {
            if c.normal.y > 0.7 {
                grounded[c.b] = true;
            } else if c.normal.y < -0.7 {
                grounded[c.a] = true;
            }
            if self.bodies[c.a].inv_mass > 0.0 && self.bodies[c.b].inv_mass > 0.0 {
                unite(&mut root, c.a, c.b);
            }
        }
        let mut busy = vec![false; self.bodies.len()];
        for l in self.links.iter().filter(|l| l.active) {
            let [a, b] = l.bodies;
            if self.bodies[a].inv_mass > 0.0 && self.bodies[b].inv_mass > 0.0 {
                unite(&mut root, a, b);
            }
            let gained = l.bodies.map(|i| match self.proxies.get(i) {
                Some(p) if p.awake() => (self.bodies[i].v - p.rb.velocity).length() / dt,
                _ => 0.0,
            });
            if l.busy(&self.bodies, gained[0].max(gained[1])) {
                (busy[a], busy[b]) = (true, true);
            }
        }
        // What rests on a character that walks or on a body that a joint moves has to follow it,
        // however slow it is.
        for c in self.contacts.iter().filter(|c| c.touching) {
            let walks = |p: &Proxy| p.kind == Kind::Character && p.way.length() > 1e-5;
            busy[c.b] |= self.proxies.get(c.a).is_some_and(walks);
        }
        for i in 0..self.proxies.len() {
            busy[find(&mut root, i)] |= busy[i];
        }
        let mut carried = Vec::new();
        for c in self.contacts.iter().filter(|c| c.touching) {
            for (i, j) in [(c.a, c.b), (c.b, c.a)] {
                let sleeper = self.proxies.get(j).is_some_and(|p| p.rb.sleeping);
                if sleeper && i < self.proxies.len() && busy[find(&mut root, i)] {
                    carried.push(self.proxies[j].entity);
                }
            }
        }
        let has_zones = world.iter::<Trigger>().next().is_some();
        let start = |p: &Proxy| (p.pos - p.way.as_dvec3(), p.rot);
        let starts: Vec<_> = match has_zones {
            true => self.proxies.iter().map(start).collect(),
            false => Vec::new(),
        };
        self.near.clear();
        for &(i, j) in &self.pairs {
            let ways = [(i, j), (j, i)].into_iter();
            let fixed = |j: u32| self.proxies[j as usize].kind == Kind::Static;
            self.near.extend(ways.filter(|&(_, j)| fixed(j)));
        }
        self.near.sort_unstable();
        for i in (0..self.proxies.len()).filter(|&i| self.proxies[i].awake()) {
            self.bodies[i].moved = self.sweep(i, voxels);
        }
        self.keep_sides(voxels, dt);
        let mut still = vec![f32::MAX; self.proxies.len()];
        for (i, &grounded) in grounded[..self.proxies.len()].iter().enumerate() {
            if self.proxies[i].awake() {
                self.integrate(i);
                // A body that is being pulled into place moves without having a speed.
                let shift = self.bodies[i].moved.length() / dt;
                let p = &mut self.proxies[i];
                p.rb.grounded = grounded;
                let calm = p.speed().max(shift) < SLEEP_SPEED || p.trembles();
                if calm && !busy[i] {
                    p.rb.still_time += dt;
                } else {
                    (p.rb.still_time, p.rest) = (0.0, (p.pos, p.rot));
                }
                let r = find(&mut root, i);
                still[r] = still[r].min(p.rb.still_time);
            } else if self.proxies[i].driven() {
                self.integrate(i);
            }
        }
        for i in 0..self.attached.len() {
            let mut part = self.attached[i];
            if let Some(p) = self.proxy(part.body).map(|p| &self.proxies[p])
                && p.awake()
            {
                let mut tr = TransformComponent::from_position(p.origin);
                tr.rotation = p.rot;
                part.follow(world, &tr);
                self.attached[i] = part;
            }
        }
        for i in 0..self.proxies.len() {
            if !self.proxies[i].awake() {
                continue;
            }
            let asleep = still[find(&mut root, i)] >= SLEEP_TIME;
            let p = &mut self.proxies[i];
            if asleep {
                p.rb.sleeping = true;
                p.rb.velocity = Vec3::ZERO;
                p.rb.angular_velocity = Vec3::ZERO;
                p.reach = p.size + Vec3::splat(MARGIN);
                p.voxel_stamp = voxel_stamp(voxels, p);
            }
            if let Some(tr) = world.get_mut::<TransformComponent>(p.entity) {
                (tr.position, tr.rotation) = (p.origin, p.rot);
            }
            if let Some(rb) = world.get_mut::<RigidBody>(p.entity) {
                *rb = p.rb;
            }
        }
        for entity in carried {
            if let Some(i) = self.proxy(entity) {
                wake(&mut self.proxies[i]);
                if let Some(rb) = world.get_mut::<RigidBody>(entity) {
                    *rb = self.proxies[i].rb;
                }
            }
        }
        if has_zones {
            self.watch_zones(world, &starts);
        }
        self.cache.clear();
        for c in &self.contacts {
            self.cache.extend(c.cache(&self.bodies));
        }
        self.cache.sort_by_key(Cached::key);
        std::mem::swap(&mut self.seen, &mut self.proxies);
        std::mem::swap(&mut self.seen_pieces, &mut self.pieces);
    }

    /// Reports to the zones who is there. `starts` are the poses from before the step.
    fn watch_zones(&self, world: &mut World, starts: &[(DVec3, Quat)]) {
        let visitors: Vec<bool> = (self.proxies.iter())
            .map(|p| p.kind != Kind::Static || world.has::<RigidBody>(p.entity))
            .collect();
        let pieces = (0..self.proxies.len())
            .filter(|&i| visitors[i])
            .flat_map(|i| {
                let (p, (pos, rot)) = (&self.proxies[i], starts[i]);
                self.pieces[p.range()].iter().map(move |piece| Moving {
                    owner: p.entity,
                    layers: p.layers,
                    shape: piece.shape.clone(),
                    axes: piece.axes,
                    from: pos + rot.rotate_vec3(piece.at).as_dvec3(),
                    to: p.pos + piece.offset.as_dvec3(),
                })
            });
        let zone = |entity: Entity| {
            if world.has::<Inactive>(entity) {
                return None;
            }
            let tr = world.get::<TransformComponent>(entity)?;
            let (mut shape, _) = Shape::of(world, entity, tr.scale)?;
            let to = middle(tr, &shape);
            if let Shape::Mesh { mesh, scale, .. } = shape {
                shape = Shape::Box(mesh.half * scale.abs());
            }
            let owner = self.part(entity).map_or(entity, |a| a.body);
            // The same place in the body before the step.
            let from = self.proxy(owner).map_or(to, |i| {
                let (p, (pos, rot)) = (&self.proxies[i], starts[i]);
                let at = p.rot.conjugate().rotate_vec3((to - p.pos).as_vec3());
                pos + rot.rotate_vec3(at).as_dvec3()
            });
            Some(Moving {
                owner: entity,
                layers: Layers::of(world, entity),
                axes: axes_of(tr.rotation),
                shape,
                from,
                to,
            })
        };
        // The zone itself and everything that it hangs on.
        let carriers = |entity: Entity| {
            let above = |e: &Entity| Some(world.get::<Parent>(*e)?.entity);
            let all = std::iter::successors(Some(entity), above);
            all.take(MAX_DEPTH).collect::<Vec<_>>()
        };
        let zones = world.iter::<Trigger>();
        let zones: Vec<_> = zones.map(|(e, _)| (e, zone(e), carriers(e))).collect();
        report(world, &zones, pieces);
    }

    /// How far a body may go in this step without getting behind something that cannot move.
    fn sweep(&self, i: usize, voxels: &VoxelWorld) -> Vec3 {
        let (body, p) = (&self.bodies[i], &self.proxies[i]);
        let mut moved = body.moved;
        let delta = body.rot * p.rot.conjugate();
        let met = self.near(i).map(|j| self.proxies[j].travel);
        let met = met.fold(0.0, f32::max);
        // A thin obstacle can be missed when contacts are lost midway, so check the centre of
        // every shape and the ends of capsules, and stop them before they reach the surface. Only
        // the way into it is cut off. Each pass can meet one more.
        for pass in 0..4 {
            let before = moved;
            for (piece, along) in self.pieces[p.range()].iter().flat_map(spots) {
                let inner = piece.shape.inner_radius();
                let offset = piece.offset + piece.axes[1] * along;
                let shift = moved + delta.rotate_vec3(offset) - offset;
                if shift.length() + met <= inner * 0.5 && !body.deep {
                    continue;
                }
                let last = pass == 3;
                let hit = |from: Vec3, way: Vec3, ahead: f32| {
                    let from = p.pos + from.as_dvec3();
                    self.first_hit(i, from, way, ahead, piece.size, voxels, last)
                };
                let Some((t, n, shift)) = hit(offset, shift, inner) else {
                    continue;
                };
                // The end of a capsule may follow its middle to the other side.
                if along != 0.0 && hit(offset, piece.offset - offset, 0.0).is_some() {
                    continue;
                }
                if last {
                    let free = t - inner / shift.length();
                    moved -= shift * (1.0 - free.max(0.0));
                    continue;
                }
                let down = -shift.dot(n);
                let excess = down - (down * t - inner).max(0.0);
                if excess > 1e-5 {
                    moved += n * excess;
                }
            }
            if moved == before {
                break;
            }
        }
        moved
    }

    /// Stops fast bodies before their centres pass each other. A contact far from the centres
    /// turns the bodies, but does not keep them apart. Only the way that brings them closer is cut
    /// off, so that those which have got into each other can still come apart, and never the way
    /// that a moving static goes behind a body, or else it would run over the body.
    fn keep_sides(&mut self, voxels: &VoxelWorld, dt: f32) {
        for _ in 0..4 {
            let mut done = true;
            for k in 0..self.pairs.len() {
                let (i, j) = (self.pairs[k].0 as usize, self.pairs[k].1 as usize);
                let (a, b) = (&self.proxies[i], &self.proxies[j]);
                let (body_a, body_b) = (&self.bodies[i], &self.bodies[j]);
                let way = body_b.moved - body_a.moved;
                if way.length() < 0.25 * (a.core + b.core) || a.kind != b.kind {
                    continue;
                }
                // After which part of the way two shapes meet, where from A to B, and how much
                // closer they would come.
                let mut first = (1.0f32, Vec3::ZERO, 0.0);
                for pa in &self.pieces[a.range()] {
                    for pb in &self.pieces[b.range()] {
                        let near = 0.9 * (pa.shape.inner_radius() + pb.shape.inner_radius());
                        let d = (b.pos - a.pos).as_vec3() + pb.offset - pa.offset;
                        let way = way + body_b.rot.rotate_vec3(pb.at)
                            - pb.offset
                            - (body_a.rot.rotate_vec3(pa.at) - pa.offset);
                        let (along, far) = (-d.dot(way), way.length_sq());
                        let root = along * along - far * (d.length_sq() - near * near);
                        if along > 0.0 && root > 0.0 {
                            let free = ((along - root.sqrt()) / far).max(0.0);
                            if free < first.0 {
                                let n = (d + way * free).normalize_or_zero();
                                first = (free, n, -way.dot(n) * (1.0 - free));
                            }
                        }
                    }
                }
                let (_, n, closer) = first;
                let come = |i: usize, n: Vec3| {
                    let way = self.bodies[i].moved.dot(n);
                    (way - self.shoved(i, n, dt)).max(0.0)
                };
                let (come_a, come_b) = (come(i, n), come(j, -n));
                if closer > 1e-5 && come_a + come_b > 0.0 {
                    let share = (closer / (come_a + come_b)).min(1.0);
                    self.bodies[i].moved -= n * (come_a * share);
                    self.bodies[j].moved += n * (come_b * share);
                    for i in [i, j] {
                        self.bodies[i].moved = self.sweep(i, voxels);
                    }
                    done = false;
                }
            }
            if done {
                break;
            }
        }
    }

    /// How far moving statics near the body `i` go in the direction `n` in this step.
    fn shoved(&self, i: usize, n: Vec3, dt: f32) -> f32 {
        let p = &self.proxies[i];
        let statics = self.near(i).map(|j| &self.proxies[j]);
        let ways = statics.filter(|s| s.driven()).map(|s| {
            let d = (p.pos - s.pos).as_vec3();
            (s.rb.velocity + s.rb.angular_velocity.cross(d)).dot(n) * dt
        });
        ways.fold(0.0, f32::max)
    }

    fn integrate(&mut self, i: usize) {
        let (body, p) = (self.bodies[i], &mut self.proxies[i]);
        p.pos += body.moved.as_dvec3();
        p.rot = body.rot;
        let z = p.origin.z;
        p.origin = p.pos - p.rot.rotate_vec3(p.mass.center).as_dvec3();
        if p.rb.flat {
            p.pos.z += z - p.origin.z;
            p.origin.z = z;
        }
        p.place(&mut self.pieces);
        p.rb.velocity = body.v;
        p.rb.angular_velocity = carry(body.w, p.half, p.rot * p.mass.turn, p.mass.inv_inertia);
    }

    /// Statics that a body can run into.
    fn near(&self, body: usize) -> impl Iterator<Item = usize> {
        let start = self.near.partition_point(|n| (n.0 as usize) < body);
        let near = self.near[start..].iter();
        near.take_while(move |n| n.0 as usize == body)
            .map(|n| n.1 as usize)
    }

    /// First block or static that a point meets on its way or up to `ahead` behind its end: after
    /// which part of the way, its normal and how the point moves as seen from there. Something that
    /// already contains the point is left to the contacts. What is joined to the body lets it pass.
    #[allow(clippy::too_many_arguments)]
    fn first_hit(
        &self,
        body: usize,
        from: DVec3,
        moved: Vec3,
        ahead: f32,
        size: Vec3,
        voxels: &VoxelWorld,
        last: bool,
    ) -> Option<(f32, Vec3, Vec3)> {
        let dist = moved.length();
        let ray = Ray::new(from, moved);
        let mut hit = raycast_voxels(voxels, ray.origin, ray.dir, dist + ahead)
            .filter(|_| !voxels.is_solid(from.floor()))
            .map(|h| (h.distance / dist, h.normal.as_vec3(), moved));
        // A body that was just hit may go further than its pairs cover.
        let (b, p) = (&self.bodies[body], &self.proxies[body]);
        let far = b.moved.length() + b.turned.length() * p.radius > p.travel;
        let all = 0..self.proxies.len();
        let reach = size + Vec3::splat(MARGIN + dist);
        for j in self.near(body).filter(|_| !far).chain(all.filter(|_| far)) {
            let (o, pair) = (&self.proxies[j], (body.min(j) as u32, body.max(j) as u32));
            let ignored = o.kind != Kind::Static || o.driven() && last;
            let ignored = ignored || !o.layers.interacts(p.layers);
            if ignored || self.joined.binary_search(&pair).is_ok() {
                continue;
            }
            let (gap, r) = ((from - o.pos).as_vec3().abs(), o.reach + reach);
            if gap.x > r.x || gap.y > r.y || gap.z > r.z {
                continue;
            }
            let (mut pos, mut rot, mut ray, mut moved) = (o.pos, o.rot, ray, moved);
            if o.driven() {
                let to = from + moved.as_dvec3();
                (pos, rot) = (pos + self.bodies[j].moved.as_dvec3(), self.bodies[j].rot);
                let place = (rot * o.rot.conjugate()).rotate_vec3((from - o.pos).as_vec3());
                let from = pos + place.as_dvec3();
                moved = (to - from).as_vec3();
                ray = Ray::new(from, moved);
            }
            let dist = moved.length();
            for piece in &self.pieces[o.range()] {
                let limit = hit.map_or(dist + ahead, |h| h.0 * dist);
                let met = piece.shape.raycast(pos, rot, ray, limit);
                let met = met.filter(|(t, _)| *t > 0.0);
                hit = met.map(|(t, n)| (t / dist, n, moved)).or(hit);
            }
        }
        hit
    }
}

/// One body without a number for its place, speed or mass would take all others along.
fn usable(tr: &TransformComponent, mut rb: RigidBody) -> bool {
    tr.position.is_finite() && tr.rotation.length().is_finite() && rb.validate().is_ok()
}

/// What is left of a turn when it can only be about Z.
fn about_z(q: Quat) -> Quat {
    if (q.x, q.y) == (0.0, 0.0) {
        return q;
    }
    match q.z.hypot(q.w) {
        len if len > 1e-6 => Quat::new(0.0, 0.0, q.z / len, q.w / len),
        _ => Quat::IDENTITY,
    }
}

fn level(m: Option<Manifold>, flat: bool) -> Option<Manifold> {
    if flat { m?.leveled() } else { m }
}

/// Points of a piece whose ways are followed, as distances from its centre along its Y axis.
fn spots(piece: &Piece) -> impl Iterator<Item = (&Piece, f32)> {
    let (count, half) = match piece.shape {
        Shape::Capsule { half, .. } => (3, half),
        _ => (1, 0.0),
    };
    let along = [0.0, half, -half].into_iter().take(count);
    along.map(move |along| (piece, along))
}

fn wake(p: &mut Proxy) {
    p.rb.sleeping = false;
    p.rb.still_time = 0.0;
}

fn unite(root: &mut [usize], a: usize, b: usize) {
    let (a, b) = (find(root, a), find(root, b));
    root[a.max(b)] = a.min(b);
}

fn find(root: &mut [usize], mut i: usize) -> usize {
    while root[i] != i {
        root[i] = root[root[i]];
        i = root[i];
    }
    i
}

/// Angular velocity after the principal axes of a free body have turned. Its momentum keeps the
/// direction. Its energy would creep up or down with every step, so that is kept as it was.
fn carry(w: Vec3, from: Quat, to: Quat, inv_inertia: Vec3) -> Vec3 {
    let inv = inv_inertia.to_array();
    // Only the ratios matter. A round body simply goes on.
    let least = inv[0].min(inv[1]).min(inv[2]);
    let round = inv[0] == inv[1] && inv[1] == inv[2];
    if round || least <= 0.0 || w.length_sq() < 1e-6 {
        return w;
    }
    let [x, y, z] = inv.map(|i| i / least);
    let before = from.conjugate().rotate_vec3(w);
    let momentum = Vec3::new(before.x / x, before.y / y, before.z / z);
    let turned = (to.conjugate() * from).rotate_vec3(momentum);
    let after = Vec3::new(turned.x * x, turned.y * y, turned.z * z);
    let energy = before.dot(momentum) / after.dot(turned);
    to.rotate_vec3(after * energy.sqrt())
}

/// Whether all terrain around a place is known.
pub(crate) fn is_loaded(voxels: &VoxelWorld, at: DVec3, reach: Vec3) -> bool {
    let reach = reach.as_dvec3();
    voxels.is_loaded_between((at - reach).floor(), (at + reach).floor())
}

/// Changes whenever a chunk near the body is edited.
fn voxel_stamp(voxels: &VoxelWorld, p: &Proxy) -> u64 {
    let reach = p.size + Vec3::splat(MARGIN);
    let lo = (p.pos - reach.as_dvec3()).floor();
    let hi = (p.pos + reach.as_dvec3()).floor();
    let mut stamp = 0u64;
    for (_, chunk) in voxels.chunks_between(lo, hi) {
        stamp = stamp.wrapping_mul(31).wrapping_add(chunk.changed);
    }
    stamp
}

/// Contact of a piece around `at` with blocks merged into a box, half the size of that box and the
/// way from its middle to the piece. Faces and edges covered by other blocks cannot be touched.
fn touch_blocks(
    voxels: &VoxelWorld,
    (mut min, mut size): (IVec3, IVec3),
    at: DVec3,
    piece: &Piece,
    margin: f32,
) -> Option<(Manifold, Vec3, Vec3)> {
    let mut last = None;
    // With its middle in the ground a body must not come out of it at the bottom.
    if voxels.is_solid(at.floor()) {
        let below = IVec3::new(0, 2 * MAX_BURIED as i32, 0);
        (min, size) = (min - below, size + below);
    }
    for _ in 0..MAX_BURIED {
        let half = size.as_vec3() * 0.5;
        let center = min.as_dvec3() + half.as_dvec3();
        let d = (at - center).as_vec3();
        let block = Posed {
            shape: &Shape::Box(half),
            axes: &UNIT,
        };
        let mut m = collide(block, posed(piece), d, margin)?;
        last = Some((half, d));
        let (n, limit, deep) = (m.normal, half - Vec3::splat(LIP), m.depth() < -LIP);
        let mut covered = [false; 3];
        m.retain(|c| {
            let inward = d - c.pos;
            let inward = (inward - n * inward.dot(n)).normalize_or_zero();
            // The contact lies in the middle of the overlap.
            let surface = c.pos - n * (0.5 * c.separation) + inward * LIP;
            let inside = surface.max(-limit).min(limit);
            let mut free = true;
            for (axis, covered) in UNIT.into_iter().zip(&mut covered) {
                let along = n.dot(axis);
                if along.abs() > 0.1 {
                    let probe = inside + axis * (2.0 * LIP * along.signum());
                    let solid = voxels.is_solid((center + probe.as_dvec3()).floor());
                    *covered |= solid;
                    free &= !solid;
                }
            }
            free
        });
        if m.count > 0 {
            return Some((m, half, d));
        }
        if !deep {
            return None;
        }
        // Deep in the ground such an edge can seem to be nearer than the surface. The way out is
        // found when the box goes on there, as the ground does.
        let more = |sign: f32| {
            let more = |k: usize| (covered[k] && sign * n.dot(UNIT[k]) > 0.0) as i32;
            IVec3::new(more(0), more(1), more(2))
        };
        (min, size) = (min - more(-1.0), size + more(-1.0) + more(1.0));
    }
    // No way out is near. The body must not fall through the ground, so it slowly goes up.
    last.map(|(half, d)| (Manifold::single(Vec3::Y, d, -LIP), half, d))
}

/// Solid blocks within `reach` of a point merged into larger boxes `(min, size)`. Merging removes the inner
/// edges that bodies would otherwise catch on, and leaves fewer contacts to solve.
fn solid_boxes(voxels: &VoxelWorld, at: DVec3, reach: Vec3, out: &mut Vec<(IVec3, IVec3)>) {
    out.clear();
    let lo = (at - reach.as_dvec3()).floor();
    let hi = (at + reach.as_dvec3()).floor();
    // Large bodies high above the ground must not look at every block of air.
    let filled = || voxels.chunks_between(lo, hi).filter(|(_, c)| !c.is_empty());
    let last = IVec3::splat(CHUNK_SIZE as i32 - 1);
    let within = |at: ChunkPos| {
        (
            at.origin_world().max(lo),
            (at.origin_world() + last).min(hi),
        )
    };
    let bounds = filled().map(|(at, _)| within(at));
    let Some((lo, hi)) = bounds.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else {
        return;
    };
    let size = hi - lo + IVec3::splat(1);
    let [nx, ny, nz] = [size.x, size.y, size.z].map(|n| n as usize);
    let index = |x: usize, y: usize, z: usize| (y * nz + z) * nx + x;
    let mut solid = vec![false; nx * ny * nz];
    let mut any = false;
    for (pos, chunk) in filled() {
        let ((from, to), origin) = (within(pos), pos.origin_world());
        for y in from.y..=to.y {
            for z in from.z..=to.z {
                for x in from.x..=to.x {
                    let c = IVec3::new(x, y, z) - origin;
                    if voxels
                        .blocks
                        .is_solid(chunk.get(c.x as usize, c.y as usize, c.z as usize))
                    {
                        let c = IVec3::new(x, y, z) - lo;
                        solid[index(c.x as usize, c.y as usize, c.z as usize)] = true;
                        any = true;
                    }
                }
            }
        }
    }
    if !any {
        return;
    }
    for y in 0..ny {
        for z in 0..nz {
            for x in 0..nx {
                if !solid[index(x, y, z)] {
                    continue;
                }
                let mut x1 = x + 1;
                while x1 < nx && solid[index(x1, y, z)] {
                    x1 += 1;
                }
                let mut z1 = z + 1;
                while z1 < nz && (x..x1).all(|x| solid[index(x, y, z1)]) {
                    z1 += 1;
                }
                let mut y1 = y + 1;
                while y1 < ny && (z..z1).all(|z| (x..x1).all(|x| solid[index(x, y1, z)])) {
                    y1 += 1;
                }
                for cy in y..y1 {
                    for cz in z..z1 {
                        solid[index(x, cy, cz)..index(x1 - 1, cy, cz) + 1].fill(false);
                    }
                }
                let at = |x: usize, y: usize, z: usize| IVec3::new(x as i32, y as i32, z as i32);
                out.push((lo + at(x, y, z), at(x1 - x, y1 - y, z1 - z)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BoxCollider, Joint, JointKind};

    /// Five boxes on each other, two of them with a part, the lowest three joined.
    fn state() -> (World, Physics) {
        let mut world = World::new();
        let mut spawn = |y: f64, parent: Option<Entity>| {
            let e = world.spawn();
            let at = DVec3::new(0.0, y, 0.0);
            world.insert(e, TransformComponent::from_position(at));
            let (half_extents, is_static) = (Vec3::splat(0.5), false);
            let collider = BoxCollider {
                half_extents,
                is_static,
            };
            world.insert(e, collider);
            if let Some(entity) = parent {
                world.insert(e, Parent { entity });
            } else {
                world.insert(e, RigidBody::default());
            }
            e
        };
        let all = [0.0, 0.99, 1.98, 2.97, 3.96].map(|y| spawn(y, None));
        spawn(0.5, Some(all[0]));
        spawn(1.5, Some(all[1]));
        for pair in all[..3].windows(2) {
            let (kind, pivot) = (JointKind::Weld, DVec3::ZERO);
            let joint = Joint::connect(&world, pair[0], Some(pair[1]), kind, pivot, Vec3::Y);
            world.insert(pair[0], joint.unwrap());
        }
        let mut physics = Physics::default();
        physics.step(&mut world, &VoxelWorld::new(), 1.0 / 60.0);
        (world, physics)
    }

    #[test]
    fn a_saved_state_out_of_order_is_refused() {
        let (world, _) = state();
        type Break = fn(&mut Physics);
        let breaks: [Break; 5] = [
            |p| p.seen.reverse(),
            |p| _ = p.seen_pieces.pop(),
            |p| p.cache.reverse(),
            |p| p.attached.reverse(),
            |p| p.links.reverse(),
        ];
        let again = |physics: &Physics| {
            let mut to = Packer::default();
            physics.pack(&mut to);
            Physics::unpack(&mut Unpacker::new(&to.finish()), &world)
        };
        assert!(again(&state().1).is_some());
        for (i, change) in breaks.into_iter().enumerate() {
            let (_, mut physics) = state();
            change(&mut physics);
            assert!(again(&physics).is_none(), "{i}");
        }
    }
}
