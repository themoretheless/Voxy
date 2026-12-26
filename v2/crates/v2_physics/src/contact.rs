//! Sequential impulses with substeps and soft contacts, warm started from the previous step.
use crate::joint::{Link, across};
use crate::narrow::Manifold;
use v2_math::{Quat, Vec3};

const SUBSTEPS: usize = 4;
const CONTACT_HERTZ: f32 = 30.0;
const DAMPING_RATIO: f32 = 10.0;
const JOINT_HERTZ: f32 = 60.0;
const JOINT_DAMPING_RATIO: f32 = 2.0;
/// Overlap left in place so that resting contacts do not flicker.
pub const SLOP: f32 = 0.005;
const MAX_PUSH_SPEED: f32 = 4.0;
const RESTITUTION_SPEED: f32 = 0.5;
const MAX_SPEED: f32 = 200.0;
const FIRM_PASSES: usize = 4;

/// Motion state of a body. Statics, sleeping bodies and characters have zero inverse mass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Body {
    pub v: Vec3,
    pub w: Vec3,
    pub moved: Vec3,
    pub turned: Vec3,
    pub rot: Quat,
    pub inv_mass: f32,
    /// Columns of the symmetric world-space inverse inertia.
    pub inv_inertia: [Vec3; 3],
    pub gravity: Vec3,
    pub angular_damping: f32,
}

#[inline]
pub fn mul(m: &[Vec3; 3], v: Vec3) -> Vec3 {
    m[0] * v.x + m[1] * v.y + m[2] * v.z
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
    approach: f32,
    peak: f32,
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
    normal: f32,
    friction: Vec3,
    used: bool,
}

impl Cached {
    pub fn key(&self) -> (u64, u64) {
        self.key
    }
}

pub struct Material {
    pub friction: f32,
    pub restitution: f32,
}

impl Contact {
    #[allow(clippy::too_many_arguments)]
    /// `d` points from the centre of A to the centre of B.
    pub fn new(
        (a, b): (usize, usize),
        key: (u64, u64),
        m: &Manifold,
        d: Vec3,
        material: Material,
        bodies: &[Body],
        match_dist: f32,
        cache: &mut [Cached],
    ) -> Self {
        let n = m.normal;
        let t1 = across(n);
        let t2 = n.cross(t1);
        let start = cache.partition_point(|c| c.key < key);
        let len = cache[start..].partition_point(|c| c.key == key);
        let old = &mut cache[start..start + len];
        let (ba, bb) = (&bodies[a], &bodies[b]);
        let mut contact = Self {
            a,
            b,
            key,
            normal: n,
            touching: false,
            firm: ba.inv_mass == 0.0 || bb.inv_mass == 0.0,
            friction: material.friction,
            restitution: material.restitution,
            points: [Point::default(); 4],
            count: m.count,
        };
        let single = m.count == 1 && old.len() == 1;
        for (p, src) in contact.points.iter_mut().zip(&m.points[..m.count]) {
            let (ra, rb) = (src.pos, src.pos - d);
            p.normal = Row::new(n, ra, rb, ba, bb);
            p.tangents = [t1, t2].map(|t| Row::new(t, ra, rb, ba, bb));
            (p.ra, p.rb) = (ra, rb);
            p.separation = src.separation;
            p.approach = p.normal.speed(ba, bb);
            contact.touching |= src.separation < SLOP;

            let anchor = bb.rot.conjugate().rotate_vec3(rb);
            let near = old
                .iter_mut()
                .filter(|c| !c.used)
                .map(|c| ((c.anchor - anchor).length_sq(), c))
                .min_by(|x, y| x.0.total_cmp(&y.0))
                .filter(|(dist, _)| single || *dist < match_dist * match_dist);
            if let Some((_, c)) = near {
                c.used = true;
                p.normal.impulse = c.normal;
                for t in &mut p.tangents {
                    t.impulse = c.friction.dot(t.dir);
                }
            }
        }
        contact
    }

    pub fn cache(&self, bodies: &[Body]) -> impl Iterator<Item = Cached> {
        let inv = bodies[self.b].rot.conjugate();
        self.points[..self.count].iter().map(move |p| Cached {
            key: self.key,
            anchor: inv.rotate_vec3(p.rb),
            normal: p.normal.impulse,
            friction: p.tangents[0].dir * p.tangents[0].impulse
                + p.tangents[1].dir * p.tangents[1].impulse,
            used: false,
        })
    }

    fn solve(&mut self, bodies: &mut [Body], soft: Option<Soft>, inv_h: f32) {
        let (mut a, mut b) = (bodies[self.a], bodies[self.b]);
        let (moved, ta, tb) = (b.moved - a.moved, a.turned, b.turned);
        for p in &mut self.points[..self.count] {
            let shift = moved + tb.cross(p.rb) - ta.cross(p.ra);
            let s = p.separation + shift.dot(self.normal);
            let (mut bias, mut mass_scale, mut impulse_scale) = (0.0, 1.0, 0.0);
            if s > 0.0 {
                // Not touching yet: only remove the speed that would cause overlap.
                bias = s * inv_h;
            } else if let Some(soft) = soft {
                bias = (soft.bias_rate * (s + SLOP).min(0.0)).max(-MAX_PUSH_SPEED);
                if !self.firm {
                    mass_scale = soft.mass_scale;
                    impulse_scale = soft.impulse_scale;
                }
            }
            let row = &mut p.normal;
            let wanted =
                -row.mass * mass_scale * (row.speed(&a, &b) + bias) - impulse_scale * row.impulse;
            let total = (row.impulse + wanted).max(0.0);
            row.apply(&mut a, &mut b, total - row.impulse);
            row.impulse = total;
            p.peak = p.peak.max(total);
        }
        for p in &mut self.points[..self.count] {
            let limit = self.friction * p.normal.impulse;
            let [t1, t2] = &mut p.tangents;
            let mut x = t1.impulse - t1.mass * t1.speed(&a, &b);
            let mut y = t2.impulse - t2.mass * t2.speed(&a, &b);
            let len_sq = x * x + y * y;
            if len_sq > limit * limit {
                let k = limit / len_sq.sqrt();
                (x, y) = (x * k, y * k);
            }
            t1.apply(&mut a, &mut b, x - t1.impulse);
            t2.apply(&mut a, &mut b, y - t2.impulse);
            (t1.impulse, t2.impulse) = (x, y);
        }
        (bodies[self.a].v, bodies[self.a].w) = (a.v, a.w);
        (bodies[self.b].v, bodies[self.b].w) = (b.v, b.w);
    }

    fn warm_start(&self, bodies: &mut [Body]) {
        let (mut a, mut b) = (bodies[self.a], bodies[self.b]);
        for p in &self.points[..self.count] {
            for row in [&p.normal, &p.tangents[0], &p.tangents[1]] {
                row.apply(&mut a, &mut b, row.impulse);
            }
        }
        (bodies[self.a].v, bodies[self.a].w) = (a.v, a.w);
        (bodies[self.b].v, bodies[self.b].w) = (b.v, b.w);
    }

    fn bounce(&mut self, bodies: &mut [Body]) {
        if self.restitution <= 0.0 {
            return;
        }
        let (mut a, mut b) = (bodies[self.a], bodies[self.b]);
        for p in &mut self.points[..self.count] {
            if p.approach > -RESTITUTION_SPEED || p.peak <= 0.0 {
                continue;
            }
            let row = &mut p.normal;
            let wanted = -row.mass * (row.speed(&a, &b) + self.restitution * p.approach);
            let total = (row.impulse + wanted).max(0.0);
            row.apply(&mut a, &mut b, total - row.impulse);
            row.impulse = total;
        }
        (bodies[self.a].v, bodies[self.a].w) = (a.v, a.w);
        (bodies[self.b].v, bodies[self.b].w) = (b.v, b.w);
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

/// Advances velocities, `moved` and `rot` of every body by `dt`.
pub fn solve(bodies: &mut [Body], contacts: &mut [Contact], links: &mut [Link], dt: f32) {
    let h = dt / SUBSTEPS as f32;
    let soft = Soft::new(CONTACT_HERTZ, DAMPING_RATIO, h);
    let joint_soft = Soft::new(JOINT_HERTZ, JOINT_DAMPING_RATIO, h);
    for _ in 0..SUBSTEPS {
        for b in bodies.iter_mut().filter(|b| b.inv_mass > 0.0) {
            b.v += b.gravity * h;
            b.w *= 1.0 / (1.0 + h * b.angular_damping);
            let speed = b.v.length();
            if speed > MAX_SPEED {
                b.v *= MAX_SPEED / speed;
            }
        }
        for l in links.iter().filter(|l| l.active) {
            l.warm_start(bodies);
        }
        for c in contacts.iter() {
            c.warm_start(bodies);
        }
        // Contacts go last: a joint may give in a little, but nothing may end up inside a wall.
        for l in links.iter_mut().filter(|l| l.active) {
            l.solve(bodies, Some(joint_soft), h);
        }
        for c in contacts.iter_mut() {
            c.solve(bodies, Some(soft), 1.0 / h);
        }
        // One pass over the points is not enough for a flat body under a heap or pulled by a joint
        // off its centre.
        for _ in 0..FIRM_PASSES {
            for c in contacts.iter_mut().filter(|c| c.firm) {
                c.solve(bodies, Some(soft), 1.0 / h);
            }
        }
        for b in bodies.iter_mut() {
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
        for c in contacts.iter_mut() {
            c.solve(bodies, None, 1.0 / h);
        }
    }
    for c in contacts.iter_mut() {
        c.bounce(bodies);
    }
}
