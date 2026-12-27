use crate::mesh::Tri;
use crate::narrow::{Posed, UNIT, cast, clip};
use crate::parts::{Bodies, MAX_DEPTH, moving_body};
use crate::shape::{Shape, axes_of, collider_box, colliders, middle};
use crate::{CharacterController, GRAVITY, Joint, RigidBody, Trigger};
use v2_ecs::{Entity, Parent, TransformComponent, World};
use v2_math::{Aabb, DVec3, IVec3, Quat, Ray, Vec3};
use v2_world::{VoxelHit, VoxelWorld, raycast_voxels};

const EPS: f32 = 1e-4;
/// A support that rises by up to this much in one step still carries the character.
const LIFT: f32 = 0.05;
/// Walls of a mesh push a character out again that is in them by up to this much.
const DRIFT: f32 = 0.01;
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
struct Obstacles {
    /// Static boxes that are not turned.
    boxes: Vec<(Aabb, Entity)>,
    /// Everything else that has an inside, with its bounds.
    solids: Vec<(Aabb, Placed)>,
    meshes: Vec<Placed>,
    /// The boxes, solids and meshes that a character can meet in this step.
    close: [Vec<usize>; 3],
    near: Vec<Tri>,
    /// How far a character may still rise in this step.
    climb: f32,
    /// Whether bodies up to a mass of `loads` are not in the way, because the character takes them
    /// along.
    carries: bool,
    loads: f32,
    /// Bodies joined to the character, which do not collide with it.
    held: Vec<Entity>,
}

struct Placed {
    entity: Entity,
    /// The body that it is or belongs to, if it is able to move, and its mass.
    body: Option<(Entity, f32)>,
    shape: Shape,
    center: DVec3,
    axes: [Vec3; 3],
}

/// What a character meets on its way in one direction.
struct Stop {
    /// How far it gets, less than nothing if a support has risen or if it is in a wall of a mesh.
    way: f32,
    normal: Vec3,
    /// Whether it can be a slope.
    sloped: bool,
}

impl Stop {
    fn is_floor(&self) -> bool {
        self.normal.y > WALKABLE
    }

    fn room(&self) -> f32 {
        self.way.max(0.0)
    }
}

impl Placed {
    fn posed(&self) -> Posed<'_> {
        Posed {
            shape: &self.shape,
            axes: &self.axes,
        }
    }
}

/// Upright walls that a character has met in a step, by their normals.
#[derive(Default)]
struct Walls {
    all: [Vec3; 8],
    count: usize,
}

impl Walls {
    fn add(&mut self, normal: Vec3) {
        if normal != Vec3::ZERO && self.count < self.all.len() {
            self.all[self.count] = normal;
            self.count += 1;
        }
    }

    /// What is left of a level way that leads into none of the walls. In a corner that is nothing.
    fn along(&self, way: Vec3) -> Vec3 {
        let walls = &self.all[..self.count];
        let least = -ALONG * way.length();
        let free = |way: &Vec3| walls.iter().all(|n| way.dot(*n) >= least);
        let aside = walls.iter().map(|&n| slide(way, n));
        let mut ways = std::iter::once(way).chain(aside);
        ways.find(free).unwrap_or(Vec3::ZERO)
    }
}

/// Takes the part of a way out that leads into a wall.
fn slide(way: Vec3, normal: Vec3) -> Vec3 {
    way - normal * way.dot(normal).min(0.0)
}

/// The level part of a direction.
fn level(v: Vec3) -> Vec3 {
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
    fn collect(world: &World) -> Self {
        let mut all = Self::default();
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
                shape,
                center,
                axes,
            };
            match placed.shape {
                Shape::Mesh { .. } if body.is_some() => {}
                Shape::Mesh { .. } => all.meshes.push(placed),
                Shape::Box(half) if body.is_none() && tr.rotation == Quat::IDENTITY => {
                    let bounds = Aabb::from_center_half(tr.position.as_vec3(), half);
                    all.boxes.push((bounds, e));
                }
                _ => {
                    let half = placed.shape.extents(&axes);
                    let bounds = Aabb::from_center_half(center.as_vec3(), half);
                    all.solids.push((bounds, placed));
                }
            }
        }
        all
    }

    /// Finds what reaches into `space` and does not hang on the character, so that not every look
    /// has to go through everything.
    fn look_around(&mut self, world: &World, walker: Entity, space: Aabb) {
        let there = |b: &Aabb, e| space.intersects(*b) && owner(world, e) != Some(walker);
        let [boxes, solids, meshes] = &mut self.close;
        boxes.clear();
        solids.clear();
        meshes.clear();
        let all = self.boxes.iter().enumerate();
        boxes.extend(all.filter(|(_, (b, e))| there(b, *e)).map(|(i, _)| i));
        let held = |(b, _)| self.held.contains(&b);
        let all = self.solids.iter().enumerate();
        let all = all.filter(|(_, (b, s))| there(b, s.entity) && !s.body.is_some_and(held));
        solids.extend(all.map(|(i, _)| i));
        let all = self.meshes.iter().enumerate();
        let all = all.filter(|(_, mesh)| owner(world, mesh.entity) != Some(walker));
        meshes.extend(all.map(|(i, _)| i));
    }

    /// What a box around `pos` meets first on the next `way` metres in the direction `step`, which
    /// is level or straight up or down.
    fn stop(
        &mut self,
        (pos, half): (Vec3, Vec3),
        step: Vec3,
        way: f32,
        voxels: &VoxelWorld,
    ) -> Option<Stop> {
        let down = step.y < 0.0;
        // A support may have risen a little.
        let back = if down { LIFT } else { EPS };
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
            // block that is reached last.
            let (mut enter, mut leave, mut side) = (f32::MIN, f32::MAX, (0, 0.0));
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
                if at > enter {
                    (enter, side) = (at, (k, near));
                }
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
        let min = (swept.min - more).as_dvec3().floor();
        let max = (swept.max + more).as_dvec3().floor();
        for y in min.y..=max.y {
            for z in min.z..=max.z {
                for x in min.x..=max.x {
                    if voxels.is_solid(IVec3::new(x, y, z)) {
                        let min = Vec3::new(x as f32, y as f32, z as f32);
                        block(Aabb::new(min, min + Vec3::ONE));
                    }
                }
            }
        }
        let boxes = self.close[0].iter().map(|&i| self.boxes[i].0);
        boxes.filter(|b| swept.intersects(*b)).for_each(&mut block);

        // The gap to a surface is measured across it, or as if it was a floor in a fall.
        let into = |n: Vec3| n.dot(step).max(if down { WALKABLE } else { 0.0 });
        let lift = if down { LIFT } else { 0.0 };
        // A slightly smaller box does not catch on the seams of a wall or floor that it touches.
        let slim = 2.0 * EPS;
        let small = Shape::Box(half - Vec3::splat(slim));
        let length = way + lift + 2.0 * slim;
        for (bounds, solid) in self.close[1].iter().map(|&i| &self.solids[i]) {
            let carried = |(_, mass)| self.carries && mass <= self.loads;
            if !swept.intersects(*bounds) || solid.body.is_some_and(carried) {
                continue;
            }
            let d = (solid.center - pos.as_dvec3()).as_vec3() - Vec3::Y * lift;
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
        // A box that rises beside a wall gets into it a little.
        let back = back.max(DRIFT);
        for ground in self.close[2].iter().map(|&i| &self.meshes[i]) {
            let Shape::Mesh {
                ref mesh,
                scale,
                two_sided,
            } = ground.shape
            else {
                continue;
            };
            let d = (pos.as_dvec3() - ground.center).as_vec3();
            let shift = step * (0.5 * (way - back));
            let reach = half + step.abs() * (0.5 * (way + back));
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
                    if gap >= -back - EPS && at < way {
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
            self.carries = true;
            let above = self.stop((to, half), Vec3::Y, left, voxels);
            self.carries = false;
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
    fn stop_aside(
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
        let mut pos = center.as_vec3();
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
                *velocity = slide(*velocity, n);
            }
            way = stop.way;
        }
        if way >= 0.0 {
            pos += up * way;
        } else if falls {
            self.lift(&mut pos, half, -way, voxels);
        }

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
        let aside = walls.along(level(*velocity));
        (velocity.x, velocity.z) = (aside.x, aside.z);
        if self.meshes.is_empty() && self.solids.is_empty() {
            return (pos.as_dvec3(), grounded);
        }
        if slid < -1e-7 {
            // Up along a wall that leans over.
            let above = self.stop((pos, half), Vec3::Y, -slid, voxels);
            pos.y += above.map_or(-slid, |stop| stop.room());
        }
        if !self.meshes.is_empty() {
            // A mesh that the game moves pushes the box, as far as there is room behind it.
            for side in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
                let stop = self.stop((pos, half), side, 0.0, voxels);
                if let Some(stop) = stop.filter(|stop| stop.way < -0.5 * DRIFT) {
                    let behind = self.stop((pos, half), -side, -stop.way, voxels);
                    pos -= side * behind.map_or(-stop.way, |stop| stop.room());
                }
            }
        }
        // Down along a steep slope, or up or down with a gentle one.
        let gone = pos - center.as_vec3();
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
        grounded |= slid > 1e-7 && center.y - (pos.y as f64) < 0.1 * -rise as f64;
        if grounded {
            velocity.y = velocity.y.max(0.0);
        }
        (pos.as_dvec3(), grounded)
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

pub(crate) fn step_characters(world: &mut World, voxels: &VoxelWorld, dt: f32) -> Vec<Walker> {
    let chars: Vec<(Entity, CharacterController)> = world
        .iter::<CharacterController>()
        .map(|(e, &c)| (e, c))
        .collect();
    if chars.is_empty() {
        return Vec::new();
    }
    let mut obstacles = Obstacles::collect(world);
    let joints = world.iter::<Joint>().filter(|(_, j)| !j.to_world);
    let ends = joints.flat_map(|(e, j)| [(e, j.target), (j.target, e)]);
    let holds: Vec<_> = ends
        .filter(|&(e, _)| world.has::<CharacterController>(e))
        .filter_map(|(e, other)| Some((e, moving_body(world, other)?)))
        .collect();
    let mut walkers = Vec::with_capacity(chars.len());
    for (entity, mut cc) in chars {
        let Some(pos) = world.get::<TransformComponent>(entity).map(|t| t.position) else {
            continue;
        };
        // The game can set what the editor refuses.
        if !pos.is_finite() || cc.validate().is_err() {
            continue;
        }
        let held = holds.iter().filter(|(by, _)| *by == entity);
        obstacles.held = held.map(|&(_, body)| body).collect();
        obstacles.loads = cc.strength / GRAVITY.abs();
        cc.velocity.y += GRAVITY * dt;
        let wanted = cc.velocity;
        // Slopes can turn a fall aside and make a way longer.
        let reach = Vec3::splat(1.0 + 3.0 * wanted.length() * dt);
        let space = Aabb::from_center_half(pos.as_vec3(), cc.half_extents + reach);
        obstacles.look_around(world, entity, space);
        let place = (pos, cc.half_extents);
        let (next_pos, grounded) = obstacles.walk(place, &mut cc.velocity, dt, cc.grounded, voxels);
        cc.grounded = grounded;
        let way = (next_pos - pos).as_vec3();
        // A blocked character keeps pushing sideways and upwards, but does not press down with its
        // weight. On a slope it takes along what lies on its head.
        let up = if wanted.y > 0.0 {
            wanted.y
        } else {
            cc.velocity.y.max(way.y / dt)
        };
        walkers.push(Walker {
            entity,
            push: Vec3::new(wanted.x, up, wanted.z),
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
/// through zones, for which there is `pick_zone`.
pub fn pick_entity_or_voxel(
    world: &World,
    voxels: &VoxelWorld,
    ray: Ray,
    max_dist: f32,
) -> Option<PickHit> {
    let voxel = raycast_voxels(voxels, ray.origin, ray.dir, max_dist);
    let mut limit = voxel.map_or(max_dist, |v| v.distance);
    let mut best = voxel.map(PickHit::Voxel);

    for (entity, tr, shape, _) in colliders(world) {
        let hit = shape.raycast(middle(tr, &shape), tr.rotation, ray, limit);
        if let Some((distance, normal)) = hit {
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

/// The zone whose box the ray enters first. A zone it starts in does not count.
pub fn pick_zone(world: &World, ray: Ray, max_dist: f32) -> Option<Entity> {
    let zones = world.iter::<Trigger>().filter_map(|(entity, _)| {
        let (center, rotation, half) = collider_box(world, entity)?;
        let (distance, _) = Shape::Box(half).raycast(center, rotation, ray, max_dist)?;
        (distance > 0.0).then_some((entity, distance))
    });
    let nearest = zones.min_by(|a, b| a.1.total_cmp(&b.1));
    nearest.map(|(entity, _)| entity)
}
