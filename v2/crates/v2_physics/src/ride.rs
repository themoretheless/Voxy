//! Statics that move: what they do to the characters on and beside them, and those that a `Mover`
//! moves.
use crate::character::{LIFT, Near, Obstacles, Placed, Walls, level, slide};
use crate::contact::{MAX_SPEED, limited};
use crate::dynamics::is_loaded;
use crate::joint::rotation_vector;
use crate::mesh::Finder;
use crate::narrow::{Posed, UNIT, gap};
use crate::parts::MAX_DEPTH;
use crate::shape::{Shape, axes_of, middle};
use crate::{CharacterController, Layers, Mover};
use v2_ecs::{Entity, Inactive, Parent, TransformComponent, World};
use v2_math::{Aabb, DVec3, IVec3, Quat, Vec3};
use v2_world::{CHUNK_SIZE, VoxelWorld};

/// How far a character can be from what carries it.
const REACH: f32 = 0.02;
/// How deep a character can be in a static without being squeezed.
const DEEP: f32 = 0.01;
/// Depth up to which it is put out again of a static that turns.
const GRAZE: f32 = 0.03;
/// Largest turn of a static between two looks at what it pushes.
const TURN: f32 = 0.02;
/// Way that a character may be short of for a `Mover` to go on.
const SHORT: f32 = 5e-5;
/// What is this close to a `Mover` is touched by it, but not in its way.
const TOUCH: f32 = 1e-3;
/// Part by which the depths in a static that a `Mover` stands in differ, though it gets no deeper.
const SAME: f32 = 2e-3;
/// Way on which it would show if it did.
const AHEAD: f32 = 0.05;
/// How far away a way out of a static is looked for.
const FAR: f32 = 64.0;

/// A static on its way through one step.
pub(crate) struct Pusher {
    pub body: Placed,
    from: (DVec3, Quat),
    to: (DVec3, Quat),
    /// Centre and half size of the box around its whole way.
    pub bounds: (DVec3, Vec3),
}

/// Where the statics that move take a character.
pub(crate) struct Ride {
    pub pos: Vec3,
    pub turn: f32,
    /// What it still had to go when something was in its way.
    short: f32,
    pub squeezed: bool,
}

impl Pusher {
    /// `body` is where it goes. The poses are those of its middle.
    pub fn new(body: Placed, from: (DVec3, Quat), to: (DVec3, Quat)) -> Self {
        let half_way = (to.0 - from.0).as_vec3() * 0.5;
        let mut new = Self {
            body,
            from,
            to,
            bounds: (from.0 + half_way.as_dvec3(), half_way.abs()),
        };
        let ends = [from, to].map(|(_, turn)| new.body.shape.extents(&axes_of(turn)));
        let angle = new.angle().length();
        let bow = Vec3::splat(new.body.shape.outer_radius() * angle * angle * 0.125);
        new.bounds.1 += ends[0].max(ends[1]) + bow;
        new
    }

    pub fn entity(&self) -> Entity {
        self.body.entity
    }

    fn angle(&self) -> Vec3 {
        rotation_vector(self.to.1 * self.from.1.conjugate())
    }

    /// Pose after a part of the way.
    fn pose(&self, part: f32) -> (DVec3, Quat) {
        if part == 1.0 {
            return self.to;
        }
        let (way, w) = ((self.to.0 - self.from.0).as_vec3(), self.angle());
        let turn = Quat::from_axis_angle(w, part * w.length());
        let place = self.from.0 + (way * part).as_dvec3();
        (place, (turn * self.from.1).normalize())
    }

    /// Where a point that is fixed to it gets between two parts of the way.
    fn carry(&self, point: DVec3, parts: (f32, f32)) -> DVec3 {
        let (a, b) = (self.pose(parts.0), self.pose(parts.1));
        let arm = (point - a.0).as_vec3();
        b.0 + (b.1 * a.1.conjugate()).rotate_vec3(arm).as_dvec3()
    }

    fn placed(&self, part: f32) -> Placed {
        let (center, rotation) = self.pose(part);
        self.body.moved(center, rotation)
    }

    /// The longest way that anything within `reach` of it goes with it.
    pub fn longest(&self, reach: f32) -> f32 {
        let arm = self.body.shape.outer_radius() + reach;
        (self.to.0 - self.from.0).as_vec3().length() + self.angle().length() * arm
    }
}

/// How deep a shape around `pos` is in something and the shortest way out. Below zero it is as far
/// away at least.
fn depth(finder: &mut Finder, solid: &Placed, pos: DVec3, shape: Posed) -> (f32, Vec3) {
    let d = (pos - solid.center).as_vec3();
    let apart = d.abs() - solid.half - shape.shape.extents(shape.axes);
    let apart = apart.x.max(apart.y).max(apart.z);
    if apart > 0.0 {
        return (-apart, Vec3::ZERO);
    }
    if !solid.shape.is_mesh() {
        let gap = gap(solid.posed(), shape, d);
        return gap.map_or((f32::MIN, Vec3::ZERO), |(apart, n)| (-apart, n));
    }
    let found = finder.touch(solid.posed(), shape, d, Vec3::ZERO, 0.0);
    let all = found.iter().map(|m| (-m.depth(), m.normal));
    all.fold((f32::MIN, Vec3::ZERO), |a, b| if b.0 > a.0 { b } else { a })
}

/// How far a shape reaches in the direction `u`.
fn reach(shape: &Shape, axes: &[Vec3; 3], u: Vec3) -> f32 {
    let size = shape.extents(&UNIT);
    match shape.round() {
        Some(r) => axes[1].dot(u).abs() * (size.y - r) + r,
        None => Vec3::new(axes[0].dot(u), axes[1].dot(u), axes[2].dot(u))
            .abs()
            .dot(size),
    }
}

/// Centres of the solid blocks that reach into a box, which may be large if it is mostly air.
fn solid_blocks(
    voxels: &VoxelWorld,
    center: DVec3,
    half: Vec3,
) -> impl Iterator<Item = DVec3> + '_ {
    let min = (center - half.as_dvec3()).floor();
    let max = (center + half.as_dvec3()).floor();
    let chunks = voxels.chunks_between(min, max);
    let chunks = chunks.filter(|(_, chunk)| !chunk.is_empty());
    chunks.flat_map(move |(at, chunk)| {
        let at = at.origin_world();
        let last = IVec3::splat(CHUNK_SIZE as i32 - 1);
        let (from, to) = (min.max(at) - at, max.min(at + last) - at);
        let cells = (from.x..=to.x).flat_map(move |x| {
            let zs = move |y| (from.z..=to.z).map(move |z| IVec3::new(x, y, z));
            (from.y..=to.y).flat_map(zs)
        });
        let solid = move |c: &IVec3| {
            let block = chunk.get(c.x as usize, c.y as usize, c.z as usize);
            voxels.blocks.is_solid(block)
        };
        let middle = DVec3::new(0.5, 0.5, 0.5);
        cells
            .filter(solid)
            .map(move |c| (at + c).as_dvec3() + middle)
    })
}

impl Obstacles {
    /// Takes a character along with the static that it stands on and out of the way of the others,
    /// for the first `part` of their way.
    pub fn ride(
        &mut self,
        (start, half): (Vec3, Vec3),
        stands: bool,
        part: f32,
        voxels: &VoxelWorld,
    ) -> Ride {
        let mut ride = Ride {
            pos: start,
            turn: 0.0,
            short: 0.0,
            squeezed: false,
        };
        if self.pushing.is_empty() {
            return ride;
        }
        let near = std::mem::take(&mut self.pushing);
        (self.still, self.carries) = (true, true);
        // However heavy a body is, it gives way to a static, so also to who goes with one.
        let loads = std::mem::replace(&mut self.loads, f32::MAX);
        let support = Some(()).filter(|()| stands);
        if let Some(i) = support.and_then(|()| self.support((start, half), &near, voxels)) {
            let m = &self.pushers[i];
            let feet = self.origin + (start - Vec3::Y * half.y).as_dvec3();
            let way = (m.carry(feet, (0.0, part)) - feet).as_vec3();
            let q = m.pose(part).1 * m.from.1.conjugate();
            let sign = if q.w < 0.0 { -1.0 } else { 1.0 };
            ride.turn = 2.0 * (q.y * sign).atan2(q.w * sign);
            ride.pos = self.shift((start, half), way, voxels);
            ride.short = (start + way - ride.pos).length();
        }
        let carried = ride.pos - start;
        let angle = near.iter().map(|&i| self.pushers[i].angle().length());
        let steps = (angle.fold(0.0, f32::max) * part / TURN).ceil();
        let steps = steps.clamp(1.0, 64.0) as i32;
        let mut aside = Vec3::ZERO;
        for k in 0..steps {
            let parts = [k, k + 1].map(|k| k as f32 / steps as f32);
            let [from, to] = parts.map(|t| start + carried * t + aside);
            let (pos, short) = self.push((from, to, half), parts.map(|t| t * part), &near, voxels);
            aside += pos - to;
            ride.short = ride.short.max(short);
        }
        ride.pos += aside;
        for &i in &near {
            let now = self.depth_in(i, part, ride.pos, half).0;
            ride.squeezed |= now > DEEP;
            if now > TOUCH && now > self.depth_in(i, 0.0, start, half).0 {
                ride.short = ride.short.max(now);
            }
        }
        (self.still, self.carries) = (false, false);
        self.loads = loads;
        self.pushing = near;
        ride
    }

    fn depth_in(&mut self, pusher: usize, part: f32, pos: Vec3, half: Vec3) -> (f32, Vec3) {
        let solid = self.pushers[pusher].placed(part);
        let (shape, axes) = (&Shape::Box(half), &UNIT);
        let pos = self.origin + pos.as_dvec3();
        depth(&mut self.finder, &solid, pos, Posed { shape, axes })
    }

    /// Lets the sweeps meet one static on its way and nothing else.
    fn aim(&mut self, pusher: Option<(usize, f32)>) {
        self.pusher = pusher.map(|(i, part)| {
            let solid = self.pushers[i].placed(part);
            let center = (solid.center - self.origin).as_vec3();
            (Aabb::from_center_half(center, solid.half), solid)
        });
    }

    /// The static on its way that a character stands on, which is the one under its middle if there
    /// are several.
    fn support(
        &mut self,
        (pos, half): (Vec3, Vec3),
        near: &[usize],
        voxels: &VoxelWorld,
    ) -> Option<usize> {
        let slim = Vec3::new(0.1 * half.x, half.y, 0.1 * half.z);
        let mut found = Vec::new();
        for i in std::iter::once(None).chain(near.iter().map(|&i| Some(i))) {
            self.aim(i.map(|i| (i, 0.0)));
            let ways = [half, slim].map(|half| {
                let stop = self.stop((pos, half), -Vec3::Y, REACH, voxels);
                stop.filter(|s| s.is_floor()).map_or(f32::MAX, |s| s.way)
            });
            if ways[0] < f32::MAX {
                found.push((ways, i));
            }
        }
        self.aim(None);
        let best = found.iter().map(|f| f.0[0]).fold(f32::MAX, f32::min);
        found.retain(|f| f.0[0] < best + TOUCH);
        // The entity decides between two that lie beside each other, not the order in storage.
        let entity = |i: Option<usize>| i.map(|i| self.pushers[i].entity());
        let under = |ways: [f32; 2]| ways[1] > best + TOUCH;
        let first = found
            .iter()
            .min_by_key(|(ways, i)| (under(*ways), entity(*i)));
        first.and_then(|f| f.1)
    }

    /// Moves a box up, to the side along what is in its way, and down.
    fn shift(&mut self, (mut pos, half): (Vec3, Vec3), way: Vec3, voxels: &VoxelWorld) -> Vec3 {
        if way.y > 0.0 {
            let stop = self.stop((pos, half), Vec3::Y, way.y, voxels);
            pos.y += stop.map_or(way.y, |s| s.room());
        }
        let mut left = level(way);
        let mut walls = Walls::default();
        self.climb = LIFT;
        for _ in 0..3 {
            let rest = walls.along(left);
            let long = rest.length();
            if long < 1e-7 {
                break;
            }
            let step = rest / long;
            let (rise, stop) = self.stop_aside((pos, half), step, long, voxels);
            pos += step * stop.as_ref().map_or(long, |s| s.room()) + rise;
            let Some(stop) = stop else {
                break;
            };
            left *= 1.0 - stop.room() / long;
            walls.add(level(stop.normal).normalize_or_zero());
        }
        if way.y < 0.0 {
            let stop = self.stop((pos, half), -Vec3::Y, -way.y, voxels);
            pos.y -= stop.map_or(-way.y, |s| s.room());
        }
        pos
    }

    /// Moves a box on until it is further by `way` in the direction `n`, along walls if there is no
    /// other way, and returns what it is short of.
    fn shove(
        &mut self,
        (pos, half): (&mut Vec3, Vec3),
        n: Vec3,
        way: f32,
        voxels: &VoxelWorld,
    ) -> f32 {
        let (mut u, mut left) = (n, way);
        for _ in 0..3 {
            let along = u.dot(n);
            if along < 0.1 {
                break;
            }
            let Some(stop) = self.stop((*pos, half), u, left / along, voxels) else {
                *pos += u * (left / along);
                return 0.0;
            };
            *pos += u * stop.room();
            left -= stop.room() * along;
            u = slide(u, stop.normal).normalize_or_zero();
        }
        left
    }

    /// Where a box gets that wants to go from one place to another while statics go a part of their
    /// ways, and how far it stays in them.
    fn push(
        &mut self,
        (from, mut to, half): (Vec3, Vec3, Vec3),
        parts: [f32; 2],
        near: &[usize],
        voxels: &VoxelWorld,
    ) -> (Vec3, f32) {
        let mut short = 0.0;
        for _ in 0..4 {
            let mut calm = true;
            short = 0.0f32;
            for &i in near {
                let place = self.origin + from.as_dvec3();
                let gone = self.pushers[i].carry(place, (parts[0], parts[1])) - place;
                // As it looks from there.
                let way = to - from - gone.as_vec3();
                let long = way.length();
                let mut met = None;
                if long > 1e-7 {
                    self.aim(Some((i, parts[0])));
                    let stop = self.stop((from, half), way / long, long, voxels);
                    self.aim(None);
                    met = stop.map(|s| (s.normal, -way.dot(s.normal) * (1.0 - s.room() / long)));
                }
                if let Some((n, need)) = met.filter(|(_, need)| *need > 1e-5) {
                    calm = false;
                    short = short.max(self.shove((&mut to, half), n, need, voxels));
                }
                // Its corners may still be in something that turns.
                let (deep, n) = self.depth_in(i, parts[1], to, half);
                if deep > 2e-5 && deep < GRAZE {
                    calm = false;
                    let left = self.shove((&mut to, half), n, deep + 1e-4, voxels);
                    short = short.max(left);
                }
            }
            if calm {
                break;
            }
        }
        (to, short)
    }

    /// Statics that a box is in by more than a little: their numbers among those that are near,
    /// how deep it is and the shortest way out.
    fn inside(&mut self, pos: Vec3, half: Vec3) -> Vec<(Near, f32, Vec3)> {
        let mut found = Vec::new();
        for (i, (b, _)) in self.blocks.iter().enumerate() {
            let d = pos - b.center();
            let deep = (half + b.half_extents() - d.abs()).to_array();
            let k = (1..3).fold(0, |a, k| if deep[k] < deep[a] { k } else { a });
            if deep[k] > DEEP {
                let n = UNIT[k] * d.to_array()[k].signum();
                found.push((Near::Block(i), deep[k], n));
            }
        }
        let (shape, axes) = (&Shape::Box(half), &UNIT);
        let place = self.origin + pos.as_dvec3();
        let space = Aabb::from_center_half(pos, half);
        let solids = self.close.iter().enumerate();
        let solids = solids.filter(|(_, c)| c.0.intersects(space));
        let solids = solids.map(|(i, c)| (Near::Solid(i), &self.solids[c.1]));
        let meshes = self.grounds.iter().enumerate();
        let meshes = meshes.map(|(i, g)| (Near::Mesh(i), &self.meshes[g.0]));
        for (at, solid) in solids.chain(meshes).filter(|(_, s)| s.body.is_none()) {
            let (deep, n) = depth(&mut self.finder, solid, place, Posed { shape, axes });
            if deep > DEEP {
                found.push((at, deep, n));
            }
        }
        found
    }

    /// Whether a box is in blocks by more than a little.
    fn in_blocks(&self, pos: Vec3, half: Vec3, voxels: &VoxelWorld) -> bool {
        let (place, half) = (self.origin + pos.as_dvec3(), half - Vec3::splat(DEEP));
        solid_blocks(voxels, place, half).next().is_some()
    }

    /// How far a box has to go in the direction `u` to be out of a static.
    fn exit(&self, (at, deep, n): (Near, f32, Vec3), pos: Vec3, half: Vec3, u: Vec3) -> f32 {
        let (center, size) = match at {
            Near::Block(i) => {
                let b = &self.blocks[i].0;
                (b.center(), b.half_extents().dot(u.abs()))
            }
            Near::Solid(i) => {
                let solid = &self.solids[self.close[i].1];
                let center = (solid.center - self.origin).as_vec3();
                (center, reach(&solid.shape, &solid.axes, u))
            }
            Near::Mesh(_) => {
                let along = n.dot(u);
                return if along > 0.1 { deep / along } else { FAR };
            }
        };
        half.dot(u.abs()) + size - (pos - center).dot(u)
    }

    /// The shortest way out of all statics that a character is in, but never through one that it is
    /// not in. Nothing if there is none, and the same place if it is free.
    pub fn way_out(
        &mut self,
        world: &World,
        walker: Entity,
        (pos, half): (Vec3, Vec3),
        voxels: &VoxelWorld,
    ) -> Option<Vec3> {
        if self.inside(pos, half).is_empty() {
            return Some(pos);
        }
        self.look_near(world, walker, pos, Vec3::splat(FAR));
        let first = self.inside(pos, half);
        for &(at, ..) in &first {
            *self.aside(at) = true;
        }
        let mut ways: Vec<Vec3> = UNIT.into_iter().flat_map(|u| [u, -u]).collect();
        for &(at, _, n) in &first {
            ways.push(n);
            if let Near::Solid(i) = at {
                let axes = self.solids[self.close[i].1].axes;
                ways.extend(axes.into_iter().flat_map(|u| [u, -u]));
            }
        }
        let mut best: Option<(f32, Vec3)> = None;
        (self.still, self.carries) = (true, true);
        for u in ways {
            let mut way = 0.0;
            for _ in 0..16 {
                let at = pos + u * way;
                let all = self.inside(at, half).into_iter();
                let more = all.map(|found| self.exit(found, at, half, u));
                let more = more.fold(0.0, f32::max);
                if more == 0.0 || way > FAR {
                    break;
                }
                way += more + 3e-4;
            }
            let key = |(way, u): (f32, Vec3)| (way, -u.y, u.x, u.z);
            if way < 0.5 * FAR
                && best.is_none_or(|b| key((way, u)) < key(b))
                && self.inside(pos + u * way, half).is_empty()
                && !self.in_blocks(pos + u * way, half, voxels)
                && self
                    .stop((pos + u * way, half), -u, way - DEEP, voxels)
                    .is_none()
            {
                best = Some((way, u));
            }
        }
        (self.still, self.carries) = (false, false);
        for &(at, ..) in &first {
            *self.aside(at) = false;
        }
        best.map(|(way, u)| pos + u * way)
    }
}

/// What a `Mover` may run into: how deep it is there when it starts.
struct Ahead {
    solid: Placed,
    before: f32,
}

/// Moves the statics that have a `Mover` and returns them in order. `known` tells which ones were
/// there in the last step: without that nobody would go along.
pub(crate) fn step_movers(
    world: &mut World,
    voxels: &VoxelWorld,
    dt: f32,
    known: impl Fn(Entity) -> bool,
) -> Vec<Entity> {
    let goes = |m: &Mover| m.velocity != Vec3::ZERO || m.turn != 0.0;
    let mut movers: Vec<(Entity, Mover)> = (world.iter::<Mover>())
        .map(|(e, &m)| (e, m))
        .filter(|&(e, mut m)| m.validate().is_ok() && goes(&m) && known(e))
        .filter(|(e, _)| !world.has::<Parent>(*e) && !world.has::<CharacterController>(*e))
        .collect();
    if movers.is_empty() {
        return Vec::new();
    }
    movers.sort_unstable_by_key(|m| m.0);
    let hanging = hanging(world, &movers);
    let walkers: Vec<_> = (world.iter::<CharacterController>())
        .filter(|(e, _)| !world.has::<Inactive>(*e))
        .filter_map(|(e, &cc)| Some((e, cc, world.get::<TransformComponent>(e)?.position)))
        .filter(|&(_, mut cc, pos)| pos.is_finite() && cc.validate().is_ok())
        .collect();
    let mut all = Obstacles::collect(world, |_, _| None);
    let mut moved = Vec::new();
    for (entity, mover) in movers {
        let Some(&tr) = world.get::<TransformComponent>(entity) else {
            continue;
        };
        let Some((shape, true)) = Shape::solid(world, entity, tr.scale) else {
            continue;
        };
        let turn = Quat::from_rotation_y(mover.turn.to_radians() * dt);
        let way = limited(mover.velocity, MAX_SPEED).as_dvec3() * dt as f64;
        let (from, offset) = (middle(&tr, &shape), shape.center());
        let to = (from + way, (turn * tr.rotation).normalize());
        let axes = axes_of(to.1);
        let body = Placed {
            entity,
            body: None,
            layers: Layers::of(world, entity),
            half: shape.extents(&axes),
            shape,
            center: to.0,
            axes,
        };
        let pusher = Pusher::new(body, (from, tr.rotation), to);
        let (center, half) = pusher.bounds;
        if !is_loaded(voxels, center, half) {
            continue;
        }
        let first = hanging.partition_point(|h| h.0 < entity);
        let own = hanging[first..].iter().take_while(|h| h.0 == entity);
        all.follows = own.map(|h| h.1).collect();
        let near = all.ahead(&pusher, (center, half), voxels);
        all.pushers = vec![pusher];
        // Something thinner than the mover must not slip through between two looks.
        let pusher = &all.pushers[0];
        let least = pusher.body.shape.extents(&UNIT).to_array();
        let looks = (pusher.longest(0.0) / least.into_iter().fold(f32::MAX, f32::min)).ceil();
        let looks = looks.clamp(1.0, 64.0) as i32;
        let looks = (1..=looks).map(|k| k as f32 / looks as f32);
        let mut part = first_stop(looks, |part| all.fits(&near, part));
        for (walker, cc, pos) in &walkers {
            let reach = cc.half_extents + Vec3::splat(REACH);
            let d = (*pos - center).as_vec3().abs() - half - reach;
            if part == 0.0 || d.x.max(d.y).max(d.z) > 0.0 {
                continue;
            }
            all.attend(world, *walker, cc);
            all.look_around(world, *walker, *pos, reach);
            let place = ((*pos - all.origin).as_vec3(), cc.half_extents);
            part = first_stop(std::iter::once(part), |part| {
                all.ride(place, cc.grounded, part, voxels).short < SHORT
            });
        }
        if part == 0.0 {
            continue;
        }
        let (center, rotation) = all.pushers[0].pose(part);
        all.replace(all.pushers[0].placed(part), rotation);
        if let Some(tr) = world.get_mut::<TransformComponent>(entity) {
            tr.position = center - rotation.rotate_vec3(offset).as_dvec3();
            tr.rotation = rotation;
        }
        moved.push(entity);
    }
    moved
}

/// Pairs of a mover and an object that hangs on it at any depth, in order.
fn hanging(world: &World, movers: &[(Entity, Mover)]) -> Vec<(Entity, Entity)> {
    let above = |&e: &Entity| world.get::<Parent>(e).map(|p| p.entity);
    let children = world.iter::<Parent>().map(|(child, _)| child);
    let tied = children.filter_map(|child| {
        let top = std::iter::successors(Some(child), above).take(MAX_DEPTH);
        let top = top.last()?;
        let found = movers.binary_search_by_key(&top, |m| m.0);
        found.is_ok().then_some((top, child))
    });
    let mut tied: Vec<_> = tied.collect();
    tied.sort_unstable();
    tied
}

/// The largest part of a way that is free, looking at some parts in turn first.
fn first_stop(looks: impl Iterator<Item = f32>, mut free: impl FnMut(f32) -> bool) -> f32 {
    let mut low = 0.0;
    for part in looks {
        if free(part) {
            low = part;
            continue;
        }
        let mut high = part;
        for _ in 0..8 {
            let half = 0.5 * (low + high);
            *(if free(half) { &mut low } else { &mut high }) = half;
        }
        break;
    }
    low
}

impl Obstacles {
    /// Statics and blocks within some bounds that a static can run into.
    fn ahead(
        &mut self,
        pusher: &Pusher,
        (center, half): (DVec3, Vec3),
        voxels: &VoxelWorld,
    ) -> Vec<Ahead> {
        let mut found = Vec::new();
        let body = &pusher.body;
        let mut add = |solid: &Placed| {
            let gap = (solid.center - center).as_vec3().abs();
            let gap = gap - half - solid.half;
            let own = solid.entity == body.entity
                || self.follows.contains(&solid.entity)
                || !solid.layers.interacts(body.layers);
            if gap.x.max(gap.y).max(gap.z) < 0.0 && !own {
                let (solid, before) = (solid.clone(), 0.0);
                found.push(Ahead { solid, before });
            }
        };
        let all = self.boxes.iter().chain(&self.solids).chain(&self.meshes);
        all.filter(|s| s.body.is_none()).for_each(&mut add);
        for center in solid_blocks(voxels, center, half) {
            add(&Placed {
                entity: Entity::INVALID,
                body: None,
                layers: body.layers,
                shape: Shape::Box(Vec3::splat(0.5)),
                center,
                axes: UNIT,
                half: Vec3::splat(0.5),
            });
        }
        let start = pusher.placed(0.0);
        for a in &mut found {
            a.before = self.depth_of(&start, &a.solid);
        }
        found
    }

    /// How deep a static is in another one. A mesh counts as its box.
    fn depth_of(&mut self, at: &Placed, solid: &Placed) -> f32 {
        let hull = Shape::Box(at.shape.extents(&UNIT));
        let shape = if at.shape.is_mesh() { &hull } else { &at.shape };
        let axes = &at.axes;
        depth(&mut self.finder, solid, at.center, Posed { shape, axes }).0
    }

    /// Whether the static on its way gets no deeper into anything. What it stands in already may
    /// stay there.
    fn fits(&mut self, near: &[Ahead], part: f32) -> bool {
        let pushers = std::mem::take(&mut self.pushers);
        let pusher = &pushers[0];
        let at = pusher.placed(part);
        // It is looked at further on, too, or a slow one would creep into a wall by the error of a
        // depth in every step.
        let further = [pusher.to.0 - pusher.from.0, DVec3::ZERO].map(|way| {
            let way = way.as_vec3().normalize_or_zero();
            let turn = if way == Vec3::ZERO {
                pusher.angle()
            } else {
                Vec3::ZERO
            };
            let angle = AHEAD / pusher.body.shape.outer_radius();
            let turn = Quat::from_axis_angle(turn, angle.min(0.1)) * pusher.pose(part).1;
            pusher
                .body
                .moved(at.center + (way * AHEAD).as_dvec3(), turn)
        });
        let free = near.iter().all(|a| {
            let deep = self.depth_of(&at, &a.solid);
            let mut stays = |at: &Placed, by| self.depth_of(at, &a.solid) < a.before * (1.0 + by);
            deep <= TOUCH
                || a.before > TOUCH
                    && deep < a.before * (1.0 + SAME)
                    && further.iter().all(|at| stays(at, 10.0 * SAME))
        });
        self.pushers = pushers;
        free
    }
}
