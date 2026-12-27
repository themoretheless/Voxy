//! Sequential impulses with substeps and soft contacts, warm started from the previous step.
use crate::joint::{Link, across, solve3};
use crate::mesh::SAME;
use crate::narrow::{Manifold, mul};
use v2_math::{Quat, Vec3};

const SUBSTEPS: usize = 4;
const CONTACT_HERTZ: f32 = 30.0;
const DAMPING_RATIO: f32 = 10.0;
const JOINT_HERTZ: f32 = 60.0;
const JOINT_DAMPING_RATIO: f32 = 2.0;
/// Overlap left in place so that resting contacts do not flicker.
pub const SLOP: f32 = 0.005;
const MAX_PUSH_SPEED: f32 = 4.0;
/// Largest speed that a wall can give in a substep to a body that another wall pushes back. It is
/// enough for one that carries about 100 times its own weight.
const MAX_PUSH: f32 = 8.0;
const RESTITUTION_SPEED: f32 = 0.5;
pub const MAX_SPEED: f32 = 200.0;
/// About one turn per step. Contacts found at its start say nothing about a faster body.
pub const MAX_SPIN: f32 = 400.0;
const FIRM_PASSES: usize = 4;
/// Change of speed in one pass from which something counts as landing.
const LANDING: f32 = 0.05;
/// Contacts agree on a load when another sweep changes less than this, but there are only so many.
const AGREED: f32 = 0.001;
const SWEEPS: usize = 8;

/// Motion state of a body. Statics, sleeping bodies and characters have zero inverse mass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Body {
    pub v: Vec3,
    pub w: Vec3,
    pub moved: Vec3,
    pub turned: Vec3,
    pub rot: Quat,
    /// Turn from the start of the step to its middle.
    pub half: Quat,
    pub inv_mass: f32,
    /// Columns of the symmetric world-space inverse inertia.
    pub inv_inertia: [Vec3; 3],
    pub gravity: Vec3,
    pub linear_damping: f32,
    pub angular_damping: f32,
    /// It lies so deep in the ground or a wall that a short way can take its centre to the other
    /// side.
    pub deep: bool,
    /// It stays in the XY plane.
    pub flat: bool,
}

impl Body {
    /// However far off the solver is with absurd masses, arms or motors, nothing gets away.
    fn cap_speeds(&mut self) {
        self.v = limited(self.v, MAX_SPEED);
        self.w = limited(self.w, MAX_SPIN);
        if self.flat {
            self.v.z = 0.0;
        }
    }

    /// Twice the energy that it has when it goes at the speed `v`.
    fn energy(&self, v: f32) -> f32 {
        let spin = match self.flat {
            true if self.w.z != 0.0 => self.w.z * self.w.z / self.inv_inertia[2].z,
            true => 0.0,
            false => self.w.dot(solve3(&self.inv_inertia, self.w)),
        };
        v * v / self.inv_mass + spin
    }

    /// Where a contact lies in the middle of the step. It does not go around with a rolling pole,
    /// but with the axis of the pole, which sways when the pole spins fast. Seen from the start
    /// of the step its ends would sink into the ground unnoticed. `core` leads from the contact to
    /// the axis.
    fn swayed(&self, contact: Vec3, core: Vec3) -> Vec3 {
        let core = contact + core;
        contact + self.half.rotate_vec3(core) - core
    }
}

#[inline]
pub fn limited(v: Vec3, most: f32) -> Vec3 {
    let length_sq = v.length_sq();
    if length_sq > most * most {
        v * (most / length_sq.sqrt())
    } else {
        v
    }
}

/// One scalar velocity constraint with its Jacobian.
#[derive(Clone, Copy, Debug, Default)]
pub struct Row {
    dir: Vec3,
    ang_a: Vec3,
    ang_b: Vec3,
    /// Angular Jacobians multiplied by the inverse inertia.
    resp_a: Vec3,
    resp_b: Vec3,
    pub mass: f32,
    impulse: f32,
}

impl Row {
    pub fn new(dir: Vec3, ra: Vec3, rb: Vec3, a: &Body, b: &Body) -> Self {
        let (ang_a, ang_b) = (ra.cross(dir), rb.cross(dir));
        let (resp_a, resp_b) = (mul(&a.inv_inertia, ang_a), mul(&b.inv_inertia, ang_b));
        let k = a.inv_mass + b.inv_mass + ang_a.dot(resp_a) + ang_b.dot(resp_b);
        Self {
            dir,
            ang_a,
            ang_b,
            resp_a,
            resp_b,
            mass: if k > 0.0 { 1.0 / k } else { 0.0 },
            impulse: 0.0,
        }
    }

    #[inline]
    pub fn speed(&self, a: &Body, b: &Body) -> f32 {
        self.dir.dot(b.v - a.v) + self.ang_b.dot(b.w) - self.ang_a.dot(a.w)
    }

    #[inline]
    pub fn apply(&self, a: &mut Body, b: &mut Body, impulse: f32) {
        a.v -= self.dir * (a.inv_mass * impulse);
        a.w -= self.resp_a * impulse;
        b.v += self.dir * (b.inv_mass * impulse);
        b.w += self.resp_b * impulse;
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Point {
    normal: Row,
    tangents: [Row; 2],
    ra: Vec3,
    rb: Vec3,
    separation: f32,
    /// Speed at which the point came until it carried something, and what the bodies would have
    /// gained by falling on after that.
    approach: f32,
    late: f32,
    /// Impulse that it had in the last step.
    rest: f32,
    /// Impulses of the step so far: normal and friction. For what is thrown back only the part of
    /// the friction since then.
    sum: f32,
    drag: [f32; 2],
    /// Impulse that stopped the bodies, and the one that cannot be taken back any more.
    stop: f32,
    least: f32,
    /// Largest impulse in a substep.
    most: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub a: usize,
    pub b: usize,
    /// Identifies the pair between steps.
    pub key: (u64, u64),
    pub normal: Vec3,
    pub touching: bool,
    /// One side is immovable and does not yield, however hard the other is pressed into it.
    pub firm: bool,
    /// One of several contacts between the same two bodies, which have to agree on the load.
    pub shared: bool,
    /// The second half of a contact with a character, whose load is not kept.
    stops: bool,
    /// Whether something else that does not yield pushes the body back.
    opposed: bool,
    /// Contacts that share a load have the same number.
    group: usize,
    /// Something landed here, so all contacts of the group have to agree on the load.
    lands: bool,
    friction: f32,
    restitution: f32,
    points: [Point; 4],
    count: usize,
}

/// Impulses of one contact point, kept for the next step.
#[derive(Clone, Copy, Debug)]
pub struct Cached {
    key: (u64, u64),
    /// Contact position in the frame of body B.
    anchor: Vec3,
    /// Direction of the contact.
    along: Vec3,
    normal: f32,
    friction: Vec3,
}

v2_ecs::pack!(Cached {
    key,
    anchor,
    along,
    normal,
    friction
});
v2_ecs::pack!(Material {
    friction,
    restitution
});

impl Cached {
    pub fn key(&self) -> (u64, u64) {
        self.key
    }
}

/// Whether two pieces pressed against each other in the last step in the direction `n`.
pub fn pressed(cache: &[Cached], key: (u64, u64), n: Vec3) -> bool {
    let start = cache.partition_point(|c| c.key < key);
    let mut old = cache[start..].iter().take_while(|c| c.key == key);
    old.any(|c| c.normal > 0.0 && c.along.dot(n) > SAME)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub friction: f32,
    pub restitution: f32,
}

impl Contact {
    #[allow(clippy::too_many_arguments)]
    /// `d` points from the centre of A to the centre of B, `round` are the radii of round shapes.
    pub fn new(
        (a, b): (usize, usize),
        key: (u64, u64),
        m: &Manifold,
        d: Vec3,
        round: [Option<f32>; 2],
        material: Material,
        bodies: &[Body],
        match_dist: f32,
        cache: &[Cached],
    ) -> Self {
        let n = m.normal;
        let t1 = across(n);
        let t2 = n.cross(t1);
        let start = cache.partition_point(|c| c.key < key);
        let len = cache[start..].partition_point(|c| c.key == key);
        let old = &cache[start..start + len];
        let (ba, bb) = (&bodies[a], &bodies[b]);
        let mut contact = Self {
            a,
            b,
            key,
            normal: n,
            touching: false,
            firm: ba.inv_mass == 0.0 || bb.inv_mass == 0.0,
            shared: false,
            stops: false,
            opposed: false,
            group: 0,
            lands: false,
            friction: material.friction,
            restitution: material.restitution,
            points: [Point::default(); 4],
            count: m.count,
        };
        for (p, src) in contact.points.iter_mut().zip(&m.points[..m.count]) {
            let (mut ra, mut rb) = (src.pos, src.pos - d);
            let anchor = bb.rot.conjugate().rotate_vec3(rb);
            let gap = 0.5 * src.separation;
            if let Some(r) = round[0] {
                ra = ba.swayed(ra, -n * (gap + r));
            }
            if let Some(r) = round[1] {
                rb = bb.swayed(rb, n * (gap + r));
            }
            p.normal = Row::new(n, ra, rb, ba, bb);
            // What a static carries goes along the chord, not along the tangent, or else it would
            // creep outwards on everything that turns.
            let chord = match ba.inv_mass == 0.0 {
                true => ba.half.rotate_vec3(ra),
                false => ra,
            };
            p.tangents = [t1, t2].map(|t| Row::new(t, chord, rb, ba, bb));
            (p.ra, p.rb) = (ra, rb);
            p.separation = src.separation;
            p.most = f32::INFINITY;
            p.approach = p.normal.speed(ba, bb);
            contact.touching |= src.separation < SLOP;

            let near = old
                .iter()
                .map(|c| ((c.anchor - anchor).length_sq(), c))
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .filter(|(dist, _)| *dist < match_dist * match_dist);
            if let Some((_, c)) = near {
                (p.normal.impulse, p.rest) = (c.normal, c.normal);
                for t in &mut p.tangents {
                    t.impulse = c.friction.dot(t.dir);
                }
            }
        }
        contact
    }

    /// Splits the contact of a character with the body B in two. The first one pushes with the
    /// force that `limit` gives it, because a character that presses a body against a wall must
    /// not win. The second one stops what comes flying: for it the character stands still, as
    /// `ground` does.
    pub fn split(mut self, ground: usize, bodies: &[Body]) -> [Self; 2] {
        for p in &mut self.points[..self.count] {
            p.approach = p.normal.speed(&bodies[ground], &bodies[self.b]);
        }
        let mut stop = self;
        (stop.a, stop.stops) = (ground, true);
        for p in &mut stop.points {
            for row in [&mut p.normal].into_iter().chain(&mut p.tangents) {
                row.impulse = 0.0;
            }
        }
        [self, stop]
    }

    /// Shares a force between all points at which a character pushes one body.
    pub fn limit(contacts: &mut [Self], force: f32, dt: f32) {
        let pushes = || contacts.iter().filter(|c| !c.stops);
        // What neither touches nor will in this step gets nothing.
        let carries = |p: &Point| p.separation + p.approach.min(0.0) * dt < SLOP;
        let points = pushes().flat_map(|c| &c.points[..c.count]);
        let count = points.filter(|p| carries(p)).count();
        let share = force * dt / (SUBSTEPS * count.max(1)) as f32;
        for c in contacts.iter_mut().filter(|c| !c.stops) {
            for p in &mut c.points {
                p.most = if carries(p) { share } else { 0.0 };
            }
        }
    }

    pub fn cache(&self, bodies: &[Body]) -> impl Iterator<Item = Cached> {
        let inv = bodies[self.b].rot.conjugate();
        let count = if self.stops { 0 } else { self.count };
        self.points[..count].iter().map(move |p| Cached {
            key: self.key,
            anchor: inv.rotate_vec3(p.rb),
            along: self.normal,
            normal: p.normal.impulse,
            friction: p.tangents[0].dir * p.tangents[0].impulse
                + p.tangents[1].dir * p.tangents[1].impulse,
        })
    }

    // `press`, `rub` and `on` are inlined by force: the speeds of both bodies then stay in
    // registers, and a step takes up to a third less.

    /// Keeps the bodies apart. Returns how much that changed their speed.
    #[inline(always)]
    fn press(&mut self, a: &mut Body, b: &mut Body, step: Substep) -> f32 {
        let (moved, ta, tb) = (b.moved - a.moved, a.turned, b.turned);
        let mut change = 0.0f32;
        for p in &mut self.points[..self.count] {
            let shift = moved + tb.cross(p.rb) - ta.cross(p.ra);
            let s = p.separation + shift.dot(self.normal);
            let (mut bias, mut mass_scale, mut impulse_scale) = (0.0, 1.0, 0.0);
            if s > 0.0 {
                if step.last && p.normal.impulse == 0.0 {
                    continue;
                }
                // Not touching yet: only remove the speed that would cause overlap.
                bias = s * step.inv_h;
            } else if let Some(soft) = step.soft {
                bias = (soft.bias_rate * (s + SLOP).min(0.0)).max(-MAX_PUSH_SPEED);
                if !self.firm {
                    mass_scale = soft.mass_scale;
                    impulse_scale = soft.impulse_scale;
                }
            }
            let row = &mut p.normal;
            let wanted =
                -row.mass * mass_scale * (row.speed(a, b) + bias) - impulse_scale * row.impulse;
            let mut total = row.impulse + wanted;
            if self.opposed && bias < 0.0 {
                // Two walls would push against each other through the body ever harder, so it is
                // pushed out with a limited force. All the same it does not get in deeper.
                let held = total + row.mass * bias;
                total = held.max(total.min(MAX_PUSH * row.mass));
            }
            let total = total.max(0.0).min(p.most);
            row.apply(a, b, total - row.impulse);
            change = change.max((total - row.impulse).abs());
            row.impulse = total;
        }
        change * (a.inv_mass + b.inv_mass)
    }

    #[inline(always)]
    fn rub(&mut self, a: &mut Body, b: &mut Body) {
        for p in &mut self.points[..self.count] {
            let limit = self.friction * p.normal.impulse;
            let [t1, t2] = &mut p.tangents;
            let mut x = t1.impulse - t1.mass * t1.speed(a, b);
            let mut y = t2.impulse - t2.mass * t2.speed(a, b);
            let len_sq = x * x + y * y;
            if len_sq > limit * limit {
                let k = limit / len_sq.sqrt();
                (x, y) = (x * k, y * k);
            }
            t1.apply(a, b, x - t1.impulse);
            t2.apply(a, b, y - t2.impulse);
            (t1.impulse, t2.impulse) = (x, y);
        }
    }

    #[inline(always)]
    fn on<T>(
        &mut self,
        bodies: &mut [Body],
        act: impl FnOnce(&mut Self, &mut Body, &mut Body) -> T,
    ) -> T {
        let (mut a, mut b) = (bodies[self.a], bodies[self.b]);
        let result = act(self, &mut a, &mut b);
        (bodies[self.a].v, bodies[self.a].w) = (a.v, a.w);
        (bodies[self.b].v, bodies[self.b].w) = (b.v, b.w);
        result
    }

    fn warm_start(&mut self, bodies: &mut [Body], h: f32) {
        let (mut a, mut b) = (bodies[self.a], bodies[self.b]);
        let fall = (b.gravity - a.gravity).dot(self.normal) * h;
        for p in &mut self.points[..self.count] {
            if p.sum == 0.0 && p.normal.impulse == 0.0 {
                p.approach += fall;
            } else {
                p.late += fall;
            }
            for row in [&p.normal, &p.tangents[0], &p.tangents[1]] {
                row.apply(&mut a, &mut b, row.impulse);
            }
        }
        (bodies[self.a].v, bodies[self.a].w) = (a.v, a.w);
        (bodies[self.b].v, bodies[self.b].w) = (b.v, b.w);
    }

    fn add_up(&mut self) {
        for p in &mut self.points[..self.count] {
            p.sum += p.normal.impulse;
            for (sum, t) in p.drag.iter_mut().zip(&p.tangents) {
                *sum += t.impulse;
            }
        }
    }

    fn hit(&self, p: &Point) -> bool {
        self.restitution > 0.0 && p.approach <= -RESTITUTION_SPEED && p.sum > 0.0
    }

    fn bounces(&self) -> bool {
        self.points[..self.count].iter().any(|p| self.hit(p))
    }

    /// Changes the impulse of the step so that the points which carried something stay together.
    /// Returns how much that changed the speed of the bodies.
    fn hold(&mut self, a: &mut Body, b: &mut Body) -> f32 {
        let mut change = 0.0f32;
        let points = self.points[..self.count].iter_mut();
        for p in points.filter(|p| p.sum > 0.0) {
            let wanted = p.sum - p.normal.mass * p.normal.speed(a, b);
            let more = wanted.min(SUBSTEPS as f32 * p.most).max(p.least) - p.sum;
            p.normal.apply(a, b, more);
            p.sum += more;
            change = change.max(more.abs());
        }
        change * (a.inv_mass + b.inv_mass)
    }

    /// The same for friction, so that they do not slide.
    fn grip(&mut self, a: &mut Body, b: &mut Body) -> f32 {
        let mut change = 0.0f32;
        for p in &mut self.points[..self.count] {
            let limit = self.friction * (p.sum - p.stop);
            let [t1, t2] = &p.tangents;
            let mut x = p.drag[0] - t1.mass * t1.speed(a, b);
            let mut y = p.drag[1] - t2.mass * t2.speed(a, b);
            let len_sq = x * x + y * y;
            if len_sq > limit * limit {
                let k = limit / len_sq.sqrt();
                (x, y) = (x * k, y * k);
            }
            let (dx, dy) = (x - p.drag[0], y - p.drag[1]);
            t1.apply(a, b, dx);
            t2.apply(a, b, dy);
            p.drag = [x, y];
            change = change.max(dx.abs()).max(dy.abs());
        }
        change * (a.inv_mass + b.inv_mass)
    }

    /// Gives back a part of the impulse that stopped what hit fast. What carried the weight after
    /// the hit does not count. Where a load was only passed on this is a first guess, so that a
    /// tower need not wait until the message has come up to its top. Returns whether it did
    /// anything.
    fn throw_back(&mut self, a: &mut Body, b: &mut Body) -> bool {
        let mut any = false;
        for k in 0..self.count {
            let mut p = self.points[k];
            (p.stop, p.least, p.drag) = (p.sum, p.sum, [0.0; 2]);
            let hit = self.hit(&p);
            let load = if hit {
                p.stop * (p.approach / (p.approach + p.late)).min(1.0)
            } else {
                p.stop - p.rest * SUBSTEPS as f32
            };
            if hit || load * (a.inv_mass + b.inv_mass) > LANDING {
                let more = self.restitution * load;
                p.normal.apply(a, b, more);
                p.sum += more;
                any = true;
            }
            if hit {
                p.least = p.sum;
            }
            self.points[k] = p;
        }
        any
    }
}

/// Lets a constraint correct its error like a damped spring instead of all at once.
#[derive(Clone, Copy)]
pub struct Soft {
    pub bias_rate: f32,
    pub mass_scale: f32,
    pub impulse_scale: f32,
}

impl Soft {
    /// Acts on velocity only.
    pub const RIGID: Self = Self {
        bias_rate: 0.0,
        mass_scale: 1.0,
        impulse_scale: 0.0,
    };

    fn new(hertz: f32, damping_ratio: f32, h: f32) -> Self {
        let omega = 2.0 * std::f32::consts::PI * hertz.min(0.25 / h);
        let a1 = 2.0 * damping_ratio + h * omega;
        let a2 = h * omega * a1;
        Self {
            bias_rate: omega / a1,
            mass_scale: a2 / (1.0 + a2),
            impulse_scale: 1.0 / (1.0 + a2),
        }
    }
}

#[derive(Clone, Copy)]
struct Substep {
    soft: Option<Soft>,
    inv_h: f32,
    last: bool,
}

/// Advances velocities, `moved` and `rot` of every body by `dt`.
pub fn solve(bodies: &mut [Body], contacts: &mut [Contact], links: &mut [Link], dt: f32) {
    let h = dt / SUBSTEPS as f32;
    let soft = Soft::new(CONTACT_HERTZ, DAMPING_RATIO, h);
    let joint_soft = Soft::new(JOINT_HERTZ, JOINT_DAMPING_RATIO, h);
    // What touches only things that stand still can lose energy to them, but gets none.
    let mut alone: Vec<bool> = bodies.iter().map(|b| b.inv_mass > 0.0).collect();
    let still = |b: &Body| b.inv_mass == 0.0 && b.v == Vec3::ZERO && b.w == Vec3::ZERO;
    for c in contacts.iter() {
        let one = [c.a, c.b].iter().any(|&i| still(&bodies[i]));
        (alone[c.a], alone[c.b]) = (alone[c.a] && one, alone[c.b] && one);
    }
    for i in links.iter().filter(|l| l.active).flat_map(|l| l.bodies) {
        alone[i] = false;
    }
    group(bodies, contacts);
    let squeezed = oppose(bodies, contacts);
    let most = |b: &Body| b.energy(b.v.length() + b.gravity.length() * dt);
    let energy: Vec<f32> = bodies.iter().map(most).collect();
    let mut step = Substep {
        soft: Some(soft),
        inv_h: 1.0 / h,
        last: false,
    };
    for k in 0..SUBSTEPS {
        for b in bodies.iter_mut().filter(|b| b.inv_mass > 0.0) {
            b.v += b.gravity * h;
            if b.linear_damping > 0.0 {
                b.v *= (-h * b.linear_damping).exp();
            }
            b.w *= 1.0 / (1.0 + h * b.angular_damping);
        }
        for l in links.iter().filter(|l| l.active) {
            l.warm_start(bodies);
        }
        for c in contacts.iter_mut() {
            c.warm_start(bodies, h);
        }
        // Contacts go last: a joint may give in a little, but nothing may end up inside a wall.
        for l in links.iter_mut().filter(|l| l.active) {
            l.solve(bodies, Some(joint_soft), h);
        }
        (step.soft, step.last) = (Some(soft), false);
        pass(bodies, contacts, step);
        // One pass over the points is not enough for a flat body under a heap or pulled by a joint
        // off its centre.
        for _ in 0..FIRM_PASSES {
            for c in contacts.iter_mut().filter(|c| c.firm || c.shared) {
                c.on(bodies, |c, a, b| {
                    c.press(a, b, step);
                    c.rub(a, b);
                });
            }
        }
        for b in bodies.iter_mut() {
            b.cap_speeds();
            b.moved += b.v * h;
            b.turned += b.w * h;
            if b.w != Vec3::ZERO {
                let (w, q) = (b.w * (0.5 * h), b.rot);
                let dq = Quat::new(w.x, w.y, w.z, 0.0) * q;
                b.rot = Quat::new(q.x + dq.x, q.y + dq.y, q.z + dq.z, q.w + dq.w).normalize();
            }
        }
        for l in links.iter_mut().filter(|l| l.active) {
            l.solve(bodies, None, h);
        }
        (step.soft, step.last) = (None, k + 1 == SUBSTEPS);
        pass(bodies, contacts, step);
        contacts.iter_mut().for_each(Contact::add_up);
    }
    if contacts.iter().any(Contact::bounces) {
        bounce(bodies, contacts, links, h);
    }
    // Two walls that push something out between them do not always agree, and it would shoot away.
    for (i, b) in bodies.iter_mut().enumerate().filter(|(i, _)| alone[*i]) {
        let now = b.energy(b.v.length());
        if now > energy[i] {
            let k = (energy[i] / now).sqrt();
            (b.v, b.w) = (b.v * k, b.w * k);
        }
    }
    if squeezed {
        relax(bodies, contacts);
    }
    bodies.iter_mut().for_each(Body::cap_speeds);
}

/// First everything that a hit reaches agrees on what it takes to stop it. Then a part of that is
/// given back where something was hit. Friction and joints take part, so there is never more
/// energy than before.
fn bounce(bodies: &mut [Body], contacts: &mut [Contact], links: &mut [Link], h: f32) {
    let before = links.to_vec();
    let mut stirred = vec![false; bodies.len()];
    for c in contacts.iter().filter(|c| c.bounces()) {
        stir(&mut stirred, bodies, [c.a, c.b]);
    }
    // Friction waits here as well, see `pass`.
    spread(bodies, contacts, links, &mut stirred, h, false);
    spread(bodies, contacts, links, &mut stirred, h, true);
    for c in contacts.iter_mut() {
        if c.on(bodies, Contact::throw_back) {
            stir(&mut stirred, bodies, [c.a, c.b]);
        }
    }
    spread(bodies, contacts, links, &mut stirred, h, true);
    // The next step starts from the load, not from the blow.
    for (l, before) in links.iter_mut().zip(&before) {
        l.continue_from(before);
    }
}

fn stir(stirred: &mut [bool], bodies: &[Body], pair: [usize; 2]) {
    for i in pair {
        stirred[i] = bodies[i].inv_mass > 0.0;
    }
}

/// Goes over all that touches or is joined to the bodies in `stirred`, and to those which that
/// moves, until they agree.
fn spread(
    bodies: &mut [Body],
    contacts: &mut [Contact],
    links: &mut [Link],
    stirred: &mut [bool],
    h: f32,
    grip: bool,
) {
    for _ in 0..SWEEPS {
        let mut change = 0.0f32;
        for l in links.iter_mut().filter(|l| l.active) {
            let [a, b] = l.bodies;
            if stirred[a] || stirred[b] {
                let old = [bodies[a].v, bodies[b].v];
                l.solve(bodies, None, h);
                let gain = (bodies[a].v - old[0]).length_sq();
                let gain = gain.max((bodies[b].v - old[1]).length_sq()).sqrt();
                if gain > AGREED {
                    stir(stirred, bodies, [a, b]);
                }
                change = change.max(gain);
            }
        }
        for c in contacts.iter_mut() {
            if stirred[c.a] || stirred[c.b] {
                let mut gain = c.on(bodies, Contact::hold);
                if grip {
                    gain = gain.max(c.on(bodies, Contact::grip));
                }
                if gain > AGREED {
                    stir(stirred, bodies, [c.a, c.b]);
                }
                change = change.max(gain);
            }
        }
        if change < AGREED {
            break;
        }
    }
}

/// Finds out which contacts share a load: all that a body has which rests on something firm, or else
/// all between two bodies.
fn group(bodies: &[Body], contacts: &mut [Contact]) {
    let mut rests = vec![false; bodies.len()];
    for c in contacts.iter().filter(|c| c.firm) {
        rests[if bodies[c.b].inv_mass > 0.0 { c.b } else { c.a }] = true;
    }
    let (mut last, mut group) = ((usize::MAX, usize::MAX), 0);
    for (i, c) in contacts.iter_mut().enumerate() {
        // The contacts between two bodies follow one another.
        if (c.a, c.b) != last {
            last = (c.a, c.b);
            group = match (rests[c.a], rests[c.b]) {
                (true, false) => c.a,
                (false, true) => c.b,
                _ => bodies.len() + i,
            };
        }
        c.group = group;
    }
}

/// Goes over the contacts in `open` until they agree on the load.
fn share(
    bodies: &mut [Body],
    contacts: &mut [Contact],
    open: &[usize],
    act: impl Fn(&mut Contact, &mut Body, &mut Body) -> f32,
) {
    for _ in 0..SWEEPS {
        let mut change = 0.0f32;
        for &i in open {
            change = change.max(contacts[i].on(bodies, &act));
        }
        if change < AGREED {
            break;
        }
    }
}

/// One pass over all contacts. Where something lands friction waits until the load is shared. It
/// would otherwise act against the spin that a body has in between, and a crate that falls flat
/// would jump aside.
fn pass(bodies: &mut [Body], contacts: &mut [Contact], mut step: Substep) {
    let mut landed = vec![false; bodies.len() + contacts.len()];
    for c in contacts.iter_mut() {
        c.on(bodies, |c, a, b| {
            c.lands = c.press(a, b, step) > LANDING;
            if !c.lands {
                c.rub(a, b);
            }
        });
        landed[c.group] |= c.lands;
    }
    let all = 0..contacts.len();
    let open: Vec<_> = all.filter(|&i| landed[contacts[i].group]).collect();
    // When one corner has arrived those that would come in the next substep count as well. A crate
    // which is thrown back by one of its edges alone would jump aside.
    step.last = false;
    share(bodies, contacts, &open, |c, a, b| c.press(a, b, step));
    for i in open {
        if contacts[i].lands {
            contacts[i].on(bodies, Contact::rub);
        }
    }
}

/// Finds the walls that push a body against each other, and tells whether there are any.
fn oppose(bodies: &[Body], contacts: &mut [Contact]) -> bool {
    let firm = contacts.iter().enumerate().filter(|(_, c)| c.firm);
    let push = |(i, c): (usize, &Contact)| match bodies[c.b].inv_mass > 0.0 {
        true => (c.b, i, c.normal),
        false => (c.a, i, -c.normal),
    };
    let mut pushes: Vec<_> = firm.map(push).collect();
    pushes.sort_unstable_by_key(|&(body, i, _)| (body, i));
    let mut found = false;
    for around in pushes.chunk_by(|x, y| x.0 == y.0) {
        for &(_, i, push) in around {
            let opposed = around.iter().any(|o| o.2.dot(push) < -0.1);
            contacts[i].opposed = opposed;
            found |= opposed;
        }
    }
    found
}

/// Walls that squeeze a body also push against each other through it. That load carries nothing,
/// but with friction it can grow from step to step until the body is flung out. So a part of it is
/// forgotten when it is more than the four points of a contact need to push the body out.
fn relax(bodies: &[Body], contacts: &mut [Contact]) {
    let mut loads = vec![(0.0, Vec3::ZERO); bodies.len()];
    for c in contacts.iter().filter(|c| c.firm) {
        let load: f32 = c.points[..c.count].iter().map(|p| p.normal.impulse).sum();
        for (i, n) in [(c.a, -c.normal), (c.b, c.normal)] {
            loads[i] = (loads[i].0 + load, loads[i].1 + n * load);
        }
    }
    for c in contacts.iter_mut().filter(|c| c.firm) {
        let i = if bodies[c.a].inv_mass > 0.0 { c.a } else { c.b };
        let (sum, net) = loads[i];
        if (sum - net.length()) * bodies[i].inv_mass <= 4.0 * MAX_PUSH {
            continue;
        }
        let keep = 0.8 + 0.2 * net.length() / sum;
        for p in &mut c.points[..c.count] {
            for row in [&mut p.normal].into_iter().chain(&mut p.tangents) {
                row.impulse *= keep;
            }
        }
    }
}
