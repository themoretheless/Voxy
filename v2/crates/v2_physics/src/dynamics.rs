//! Owns everything that has to survive between steps: contact impulses and the last known pose
//! of every collider, which is how sleeping bodies notice that their support has changed.
use crate::character::{Obstacles, step_characters};
use crate::contact::{Body, Cached, Contact, Material, SLOP, solve};
use crate::narrow::{Posed, collide};
use crate::shape::{Shape, axes_of};
use crate::{BoxCollider, CharacterController, GRAVITY, RigidBody, SphereCollider};
use v2_ecs::{Entity, TransformComponent, World};
use v2_math::{DVec3, IVec3, Quat, Ray, Vec3};
use v2_world::{ChunkPos, VoxelWorld, raycast_voxels};

/// Distance at which contacts are created before the surfaces meet.
const MARGIN: f32 = 0.02;
/// Width of the strip along block edges that is treated with care.
const LIP: f32 = 0.02;
const SLEEP_SPEED: f32 = 0.08;
const SLEEP_TIME: f32 = 0.5;
const VOXELS: u64 = u64::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Static,
    Character,
    Dynamic,
}

#[derive(Clone, Copy, Debug)]
struct Proxy {
    entity: Entity,
    kind: Kind,
    shape: Shape,
    pos: DVec3,
    rot: Quat,
    axes: [Vec3; 3],
    /// Bounds half size, grown by this step's motion.
    reach: Vec3,
    /// Motion that the contact margin has to cover.
    travel: f32,
    rb: RigidBody,
    voxel_stamp: u64,
}

impl Proxy {
    fn awake(&self) -> bool {
        self.kind == Kind::Dynamic && !self.rb.sleeping
    }

    fn moving(&self) -> bool {
        self.kind != Kind::Static && !self.rb.sleeping && self.speed() > SLEEP_SPEED
    }

    fn speed(&self) -> f32 {
        self.rb.velocity.length() + self.rb.angular_velocity.length() * self.shape.outer_radius()
    }

    fn overlaps(&self, other: &Self) -> bool {
        let d = other.pos - self.pos;
        let r = self.reach + other.reach;
        d.x.abs() <= r.x as f64 && d.y.abs() <= r.y as f64 && d.z.abs() <= r.z as f64
    }

    fn same_place(&self, other: &Self) -> bool {
        self.pos == other.pos && self.rot == other.rot && self.shape == other.shape
    }

    fn id(&self) -> u64 {
        (self.entity.index as u64) << 32 | self.entity.generation as u64
    }

    fn posed(&self) -> Posed<'_> {
        Posed {
            shape: self.shape,
            axes: &self.axes,
        }
    }
}

/// Rigid body simulation of one world.
#[derive(Debug, Default)]
pub struct Physics {
    seen: Vec<Proxy>,
    cache: Vec<Cached>,
    proxies: Vec<Proxy>,
    pairs: Vec<(u32, u32)>,
    order: Vec<(f64, f64, u32)>,
    contacts: Vec<Contact>,
    bodies: Vec<Body>,
}

impl Physics {
    pub fn step(&mut self, world: &mut World, voxels: &VoxelWorld, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        if dt == 0.0 {
            return;
        }
        let obstacles = Obstacles::collect(world);
        let walkers = step_characters(world, voxels, &obstacles, dt);

        self.gather(world, &walkers, dt);
        self.wake_disturbed(voxels);
        self.find_pairs();
        if self.wake_hit() {
            self.find_pairs();
        }
        self.build_bodies(dt);
        self.build_contacts(voxels);
        solve(&mut self.bodies, &mut self.contacts, dt);
        self.finish(world, voxels, dt);
    }

    fn gather(&mut self, world: &World, walkers: &[(Entity, Vec3)], dt: f32) {
        self.proxies.clear();
        let boxes = world.iter::<BoxCollider>().map(|(e, _)| e);
        let spheres = world
            .iter::<SphereCollider>()
            .map(|(e, _)| e)
            .filter(|&e| !world.has::<BoxCollider>(e));
        for entity in boxes.chain(spheres) {
            let Some(tr) = world.get::<TransformComponent>(entity) else {
                continue;
            };
            let Some((shape, is_static)) = Shape::of(world, entity, tr.scale) else {
                continue;
            };
            let (kind, rb) = match world.get::<RigidBody>(entity) {
                _ if is_static => (Kind::Static, RigidBody::default()),
                Some(&rb) => (Kind::Dynamic, rb),
                None => continue,
            };
            self.push(entity, kind, shape, tr.position, tr.rotation, rb, dt);
        }
        for &(entity, velocity) in walkers {
            let (Some(tr), Some(cc)) = (
                world.get::<TransformComponent>(entity),
                world.get::<CharacterController>(entity),
            ) else {
                continue;
            };
            let rb = RigidBody {
                velocity,
                ..RigidBody::default()
            };
            let shape = Shape::Box(cc.half_extents);
            let kind = Kind::Character;
            self.push(entity, kind, shape, tr.position, Quat::IDENTITY, rb, dt);
        }
        // Results must not depend on the order of component storage.
        self.proxies.sort_unstable_by_key(|p| p.entity);
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        entity: Entity,
        kind: Kind,
        shape: Shape,
        pos: DVec3,
        rot: Quat,
        rb: RigidBody,
        dt: f32,
    ) {
        let axes = axes_of(rot);
        let mut p = Proxy {
            entity,
            kind,
            shape,
            pos,
            rot,
            axes,
            reach: shape.extents(&axes) + Vec3::splat(MARGIN),
            travel: 0.0,
            rb,
            voxel_stamp: 0,
        };
        if kind != Kind::Static && !rb.sleeping {
            p.travel = p.speed() * dt + GRAVITY.abs() * dt * dt;
            p.reach += Vec3::splat(p.travel);
        }
        self.proxies.push(p);
    }

    /// Wakes bodies that were pushed or moved from outside, and everything around a collider
    /// that appeared, disappeared or changed.
    fn wake_disturbed(&mut self, voxels: &VoxelWorld) {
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
                continue;
            }
            match before {
                Some(o) if o.same_place(p) => {
                    p.voxel_stamp = o.voxel_stamp;
                    if p.rb.sleeping && (p.speed() > 0.0 || voxel_stamp(voxels, p) != o.voxel_stamp)
                    {
                        wake(p);
                    }
                }
                _ => {
                    changed.extend(before);
                    changed.push(*p);
                    wake(p);
                }
            }
        }
        changed.extend(old);
        for p in self.proxies.iter_mut().filter(|p| p.rb.sleeping) {
            if changed.iter().any(|c| c.overlaps(p)) {
                wake(p);
            }
        }
    }

    /// Sweep along the axis on which the colliders are spread the most.
    fn find_pairs(&mut self) {
        self.pairs.clear();
        self.order.clear();
        let n = self.proxies.len().max(1) as f64;
        let (mut sum, mut sum_sq) = ([0.0; 3], [0.0; 3]);
        for p in &self.proxies {
            for (i, x) in p.pos.to_array().into_iter().enumerate() {
                sum[i] += x;
                sum_sq[i] += x * x;
            }
        }
        let spread = |i: usize| sum_sq[i] - sum[i] * sum[i] / n;
        let axis = (1..3).fold(0, |b, i| if spread(i) > spread(b) { i } else { b });
        for (i, p) in self.proxies.iter().enumerate() {
            let (x, r) = (p.pos.to_array()[axis], p.reach.to_array()[axis] as f64);
            self.order.push((x - r, x + r, i as u32));
        }
        self.order
            .sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        for (i, &(_, max, pi)) in self.order.iter().enumerate() {
            let a = &self.proxies[pi as usize];
            for &(min, _, pj) in &self.order[i + 1..] {
                if min > max {
                    break;
                }
                let b = &self.proxies[pj as usize];
                // Something here has to be able to move, or to be woken by a character.
                let relevant = a.awake() || b.awake() || a.moving() || b.moving();
                if relevant && (a.kind == Kind::Dynamic || b.kind == Kind::Dynamic) && a.overlaps(b)
                {
                    self.pairs.push((pi.min(pj), pi.max(pj)));
                }
            }
        }
        self.pairs.sort_unstable();
    }

    fn wake_hit(&mut self) -> bool {
        let mut woken = false;
        for &(a, b) in &self.pairs {
            for (x, y) in [(a, b), (b, a)] {
                if self.proxies[x as usize].moving() && self.proxies[y as usize].rb.sleeping {
                    wake(&mut self.proxies[y as usize]);
                    woken = true;
                }
            }
        }
        woken
    }

    fn build_bodies(&mut self, dt: f32) {
        self.bodies.clear();
        for p in &self.proxies {
            let mut body = Body {
                rot: p.rot,
                ..Body::default()
            };
            if p.kind == Kind::Character {
                body.v = p.rb.velocity;
            } else if p.awake() {
                let inv = p.shape.inverse_inertia(p.rb.mass);
                body.inv_mass = 1.0 / p.rb.mass;
                body.inv_inertia = world_tensor(&p.axes, inv);
                body.v = p.rb.velocity;
                body.w = gyroscopic(p.rb.angular_velocity, p.rot, inv, dt);
                body.gravity = Vec3::new(0.0, GRAVITY * p.rb.gravity_scale, 0.0);
                body.angular_damping = p.rb.angular_damping;
            }
            self.bodies.push(body);
        }
        // The last body stands for all voxels.
        self.bodies.push(Body::default());
    }

    fn build_contacts(&mut self, voxels: &VoxelWorld) {
        self.contacts.clear();
        for &(i, j) in &self.pairs {
            let (a, b) = (&self.proxies[i as usize], &self.proxies[j as usize]);
            if !a.awake() && !b.awake() {
                continue;
            }
            let d = (b.pos - a.pos).as_vec3();
            let margin = MARGIN + a.travel + b.travel;
            let Some(m) = collide(a.posed(), b.posed(), d, margin) else {
                continue;
            };
            let pick = |f: fn(&RigidBody) -> f32| match (a.kind, b.kind) {
                (Kind::Dynamic, Kind::Dynamic) => f(&a.rb).max(f(&b.rb)),
                (Kind::Dynamic, _) => f(&a.rb),
                _ => f(&b.rb),
            };
            let material = Material {
                friction: pick(|rb| rb.friction),
                restitution: pick(|rb| rb.restitution),
            };
            let near = 0.2 * a.shape.inner_radius().min(b.shape.inner_radius());
            self.contacts.push(Contact::new(
                (i as usize, j as usize),
                (a.id(), b.id()),
                &m,
                d,
                material,
                &self.bodies,
                near,
                &mut self.cache,
            ));
        }
        // Immovable ground goes last, so that its answer is the final one.
        let mut blocks = Vec::new();
        for (i, p) in self.proxies.iter().enumerate().filter(|(_, p)| p.awake()) {
            solid_boxes(voxels, p, &mut blocks);
            for &(min, size) in &blocks {
                let half = size.as_vec3() * 0.5;
                let center = min.as_dvec3() + half.as_dvec3();
                let d = (p.pos - center).as_vec3();
                let block = Posed {
                    shape: Shape::Box(half),
                    axes: &[Vec3::X, Vec3::Y, Vec3::Z],
                };
                let Some(mut m) = collide(block, p.posed(), d, MARGIN + p.travel) else {
                    continue;
                };
                let (n, limit) = (m.normal, half - Vec3::splat(LIP));
                m.retain(|c| {
                    let inward = d - c.pos;
                    let inward = (inward - n * inward.dot(n)).normalize_or_zero();
                    let surface = c.pos + inward * LIP;
                    let inside = surface.max(-limit).min(limit);
                    [Vec3::X, Vec3::Y, Vec3::Z].into_iter().all(|axis| {
                        let covered = |side: f32| {
                            let probe = inside + axis * (2.0 * LIP * side);
                            voxels.is_solid((center + probe.as_dvec3()).floor())
                        };
                        let along = n.dot(axis);
                        if along.abs() > 0.1 {
                            // A face covered by another block cannot be touched, nor its edges.
                            return !covered(along.signum());
                        }
                        // Something about to pass flush over an open edge must not trip on it.
                        let at = c.pos.dot(axis);
                        c.separation < SLOP || at.abs() < limit.dot(axis) || covered(at.signum())
                    })
                });
                if m.count == 0 {
                    continue;
                }
                let material = Material {
                    friction: p.rb.friction,
                    restitution: p.rb.restitution,
                };
                self.contacts.push(Contact::new(
                    (self.proxies.len(), i),
                    (VOXELS, p.id()),
                    &m,
                    d,
                    material,
                    &self.bodies,
                    0.2 * p.shape.inner_radius(),
                    &mut self.cache,
                ));
            }
        }
    }

    fn finish(&mut self, world: &mut World, voxels: &VoxelWorld, dt: f32) {
        // Bodies that touch fall asleep together.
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
                let (a, b) = (find(&mut root, c.a), find(&mut root, c.b));
                root[a.max(b)] = a.min(b);
            }
        }
        let mut still = vec![f32::MAX; self.proxies.len()];
        for (i, &grounded) in grounded[..self.proxies.len()].iter().enumerate() {
            if self.proxies[i].awake() {
                self.integrate(i, voxels);
                let p = &mut self.proxies[i];
                p.rb.grounded = grounded;
                p.rb.still_time = if p.speed() < SLEEP_SPEED {
                    p.rb.still_time + dt
                } else {
                    0.0
                };
                let r = find(&mut root, i);
                still[r] = still[r].min(p.rb.still_time);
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
                p.reach = p.shape.extents(&p.axes) + Vec3::splat(MARGIN);
                p.voxel_stamp = voxel_stamp(voxels, p);
            }
            if let Some(tr) = world.get_mut::<TransformComponent>(p.entity) {
                (tr.position, tr.rotation) = (p.pos, p.rot);
            }
            if let Some(rb) = world.get_mut::<RigidBody>(p.entity) {
                *rb = p.rb;
            }
        }
        self.cache.clear();
        for c in &self.contacts {
            self.cache.extend(c.cache(&self.bodies));
        }
        self.cache.sort_by_key(Cached::key);
        std::mem::swap(&mut self.seen, &mut self.proxies);
    }

    fn integrate(&mut self, i: usize, voxels: &VoxelWorld) {
        let body = self.bodies[i];
        let p = &self.proxies[i];
        let mut moved = body.moved;
        // A thin obstacle can be missed when contacts are lost midway, so check the centre.
        let (dist, inner) = (moved.length(), p.shape.inner_radius());
        if dist > inner * 0.5 {
            let ray = Ray::new(p.pos, moved);
            let mut hit = raycast_voxels(voxels, ray.origin, ray.dir, dist).map(|h| h.distance);
            // All statics, because a body that was just hit moves further than its pairs cover.
            let reach = p.reach + Vec3::splat(dist);
            for o in self.proxies.iter().filter(|o| o.kind == Kind::Static) {
                let (gap, r) = ((o.pos - p.pos).as_vec3().abs(), o.reach + reach);
                if gap.x <= r.x
                    && gap.y <= r.y
                    && gap.z <= r.z
                    && let Some(t) = o.shape.raycast(o.pos, o.rot, ray, hit.unwrap_or(dist))
                {
                    hit = Some(t);
                }
            }
            if let Some(t) = hit {
                moved = ray.dir * (t - inner).max(0.0);
            }
        }
        let p = &mut self.proxies[i];
        p.pos += moved.as_dvec3();
        p.rot = body.rot;
        p.axes = axes_of(body.rot);
        (p.rb.velocity, p.rb.angular_velocity) = (body.v, body.w);
    }
}

fn wake(p: &mut Proxy) {
    p.rb.sleeping = false;
    p.rb.still_time = 0.0;
}

fn find(root: &mut [usize], mut i: usize) -> usize {
    while root[i] != i {
        root[i] = root[root[i]];
        i = root[i];
    }
    i
}

fn world_tensor(axes: &[Vec3; 3], diag: Vec3) -> [Vec3; 3] {
    let scaled = [axes[0] * diag.x, axes[1] * diag.y, axes[2] * diag.z];
    let column = |pick: fn(&Vec3) -> f32| {
        scaled[0] * pick(&axes[0]) + scaled[1] * pick(&axes[1]) + scaled[2] * pick(&axes[2])
    };
    [column(|a| a.x), column(|a| a.y), column(|a| a.z)]
}

/// Implicit gyroscopic term: one Newton step in the body frame, which never adds energy.
fn gyroscopic(w: Vec3, rot: Quat, inv_inertia: Vec3, dt: f32) -> Vec3 {
    // Only the ratios matter, so scale the largest moment to one.
    let least = inv_inertia.x.min(inv_inertia.y).min(inv_inertia.z);
    let i = inv_inertia.to_array().map(|x| least / x);
    let l = rot.conjugate().rotate_vec3(w);
    // f = dt * (w x I w); its Jacobian is I + dt * (skew(w) I - skew(I w)).
    let f = l.cross(Vec3::new(i[0] * l.x, i[1] * l.y, i[2] * l.z)) * dt;
    let c0 = Vec3::new(i[0], dt * l.z * (i[0] - i[2]), dt * l.y * (i[1] - i[0]));
    let c1 = Vec3::new(dt * l.z * (i[2] - i[1]), i[1], dt * l.x * (i[1] - i[0]));
    let c2 = Vec3::new(dt * l.y * (i[2] - i[1]), dt * l.x * (i[0] - i[2]), i[2]);
    let det = c0.dot(c1.cross(c2));
    if det.abs() < 1e-9 {
        return w;
    }
    let step = Vec3::new(
        f.dot(c1.cross(c2)),
        c0.dot(f.cross(c2)),
        c0.dot(c1.cross(f)),
    ) / det;
    rot.rotate_vec3(l - step)
}

/// Changes whenever a chunk near the body is edited.
fn voxel_stamp(voxels: &VoxelWorld, p: &Proxy) -> u64 {
    let reach = p.shape.extents(&p.axes) + Vec3::splat(MARGIN);
    let (lo, ..) = ChunkPos::from_block((p.pos - reach.as_dvec3()).floor());
    let (hi, ..) = ChunkPos::from_block((p.pos + reach.as_dvec3()).floor());
    let mut stamp = 0u64;
    for x in lo.x..=hi.x {
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                let epoch = voxels.chunk(ChunkPos::new(x, y, z)).map_or(0, |c| c.epoch);
                stamp = stamp.wrapping_mul(31).wrapping_add(epoch);
            }
        }
    }
    stamp
}

/// Solid blocks near the body merged into larger boxes `(min, size)`. Merging removes the inner
/// edges that bodies would otherwise catch on, and leaves fewer contacts to solve.
fn solid_boxes(voxels: &VoxelWorld, p: &Proxy, out: &mut Vec<(IVec3, IVec3)>) {
    out.clear();
    let lo = (p.pos - p.reach.as_dvec3()).floor();
    let hi = (p.pos + p.reach.as_dvec3()).floor();
    let size = [hi.x - lo.x + 1, hi.y - lo.y + 1, hi.z - lo.z + 1].map(|n| n as usize);
    let [nx, ny, nz] = size;
    let index = |x: usize, y: usize, z: usize| (y * nz + z) * nx + x;
    let mut solid = vec![false; nx * ny * nz];
    let mut any = false;
    for y in 0..ny {
        for z in 0..nz {
            for x in 0..nx {
                let cell = lo + IVec3::new(x as i32, y as i32, z as i32);
                solid[index(x, y, z)] = voxels.is_solid(cell);
                any |= solid[index(x, y, z)];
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
