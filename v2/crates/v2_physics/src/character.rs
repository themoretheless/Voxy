use crate::dynamics::is_loaded;
use crate::mesh::{Finder, Tri};
use crate::narrow::{Posed, UNIT, cast, clip};
use crate::parts::{Bodies, MAX_DEPTH, body_of, moving_body};
use crate::ride::Pusher;
use crate::shape::{Shape, axes_of, collider_box, colliders, middle};
use crate::{CharacterController, GRAVITY, Joint, Layers, RigidBody, Trigger};
use v2_ecs::{Entity, Inactive, Parent, TransformComponent, World};
use v2_math::{Aabb, DVec3, IVec3, Quat, Ray, Vec3};
use v2_world::{VoxelHit, VoxelWorld, loaded_way, raycast_blocks};

const EPS: f32 = 1e-4;
/// A support that rises by up to this much in one step still carries the character.
pub(crate) const LIFT: f32 = 0.05;
/// Walls of a mesh stop a character that is in them by up to this much.
const DRIFT: f32 = 0.02;
/// Upward part of the normal from which on a character can stand on a slope: about 49 degrees.
const WALKABLE: f32 = 0.65;
/// How much such a slope rises in a metre at most.
const STEEPEST: f32 = 1.2;
/// Edges that stand out of a wall by up to this much are passed.
const LEDGE: f32 = 0.025;
/// How far the way behind such an edge has to be free.
const BEHIND: f32 = 0.3;
/// What leads into a wall by less than this part of its length goes along it.
const ALONG: f32 = 1e-5;
/// Fastest fall.
const MAX_FALL: f32 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PickHit {
    Entity {
        entity: Entity,
        distance: f32,
        normal: Vec3,
    },
    Voxel(VoxelHit),
}

/// What a character collides with.
#[derive(Default)]
pub(crate) struct Obstacles {
    /// Static boxes that are not turned.
    pub boxes: Vec<Placed>,
    /// Everything else that has an inside.
    pub solids: Vec<Placed>,
    pub meshes: Vec<Placed>,
    /// Those of all these that are on their way in this step.
    pub pushers: Vec<Pusher>,
    /// What hangs on the only pusher and follows it later, so that it is not in the way.
    pub follows: Vec<Entity>,
    /// Where the frame lies in which a character takes its step, so that walking is the same at any
    /// distance. The places below and all those in a step are relative to it.
    pub origin: DVec3,
    /// The boxes, solids and meshes that the character can meet in this step, and whether they are
    /// left out when it is `still`.
    pub blocks: Vec<(Aabb, bool)>,
    pub close: Vec<(Aabb, usize, bool)>,
    pub grounds: Vec<(usize, bool)>,
    /// The pushers among them.
    pub pushing: Vec<usize>,
    /// The only thing that the sweeps meet, if there is one.
    pub pusher: Option<(Aabb, Placed)>,
    pub still: bool,
    near: Vec<Tri>,
    pub finder: Finder,
    /// How far a character may still rise in this step.
    pub climb: f32,
    /// Highest edge that it climbs, and how much it has risen by that.
    step: f32,
    stepped: f32,
    /// Whether bodies up to a mass of `loads` are not in the way, because the character takes them
    /// along.
    pub carries: bool,
    pub loads: f32,
    layers: Layers,
    /// Bodies joined to characters, which do not collide with them.
    holds: Vec<(Entity, Entity)>,
    held: Vec<Entity>,
}

/// Number of something in the lists of what is near.
#[derive(Clone, Copy)]
pub(crate) enum Near {
    Block(usize),
    Solid(usize),
    Mesh(usize),
}

#[derive(Clone)]
pub(crate) struct Placed {
    pub entity: Entity,
    /// The body that it is or belongs to, if it is able to move, and its mass.
    pub body: Option<(Entity, f32)>,
    pub layers: Layers,
    pub shape: Shape,
    pub center: DVec3,
    pub axes: [Vec3; 3],
    /// Half the size of its bounds.
    pub half: Vec3,
}

/// What a character meets on its way in one direction.
pub(crate) struct Stop {
    /// How far it gets, less than nothing if a support has risen or if it is in a wall of a mesh.
    pub way: f32,
    pub normal: Vec3,
    /// Whether it can be a slope.
    sloped: bool,
}

impl Stop {
    pub fn is_floor(&self) -> bool {
        self.normal.y > WALKABLE
    }

    pub fn room(&self) -> f32 {
        self.way.max(0.0)
    }
}

impl Placed {
    /// The same in another pose.
    pub fn moved(&self, center: DVec3, rotation: Quat) -> Self {
        let axes = axes_of(rotation);
        Self {
            center,
            axes,
            half: self.shape.extents(&axes),
            ..self.clone()
        }
    }

    pub fn posed(&self) -> Posed<'_> {
        Posed {
            shape: &self.shape,
            axes: &self.axes,
        }
    }
}

/// Upright walls that a character has met in a step, by their normals.
#[derive(Default)]
pub(crate) struct Walls {
    all: [Vec3; 8],
    count: usize,
}

impl Walls {
    pub fn add(&mut self, normal: Vec3) {
        if normal != Vec3::ZERO && self.count < self.all.len() {
            self.all[self.count] = normal;
            self.count += 1;
        }
    }

    /// What is left of a level way that leads into none of the walls. In a corner that is nothing.
    pub fn along(&self, way: Vec3) -> Vec3 {
        let walls = &self.all[..self.count];
        let least = -ALONG * way.length();
        let free = |way: &Vec3| walls.iter().all(|n| way.dot(*n) >= least);
        let aside = walls.iter().map(|&n| slide(way, n));
        let mut ways = std::iter::once(way).chain(aside);
        ways.find(free).unwrap_or(Vec3::ZERO)
    }
}

/// Takes the part of a way out that leads into a wall.
pub(crate) fn slide(way: Vec3, normal: Vec3) -> Vec3 {
    way - normal * way.dot(normal).min(0.0)
}

/// The level part of a direction.
pub(crate) fn level(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

/// The nearest character that an object is or hangs on.
fn owner(world: &World, entity: Entity) -> Option<Entity> {
    let above = |&e: &Entity| world.get::<Parent>(e).map(|p| p.entity);
    // The search has to end in a loop of parents, too.
    let mut all = std::iter::successors(Some(entity), above).take(MAX_DEPTH);
    all.find(|&e| world.has::<CharacterController>(e))
}

impl Obstacles {
    /// `before` tells where a static with this pose comes from, if it is on its way.
    pub fn collect(
        world: &World,
        before: impl Fn(Entity, (DVec3, Quat)) -> Option<(DVec3, Quat)>,
    ) -> Self {
        let mut all = Self::default();
        let joints = world.iter::<Joint>().filter(|(_, j)| !j.to_world);
        let ends = joints.flat_map(|(e, j)| [(e, j.target), (j.target, e)]);
        all.holds = ends
            .filter(|&(e, _)| world.has::<CharacterController>(e))
            .filter_map(|(e, other)| Some((e, moving_body(world, other)?)))
            .collect();
        let mut bodies = Bodies::default();
        for (e, tr, shape, is_static) in colliders(world) {
            let body = bodies.of(world, e);
            if !is_static && body.is_none() {
                continue;
            }
            let mass = |b| world.get::<RigidBody>(b).map_or(f32::MAX, |rb| rb.mass);
            let (center, axes) = (middle(tr, &shape), axes_of(tr.rotation));
            let placed = Placed {
                entity: e,
                body: body.map(|b| (b, mass(b))),
                layers: Layers::of(world, body.unwrap_or(e)),
                half: shape.extents(&axes),
                shape,
                center,
                axes,
            };
            let from = body
                .is_none()
                .then(|| before(e, (tr.position, tr.rotation)));
            if let Some((at, turn)) = from.flatten() {
                let from = at + turn.rotate_vec3(placed.shape.center()).as_dvec3();
                let to = (center, tr.rotation);
                all.pushers
                    .push(Pusher::new(placed.clone(), (from, turn), to));
            }
            match placed.shape {
                Shape::Mesh { .. } if body.is_some() => {}
                Shape::Mesh { .. } => all.meshes.push(placed),
                Shape::Box(_) if body.is_none() && tr.rotation == Quat::IDENTITY => {
                    all.boxes.push(placed);
                }
                _ => all.solids.push(placed),
            }
        }
        all
    }

    /// Moves a static that is there already.
    pub fn replace(&mut self, to: Placed, rotation: Quat) {
        for list in [&mut self.boxes, &mut self.solids, &mut self.meshes] {
            if let Some(i) = list.iter().position(|s| s.entity == to.entity) {
                list.swap_remove(i);
                break;
            }
        }
        match to.shape {
            Shape::Mesh { .. } => self.meshes.push(to),
            Shape::Box(_) if rotation == Quat::IDENTITY => self.boxes.push(to),
            _ => self.solids.push(to),
        }
    }

    /// Reads what decides about what is in the way of a character.
    pub fn attend(&mut self, world: &World, walker: Entity, cc: &CharacterController) {
        let held = self.holds.iter().filter(|(by, _)| *by == walker);
        self.held = held.map(|&(_, body)| body).collect();
        self.loads = cc.strength / GRAVITY.abs();
        self.step = cc.step_height;
        self.layers = Layers::of(world, walker);
    }

    /// Finds what is within `reach` of a character and does not hang on it, so that not every look
    /// has to go through everything.
    pub fn look_around(&mut self, world: &World, walker: Entity, pos: DVec3, reach: Vec3) {
        self.origin = DVec3::new(pos.x.floor(), pos.y.floor(), pos.z.floor());
        self.look_near(world, walker, (pos - self.origin).as_vec3(), reach);
    }

    /// The same in the frame that is there already.
    pub fn look_near(&mut self, world: &World, walker: Entity, pos: Vec3, reach: Vec3) {
        let (origin, layers) = (self.origin, self.layers);
        let around = |reach: Vec3, (center, half): (DVec3, Vec3)| {
            let bounds = Aabb::from_center_half((center - origin).as_vec3(), half);
            let space = Aabb::from_center_half(pos, reach);
            space.intersects(bounds).then_some(bounds)
        };
        let meets =
            |s: &Placed| layers.interacts(s.layers) && owner(world, s.entity) != Some(walker);
        // Who is carried or pushed gets as far as what does it.
        let mut far = 0.0f32;
        for m in &self.pushers {
            if around(reach, m.bounds).is_some() {
                far = far.max(m.longest(reach.length()));
            }
        }
        let reach = reach + Vec3::splat(1.5 * far);
        self.pushing.clear();
        for (i, m) in self.pushers.iter().enumerate() {
            if around(reach, m.bounds).is_some() && meets(&m.body) {
                self.pushing.push(i);
            }
        }
        let on_way = |s: &Placed| {
            let mut pushing = self.pushing.iter();
            pushing.any(|&i| self.pushers[i].entity() == s.entity)
                || self.follows.contains(&s.entity)
        };
        let there = |s: &Placed| around(reach, (s.center, s.half)).filter(|_| meets(s));
        self.blocks.clear();
        let all = self.boxes.iter();
        let all = all.filter_map(|b| Some((there(b)?, on_way(b))));
        self.blocks.extend(all);
        let held = |(b, _)| self.held.contains(&b);
        let all = self.solids.iter().enumerate();
        let all = all.filter(|(_, s)| !s.body.is_some_and(held));
        let all = all.filter_map(|(i, s)| Some((there(s)?, i, on_way(s))));
        self.close.clear();
        self.close.extend(all);
        let all = self.meshes.iter().enumerate().filter(|(_, m)| meets(m));
        self.grounds.clear();
        self.grounds.extend(all.map(|(i, m)| (i, on_way(m))));
    }

    pub fn aside(&mut self, near: Near) -> &mut bool {
        match near {
            Near::Block(i) => &mut self.blocks[i].1,
            Near::Solid(i) => &mut self.close[i].2,
            Near::Mesh(i) => &mut self.grounds[i].1,
        }
    }

    /// What a box around `pos` meets first on the next `way` metres in the direction `step`. Only
    /// straight down it looks for a support, which is a bit nearer than the feet if need be.
    pub fn stop(
        &mut self,
        (pos, half): (Vec3, Vec3),
        step: Vec3,
        way: f32,
        voxels: &VoxelWorld,
    ) -> Option<Stop> {
        let alone = self.pusher.is_some();
        let down = step.y == -1.0 && !alone;
        // A support may have risen a little, and who is in a wall by a hair gets no deeper.
        let back = if down { LIFT } else { DRIFT };
        // Of two at the same distance the flatter one, whatever comes first in storage. The top of a
        // side face that is hidden behind a slope is no higher than the slope.
        let ahead = if down { 5.0 * EPS } else { 0.0 };
        let key = |s: &Stop| {
            let way = if s.is_floor() { s.way - ahead } else { s.way };
            (way, -s.normal.y, s.normal.x, s.normal.z)
        };
        let mut best: Option<Stop> = None;
        let mut meet = |way: f32, normal: Vec3, sloped| {
            let stop = Stop {
                way,
                normal,
                sloped,
            };
            if best.as_ref().is_none_or(|b| key(&stop) < key(b)) {
                best = Some(stop);
            }
        };

        let cur = Aabb::from_center_half(pos, half);
        let end = Aabb::from_center_half(pos + step * way, half);
        let swept = Aabb::new(cur.min.min(end.min), cur.max.max(end.max));
        let (low, high) = (cur.min.to_array(), cur.max.to_array());
        let speed = step.to_array();
        let mut block = |obstacle: Aabb| {
            let (min, max) = (obstacle.min.to_array(), obstacle.max.to_array());
            // The part of the way on which both overlap by more than a hair, and the side of the
            // block that is reached last. Who is in the block already is at its nearest side.
            let (mut enter, mut leave, mut side) = (f32::MIN, f32::MAX, (0, f32::MIN));
            for k in 0..3 {
                let (above, below) = (min[k] - high[k], low[k] - max[k]);
                if speed[k] == 0.0 {
                    if above.max(below) >= -EPS {
                        return;
                    }
                    continue;
                }
                let (near, far) = match speed[k] > 0.0 {
                    true => (above, -below),
                    false => (below, -above),
                };
                let at = (near + EPS) / speed[k].abs();
                if if at < 0.0 { near > side.1 } else { at > enter } {
                    side = (k, near);
                }
                enter = enter.max(at);
                leave = leave.min((far - EPS) / speed[k].abs());
            }
            let (axis, gap) = side;
            let at = (gap - EPS) / speed[axis].abs();
            if enter < leave && gap >= -back && at < way {
                let at = if down { at } else { at.max(0.0) };
                meet(at, -UNIT[axis] * speed[axis].signum(), false);
            }
        };
        let more = Vec3::splat(2.0 * EPS);
        let origin = self.origin;
        let min = (origin + (swept.min - more).as_dvec3()).floor();
        let max = (origin + (swept.max + more).as_dvec3()).floor();
        for y in (min.y..=max.y).filter(|_| !alone) {
            for z in min.z..=max.z {
                for x in min.x..=max.x {
                    if voxels.is_solid(IVec3::new(x, y, z)) {
                        let min = DVec3::new(x as f64, y as f64, z as f64);
                        let min = (min - origin).as_vec3();
                        block(Aabb::new(min, min + Vec3::ONE));
                    }
                }
            }
        }
        let stays = |aside: bool| !alone && !(self.still && aside);
        let boxes = self.blocks.iter().filter(|b| swept.intersects(b.0));
        boxes.filter(|b| stays(b.1)).for_each(|b| block(b.0));

        let place = origin + pos.as_dvec3();
        // The gap to a surface is measured across it, or as if it was a floor in a fall.
        let into = |n: Vec3| n.dot(step).max(if down { WALKABLE } else { 0.0 });
        let lift = if down { LIFT } else { 0.0 };
        // A slightly smaller box does not catch on the seams of a wall or floor that it touches.
        let slim = 2.0 * EPS;
        let small = Shape::Box(half - Vec3::splat(slim));
        let length = way + lift + 2.0 * slim;
        let solids = self.close.iter().filter(|c| stays(c.2));
        let solids = solids.map(|(bounds, i, _)| (bounds, &self.solids[*i]));
        let pusher = self.pusher.iter().map(|(bounds, solid)| (bounds, solid));
        for (bounds, solid) in solids.chain(pusher).filter(|s| !s.1.shape.is_mesh()) {
            let carried = |(_, mass)| self.carries && mass <= self.loads;
            if !swept.intersects(*bounds) || solid.body.is_some_and(carried) {
                continue;
            }
            let d = (solid.center - place).as_vec3() - Vec3::Y * lift;
            let (shape, axes) = (&small, &UNIT);
            let met = cast(Posed { shape, axes }, solid.posed(), d, -step * length, EPS);
            // What it touches only stops a way further into it.
            if let Some((t, n)) = met.filter(|(_, n)| n.dot(step) > ALONG) {
                // The side of something does not lift the feet, only what they can stand on.
                let lifts = -n.y > WALKABLE || way == 0.0;
                let least = if lifts { -lift } else { 0.0 };
                let more = slim * n.abs().dot(Vec3::ONE) / into(n);
                let at = t * length - more - lift;
                if at < way || way == 0.0 && at <= 0.0 {
                    meet(at.max(least), -n, true);
                }
            }
        }

        let inside = (half - Vec3::splat(EPS)).to_array();
        let meshes = self.grounds.iter().filter(|g| stays(g.1));
        let meshes = meshes.map(|g| &self.meshes[g.0]);
        for ground in meshes.chain(self.pusher.iter().map(|p| &p.1)) {
            let Shape::Mesh {
                ref mesh,
                scale,
                two_sided,
            } = ground.shape
            else {
                continue;
            };
            let d = (place - ground.center).as_vec3();
            // How far it is in a wall is measured across it, which is longer along the way.
            let deep = if down { back } else { 3.0 * back };
            let shift = step * (0.5 * (way - deep));
            let reach = half + step.abs() * (0.5 * (way + deep));
            let place = (scale, &ground.axes);
            mesh.near(place, &UNIT, (d, shift), reach, &mut self.near);
            for t in &self.near {
                let against = -t.n.dot(step);
                if against.abs() < ALONG || (against < 0.0 && !two_sided) {
                    continue;
                }
                let n = t.n * against.signum();
                // Every side of the box that goes ahead sweeps over a space of its own.
                for axis in (0..3).filter(|&k| speed[k] != 0.0) {
                    let (ahead, size) = (UNIT[axis] * speed[axis].signum(), half.to_array()[axis]);
                    // One that hardly moves sees what is next to it.
                    let turned = f32::from(speed[axis].abs() > 1e-3);
                    let sides = [1, 2].map(|i| {
                        let k = (axis + i) % 3;
                        let skew = turned * speed[k] / speed[axis].abs();
                        let across = UNIT[k] - ahead * skew;
                        let edge = skew * size;
                        [(across, inside[k] - edge), (-across, inside[k] + edge)]
                    });
                    let far = way * speed[axis].abs() + EPS;
                    let Some(part) = clip(ahead, size, sides.as_flattened(), &t.p, 0.0, far) else {
                        continue;
                    };
                    let gap = part.depth();
                    let at = gap / speed[axis].abs();
                    let at = (at - EPS / into(-n)).max(at.min(0.0) - EPS);
                    // At an edge the way across the wall can be the longer one.
                    let across = if down {
                        gap
                    } else {
                        gap.max(at * against.abs())
                    };
                    if gap >= -deep - EPS && across >= -back - EPS && at < way {
                        meet(at, n, true);
                    }
                }
            }
        }
        best
    }

    /// Lifts a box out of what its feet are in, by at most `rise`, and aside along walls that lean
    /// over it. If there is no room for that nothing happens, and the result is what is in the way
    /// and the part of the rise up to there.
    fn lift(
        &mut self,
        pos: &mut Vec3,
        half: Vec3,
        rise: f32,
        voxels: &VoxelWorld,
    ) -> Option<(f32, Stop)> {
        let rise = rise.min(self.climb);
        if rise <= 0.0 {
            return None;
        }
        let (mut to, mut left) = (*pos, rise);
        for tries in 1..=4 {
            let carries = std::mem::replace(&mut self.carries, true);
            let above = self.stop((to, half), Vec3::Y, left, voxels);
            self.carries = carries;
            let Some(stop) = above else {
                *pos = to + Vec3::Y * left;
                self.climb -= rise;
                return None;
            };
            to.y += stop.room();
            left -= stop.room();
            let (out, share) = (level(stop.normal), (1.0 - left / rise).max(0.0));
            if stop.normal.y < -WALKABLE || tries == 4 {
                return Some((share, stop));
            }
            let step = out.normalize_or_zero();
            let way = left * -stop.normal.y / out.length() + EPS;
            // The feet are still in the ground, which can also rise on the way.
            let mut free = |more: &f32| {
                let feet = Vec3::Y * (0.5 * (left + more));
                let body = (to + feet, half - feet);
                self.stop(body, step, way, voxels).is_none()
            };
            let Some(more) = [0.0, STEEPEST * way].into_iter().find(|more| free(more)) else {
                return Some((share, stop));
            };
            left += more;
            to += step * way;
        }
        None
    }

    /// What stops a box on a level way when its feet go over low edges and up gentle slopes, and
    /// what has to be added to its way for that.
    pub fn stop_aside(
        &mut self,
        (pos, half): (Vec3, Vec3),
        step: Vec3,
        way: f32,
        voxels: &VoxelWorld,
    ) -> (Vec3, Option<Stop>) {
        let Some(mut first) = self.stop((pos, half), step, way, voxels) else {
            return (Vec3::ZERO, None);
        };
        first.way = first.room();
        let feet = Vec3::Y * (0.5 * self.climb.min(0.5 * LIFT));
        let mut next = self.stop((pos + feet, half - feet), step, way, voxels);
        for _ in 0..2 {
            let room = next.as_ref().map_or(way, Stop::room);
            if room <= first.way {
                break;
            }
            let mut to = pos + step * room;
            let stop = match self.stop((to, half), -Vec3::Y, 0.0, voxels) {
                Some(steep) if !steep.is_floor() => Stop { way: 0.0, ..steep },
                floor => {
                    let rise = floor.map_or(0.0, |stop| -stop.way);
                    let Some((share, above)) = self.lift(&mut to, half, rise, voxels) else {
                        return (to - pos - step * room, next);
                    };
                    // The ceiling is too low there. It goes along where both come together.
                    let (low, high) = (first.normal, above.normal);
                    let wall = level(low) * high.y.abs() + level(high) * low.y.abs();
                    Stop {
                        way: 0.99 * share * room,
                        normal: wall.normalize_or_zero(),
                        sloped: false,
                    }
                }
            };
            next = Some(stop);
        }
        // A gentle slope does not turn it aside, only what it cannot get over there.
        if let Some(stop) = next.filter(|_| first.is_floor()) {
            (first.normal, first.sloped) = (stop.normal, stop.sloped);
        }
        (Vec3::ZERO, Some(first))
    }

    /// Takes a box that goes along `wall` past an edge that hardly stands out of it.
    fn pass_edge(
        &mut self,
        (pos, half): (Vec3, Vec3),
        wall: Vec3,
        way: Vec3,
        voxels: &VoxelWorld,
    ) -> Option<Vec3> {
        let long = way.length();
        let step = way.normalize_or_zero();
        let (out, far) = (pos + wall * LEDGE, long.max(BEHIND));
        if step == Vec3::ZERO
            || self.stop((pos, half), wall, LEDGE, voxels).is_some()
            || self.stop((out, half), step, far, voxels).is_some()
        {
            return None;
        }
        let back = self.stop((out + way, half), -wall, LEDGE, voxels);
        Some(out + way - wall * back.map_or(LEDGE, |stop| stop.room()))
    }

    /// Up an edge that stops the level way `left`, over it and down on it, as far as there is room.
    /// Nothing if that gets it no further than `gone`. What a character can push is no step.
    fn step_up(
        &mut self,
        (pos, half): (Vec3, Vec3),
        left: Vec3,
        gone: Vec3,
        voxels: &VoxelWorld,
    ) -> Option<Vec3> {
        let long = left.length();
        if self.step <= LIFT || long < 1e-6 {
            return None;
        }
        let step = left / long;
        self.carries = true;
        let above = self.stop((pos, half), Vec3::Y, self.step, voxels);
        let up = above.map_or(self.step, |stop| stop.room());
        let high = pos + Vec3::Y * up;
        let ahead = self.stop((high, half), step, long, voxels);
        let way = ahead.map_or(long, |stop| stop.room());
        let to = high + step * way;
        let floor = self.stop((to, half), -Vec3::Y, up + LIFT, voxels);
        self.carries = false;
        let to = to - Vec3::Y * floor.filter(Stop::is_floor)?.way;
        let further = way * way > level(gone).length_sq() + 1e-6;
        (further && to.y - pos.y > LIFT).then_some(to)
    }

    /// Moves a box up or down and then to the side, along whatever is in its way. Takes that part
    /// out of the velocity and returns the new centre and whether the box stands on something.
    fn walk(
        &mut self,
        (center, half): (DVec3, Vec3),
        velocity: &mut Vec3,
        dt: f32,
        follow: bool,
        voxels: &VoxelWorld,
    ) -> (DVec3, bool) {
        let rise = velocity.y * dt;
        let falls = rise <= 0.0;
        let mut left = level(*velocity * dt);
        let start = (center - self.origin).as_vec3();
        let mut pos = start;
        let (mut grounded, mut sloped) = (false, false);
        let mut walls = Walls::default();
        self.climb = LIFT;
        // Up and down first for stable stepping and grounding.
        let up = if falls { -Vec3::Y } else { Vec3::Y };
        let mut way = rise.abs();
        // What slopes and turned walls leave of the fall.
        let mut slid = 0.0;
        if let Some(stop) = self.stop((pos, half), up, way, voxels) {
            if stop.is_floor() {
                (grounded, sloped) = (true, stop.sloped);
                velocity.y = 0.0;
            } else {
                let n = stop.normal;
                if n.y > -WALKABLE {
                    // Otherwise a steep slope would carry up everyone who keeps walking against it.
                    let wall = level(n).normalize_or_zero();
                    walls.add(wall);
                    left = slide(left, wall);
                    *velocity = slide(*velocity, wall);
                }
                let rest = slide(up * (way - stop.way), n);
                left += level(rest);
                slid = -rest.y;
                if slid < 0.0 {
                    // A hair more, or it would still touch what leans over it.
                    left += level(n).normalize_or_zero() * EPS;
                }
                *velocity = slide(*velocity, n);
            }
            way = stop.way;
        }
        if way >= 0.0 {
            pos += up * way;
        } else if falls {
            self.lift(&mut pos, half, -way, voxels);
        }

        let (foot, wanted, mut wall) = (pos, left, false);
        for _ in 0..5 {
            let rest = walls.along(left);
            let way = rest.length();
            if way < 1e-7 {
                break;
            }
            let step = rest / way;
            let (rise, stop) = self.stop_aside((pos, half), step, way, voxels);
            let gone = stop.as_ref().map_or(way, Stop::room);
            pos += step * gone + rise;
            let Some(stop) = stop else {
                break;
            };
            left *= 1.0 - gone / way;
            wall |= stop.normal.y.abs() < WALKABLE;
            // It has climbed as much as it can in one step.
            if self.climb < 1e-4 {
                break;
            }
            // A gentle slope is climbed bit by bit, unless it begins above the feet.
            if stop.is_floor() && gone > 0.0 {
                continue;
            }
            if stop.normal.y < -WALKABLE {
                // In the air it goes down along a ceiling.
                let under = slide(left, stop.normal);
                if self.stop((pos, half), -Vec3::Y, -under.y, voxels).is_none() {
                    pos.y += under.y;
                    left = level(under);
                    *velocity = slide(*velocity, stop.normal);
                    continue;
                }
            }
            let known = walls.count;
            walls.add(level(stop.normal).normalize_or_zero());
            if known > 0 && walls.along(left) == Vec3::ZERO {
                // Of the walls of this corner one may be just a low edge of the other.
                for wall in [walls.all[known - 1], walls.all[known]] {
                    let rest = slide(left, wall);
                    if let Some(past) = self.pass_edge((pos, half), wall, rest, voxels) {
                        pos = past;
                        walls.all[known - 1] = wall;
                        walls.count = known;
                        break;
                    }
                }
                break;
            }
        }
        self.stepped = 0.0;
        if wall
            && falls
            && follow
            && let Some(to) = self.step_up((foot, half), wanted, pos - foot, voxels)
        {
            self.stepped = to.y - foot.y;
            velocity.y = 0.0;
            return (self.origin + to.as_dvec3(), true);
        }
        let aside = walls.along(level(*velocity));
        (velocity.x, velocity.z) = (aside.x, aside.z);
        if self.meshes.is_empty() && self.solids.is_empty() {
            return (self.origin + pos.as_dvec3(), grounded);
        }
        if slid < -1e-7 {
            // Up along a wall that leans over.
            let above = self.stop((pos, half), Vec3::Y, -slid, voxels);
            pos.y += above.map_or(-slid, |stop| stop.room());
        }
        // Down along a steep slope, or up or down with a gentle one.
        let gone = pos - start;
        let way = match falls && (follow || grounded) {
            _ if slid > 1e-7 => slid,
            true => LIFT.max(STEEPEST * gone.x.hypot(gone.z)),
            false => 0.0,
        };
        match self.stop((pos, half), -Vec3::Y, way, voxels) {
            Some(stop) if slid > 1e-7 || sloped || stop.sloped => {
                pos.y -= stop.way.max(0.0);
                self.lift(&mut pos, half, -stop.way, voxels);
                grounded |= falls && stop.is_floor();
            }
            None if slid > 1e-7 => pos.y -= slid,
            _ => {}
        }
        // Held between steep slopes.
        grounded |= slid > 1e-7 && start.y - pos.y < 0.1 * -rise;
        if grounded {
            velocity.y = velocity.y.max(0.0);
        }
        (self.origin + pos.as_dvec3(), grounded)
    }
}

/// A character after its step.
pub(crate) struct Walker {
    pub entity: Entity,
    /// Velocity and greatest force with which it pushes bodies.
    pub push: Vec3,
    pub strength: f32,
    /// The way that it has gone.
    pub way: Vec3,
}

pub(crate) fn step_characters(
    world: &mut World,
    voxels: &VoxelWorld,
    dt: f32,
    before: impl Fn(Entity, (DVec3, Quat)) -> Option<(DVec3, Quat)>,
) -> Vec<Walker> {
    let chars: Vec<(Entity, CharacterController)> = world
        .iter::<CharacterController>()
        .filter(|(e, _)| !world.has::<Inactive>(*e))
        .map(|(e, &c)| (e, c))
        .collect();
    if chars.is_empty() {
        return Vec::new();
    }
    let mut obstacles = Obstacles::collect(world, before);
    let mut walkers = Vec::with_capacity(chars.len());
    for (entity, mut cc) in chars {
        let Some(pos) = world.get::<TransformComponent>(entity).map(|t| t.position) else {
            continue;
        };
        // The game can set what the editor refuses.
        if !pos.is_finite() || cc.validate().is_err() {
            continue;
        }
        let near = cc.half_extents + Vec3::splat(1.0 + cc.velocity.length() * dt);
        if !is_loaded(voxels, pos, near) {
            continue;
        }
        obstacles.attend(world, entity, &cc);
        cc.velocity.y = (cc.velocity.y + GRAVITY * dt).max(-MAX_FALL);
        let (wanted, half) = (cc.velocity, cc.half_extents);
        // Slopes can turn a fall aside and make a way longer.
        let step = Vec3::Y * cc.step_height;
        let reach = half + step + Vec3::splat(1.0 + 3.0 * wanted.length() * dt);
        obstacles.look_around(world, entity, pos, reach);
        let start = (pos - obstacles.origin).as_vec3();
        let ride = obstacles.ride((start, half), cc.grounded, 1.0, voxels);
        cc.yaw += ride.turn;
        let mut place = ride.pos;
        cc.squeezed = ride.squeezed;
        if !cc.squeezed {
            let out = obstacles.way_out(world, entity, (place, half), voxels);
            cc.squeezed = out.is_none();
            place = out.unwrap_or(place);
        }
        let rode = place - start;
        let place = (obstacles.origin + place.as_dvec3(), half);
        let (next_pos, grounded) = obstacles.walk(place, &mut cc.velocity, dt, cc.grounded, voxels);
        (cc.grounded, cc.stepped) = (grounded, obstacles.stepped);
        let way = (next_pos - pos).as_vec3();
        // A blocked character keeps pushing sideways and upwards, but does not press down with its
        // weight. On a slope it takes along what lies on its head. A step up throws that no higher
        // than the step.
        let up = if wanted.y > 0.0 {
            wanted.y
        } else {
            let rise = (way.y - rode.y - cc.stepped) / dt;
            let step = (-2.0 * GRAVITY * cc.stepped).sqrt();
            cc.velocity.y.max(rise.max(step))
        };
        walkers.push(Walker {
            entity,
            push: Vec3::new(wanted.x, up, wanted.z) + rode / dt,
            strength: cc.strength,
            way,
        });
        if let Some(tr) = world.get_mut::<TransformComponent>(entity) {
            tr.position = next_pos;
        }
        if let Some(dst) = world.get_mut::<CharacterController>(entity) {
            *dst = cc;
        }
    }
    walkers
}

/// Casts a ray against both ECS colliders and `VoxelWorld`, returning the closest hit. It goes
/// through zones, for which there is `pick_zone`, and ends where terrain is not loaded.
pub fn pick_entity_or_voxel(
    world: &World,
    voxels: &VoxelWorld,
    ray: Ray,
    max_dist: f32,
) -> Option<PickHit> {
    pick_among(world, voxels, ray, max_dist, |_| true)
}

/// The same for a tool that looks at the world from outside: terrain that is not loaded hides
/// nothing from it.
pub fn pick_from_outside(
    world: &World,
    voxels: &VoxelWorld,
    ray: Ray,
    max_dist: f32,
) -> Option<PickHit> {
    pick(world, voxels, ray, max_dist, |_| true)
}

/// The same for a ray that only meets blocks and the colliders of objects that `is_met` lets
/// through.
pub fn pick_among(
    world: &World,
    voxels: &VoxelWorld,
    ray: Ray,
    max_dist: f32,
    is_met: impl Fn(Entity) -> bool,
) -> Option<PickHit> {
    let way = loaded_way(voxels, ray.origin, ray.dir, max_dist);
    pick(world, voxels, ray, way, is_met)
}

/// The same for a ray that meets blocks and whatever interacts with `layers`.
pub fn pick_on_layers(
    world: &World,
    voxels: &VoxelWorld,
    ray: Ray,
    max_dist: f32,
    layers: Layers,
) -> Option<PickHit> {
    pick_among(world, voxels, ray, max_dist, |entity| {
        let body = body_of(world, entity).unwrap_or(entity);
        layers.interacts(Layers::of(world, body))
    })
}

fn pick(
    world: &World,
    voxels: &VoxelWorld,
    ray: Ray,
    max_dist: f32,
    is_met: impl Fn(Entity) -> bool,
) -> Option<PickHit> {
    let is_solid = |id| voxels.blocks.is_solid(id);
    let voxel = raycast_blocks(voxels, ray.origin, ray.dir, max_dist, is_solid);
    let mut limit = voxel.map_or(max_dist, |v| v.distance);
    let mut best = voxel.map(PickHit::Voxel);

    for (entity, tr, shape, _) in colliders(world) {
        let hit = shape.raycast(middle(tr, &shape), tr.rotation, ray, limit);
        if let Some((distance, normal)) = hit.filter(|_| is_met(entity)) {
            limit = distance;
            best = Some(PickHit::Entity {
                entity,
                distance,
                normal,
            });
        }
    }
    best
}

/// For each of `ends`: how many objects stand between it and `from`. An object that is one of the
/// two, moves with it or holds it does not count.
pub fn objects_between(world: &World, from: (Entity, DVec3), ends: &[(Entity, DVec3)]) -> Vec<u32> {
    const GAP: f32 = 1e-3;
    let rays = ends.iter().map(|&(e, at)| {
        let way = (at - from.1).as_vec3();
        let dir = way.normalize_or_zero();
        let ray = |from: DVec3, dir: Vec3| Ray::new(from + (dir * GAP).as_dvec3(), dir);
        let length = way.length() - 2.0 * GAP;
        (e, length, ray(from.1, dir), ray(at, -dir), 0)
    });
    let mut rays: Vec<_> = rays.collect();
    if rays.is_empty() {
        return Vec::new();
    }
    let longest = rays
        .iter()
        .fold(0.0, |longest: f32, ray| longest.max(ray.1));
    let mut bodies = Bodies::default();
    for (entity, tr, shape, _) in colliders(world) {
        let (center, radius) = (middle(tr, &shape), shape.outer_radius());
        if (center - from.1).as_vec3().length() > longest + radius * 1.001 + GAP {
            continue;
        }
        for (end, length, there, back, count) in &mut rays {
            // Most things are nowhere near.
            let offset = (center - there.origin).as_vec3();
            let nearest = there.dir * offset.dot(there.dir).clamp(0.0, length.max(0.0));
            if *length <= 0.0 || (offset - nearest).length() > radius * 1.001 {
                continue;
            }
            // From inside a shape a ray meets it at once.
            let stands = |ray: &Ray| {
                let hit = shape.raycast(center, tr.rotation, *ray, *length);
                hit.is_some_and(|(distance, _)| distance > 0.0 || shape.is_mesh())
            };
            let meets = match shape.is_mesh() {
                true => stands(there) || stands(back),
                false => stands(there) && stands(back),
            };
            let mut belongs = |to: Entity| {
                let body = bodies.of(world, entity);
                entity == to || body.is_some() && body == bodies.of(world, to)
            };
            if meets && !belongs(from.0) && !belongs(*end) {
                *count += 1;
            }
        }
    }
    rays.into_iter().map(|ray| ray.4).collect()
}

/// The zone whose box the ray enters first. A zone it starts in does not count.
pub fn pick_zone(world: &World, ray: Ray, max_dist: f32) -> Option<Entity> {
    let zones = world.iter::<Trigger>().filter_map(|(entity, _)| {
        if world.has::<Inactive>(entity) {
            return None;
        }
        let (center, rotation, half) = collider_box(world, entity)?;
        let (distance, _) = Shape::Box(half).raycast(center, rotation, ray, max_dist)?;
        (distance > 0.0).then_some((entity, distance))
    });
    let nearest = zones.min_by(|a, b| a.1.total_cmp(&b.1));
    nearest.map(|(entity, _)| entity)
}
