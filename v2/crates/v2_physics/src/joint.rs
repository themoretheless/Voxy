//! Joint constraints, solved in the same substeps as contacts and warm started the same way.
use crate::contact::{Body, Row, Soft};
use crate::narrow::{UNIT, mul};
use crate::{Joint, JointKind};
use v2_ecs::{Entity, Inactive, TransformComponent, World};
use v2_math::{DVec3, Quat, Vec3};

/// Fastest correction of a joint that was pulled apart.
const MAX_PULL_SPEED: f32 = 20.0;
const MAX_TURN_SPEED: f32 = 20.0;
/// A target that moves faster than this was teleported and does not drag the body along.
const MAX_TARGET_SPEED: f32 = 100.0;
const MAX_TARGET_SPIN: f32 = 60.0;
/// A hinge this close to a limit rests on it.
const AT_LIMIT: f32 = 0.01;
/// How far along Z the axis of a hinge points when a flat body can turn around it.
const UPRIGHT: f32 = 0.99;
/// Acceleration below which a creeping damper counts as settled.
const SETTLED: f32 = 0.5;
/// Acceleration below which the forces on a sprung body are balanced.
const BALANCED: f32 = 0.05;

/// What one side of a joint is attached to. `entity` is invalid for a point in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub entity: Entity,
    pub pos: DVec3,
    pub rot: Quat,
    scale: Vec3,
}

impl End {
    fn of(world: &World, entity: Entity) -> Option<Self> {
        let tr = world.get::<TransformComponent>(entity)?;
        Some(Self {
            entity,
            pos: tr.position,
            rot: tr.rotation.normalize(),
            scale: tr.scale,
        })
    }

    fn world_point(pos: DVec3) -> Self {
        Self {
            entity: Entity::INVALID,
            pos,
            rot: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    /// Offset from the origin of this end in its own scaled axes.
    fn to_local(self, offset: Vec3) -> Vec3 {
        let p = self.rot.conjugate().rotate_vec3(offset);
        let per = |x: f32, s: f32| if s == 0.0 { 0.0 } else { x / s };
        Vec3::new(
            per(p.x, self.scale.x),
            per(p.y, self.scale.y),
            per(p.z, self.scale.z),
        )
    }

    /// Body that carries the joint from where this end was to where it is now.
    /// `reach` is how far from its origin it holds something.
    fn driven_body(&self, before: Option<&End>, reach: f32, dt: f32) -> (DVec3, Body) {
        let mut body = Body {
            rot: self.rot,
            ..Body::default()
        };
        let Some(old) = before else {
            return (self.pos, body);
        };
        let moved = self.pos - old.pos;
        let turned = rotation_vector(self.rot * old.rot.conjugate());
        let swept = moved.length() as f32 + turned.length() * reach;
        if swept > MAX_TARGET_SPEED * dt || turned.length() > MAX_TARGET_SPIN * dt {
            return (self.pos, body);
        }
        body.rot = old.rot;
        body.v = moved.as_vec3() * (1.0 / dt);
        body.w = turned * (1.0 / dt);
        (old.pos, body)
    }
}

/// Accumulated impulses, world space.
#[derive(Clone, Copy, Debug, Default)]
struct Impulses {
    linear: Vec3,
    angular: Vec3,
    along: f32,
    motor: f32,
    /// Lower and upper limit.
    limits: [f32; 2],
}

impl Impulses {
    /// Around the axis of a hinge.
    fn axial(&self) -> f32 {
        self.motor + self.limits[0] - self.limits[1]
    }
}

/// A `Joint` component resolved for one step. Body A is the target, body B the owner.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub owner: Entity,
    pub joint: Joint,
    pub ends: [End; 2],
    pub bodies: [usize; 2],
    /// Has at least one awake body.
    pub active: bool,
    /// An end is being moved from outside, so the bodies must not fall asleep.
    pub driven: bool,
    /// Greatest force, or torque at an arm of a metre, of a character that holds something.
    pub strength: f32,
    /// A body in it stays in the XY plane.
    pub flat: bool,
    /// Attachment points in the frames of the joined objects, in metres.
    anchors: [Vec3; 2],
    /// The same in the frames of the bodies, which can consist of several objects.
    held: [Vec3; 2],
    /// Hinge axis in the frame of body A.
    axis: Vec3,
    /// Rotation of B relative to A at rest.
    rest: Quat,
    /// From the origin of A to the origin of B at the start of the step.
    d: Vec3,
    impulses: Impulses,
}

v2_ecs::pack!(End {
    entity,
    pos,
    rot,
    scale
});
v2_ecs::pack!(Impulses {
    linear,
    angular,
    along,
    motor,
    limits
});
v2_ecs::pack!(Link {
    owner,
    joint,
    ends,
    bodies,
    active,
    driven,
    strength,
    flat,
    anchors,
    held,
    axis,
    rest,
    d,
    impulses
});

impl Link {
    /// Usable joints of the world, ordered by owner.
    pub fn collect(world: &World, out: &mut Vec<Link>) {
        out.clear();
        out.extend(world.iter::<Joint>().filter_map(|(owner, &joint)| {
            // It would take everything along that it holds.
            if !joint.is_usable() {
                return None;
            }
            let is_off = |e| world.has::<Inactive>(e);
            if is_off(owner) || !joint.to_world && is_off(joint.target) {
                return None;
            }
            let own = End::of(world, owner)?;
            let (target, target_anchor) = if joint.to_world {
                (End::world_point(joint.target_anchor), Vec3::ZERO)
            } else if joint.target == owner {
                return None;
            } else {
                let end = End::of(world, joint.target)?;
                (end, joint.target_anchor.as_vec3() * end.scale)
            };
            Some(Link {
                owner,
                joint,
                ends: [target, own],
                bodies: [0; 2],
                active: false,
                driven: false,
                strength: f32::INFINITY,
                flat: false,
                anchors: [target_anchor, joint.anchor * own.scale],
                held: [Vec3::ZERO; 2],
                axis: unit_or(joint.axis, Vec3::Y),
                rest: joint.rest_rotation,
                d: Vec3::ZERO,
                impulses: Impulses::default(),
            })
        }));
        out.sort_unstable_by_key(|l| l.owner);
    }

    /// Keeps the impulses of the previous step while the joint is still the same constraint.
    pub fn continue_from(&mut self, old: &Link) {
        if old.joint.kind == self.joint.kind && old.ends[0].entity == self.ends[0].entity {
            self.impulses = old.impulses;
        }
    }

    /// Origin and body for an immovable end, see `End::driven_body`.
    pub fn driven_body(&self, side: usize, before: Option<&End>, dt: f32) -> (DVec3, Body) {
        let mut reach = self.anchors[side].length();
        if matches!(self.joint.kind, JointKind::Weld | JointKind::Hinge) {
            reach += self.anchors[1 - side].length();
        }
        self.ends[side].driven_body(before, reach, dt)
    }

    /// Whether the attachment points moved relative to their objects.
    pub fn reattached(&self, old: &Link) -> bool {
        self.anchors != old.anchors
    }

    /// `frames` are the poses of the joined objects in their bodies.
    pub fn attach(&mut self, bodies: [usize; 2], origins: [DVec3; 2], frames: [(Vec3, Quat); 2]) {
        self.bodies = bodies;
        let [(_, turn_a), (_, turn_b)] = frames;
        self.held = std::array::from_fn(|i| {
            let (at, turn) = frames[i];
            at + turn.rotate_vec3(self.anchors[i])
        });
        self.axis = turn_a.rotate_vec3(self.axis);
        self.rest = turn_a * self.rest * turn_b.conjugate();
        self.d = (origins[1] - origins[0]).as_vec3();
        self.active = true;
        if self.is_loose() {
            self.impulses = Impulses {
                linear: self.impulses.linear,
                ..Impulses::default()
            };
        }
    }

    /// Hinge axis, world space. One that a flat body turns around has no error at all, or else the
    /// body would seem to lean and could not turn.
    fn axis(&self, a: &Body) -> Vec3 {
        let axis = a.rot.rotate_vec3(self.axis);
        match self.flat && axis.z.abs() > UPRIGHT {
            true => Vec3::Z * axis.z.signum(),
            false => axis,
        }
    }

    /// A flat body cannot turn around such a hinge, so that only holds it.
    fn is_loose(&self) -> bool {
        let axis = self.ends[0]
            .rot
            .rotate_vec3(unit_or(self.joint.axis, Vec3::Y));
        self.flat && self.joint.kind == JointKind::Hinge && axis.z.abs() <= UPRIGHT
    }

    /// True while something other than gravity and contacts still drives the bodies.
    /// `gained` is the largest acceleration of the two bodies.
    pub fn busy(&self, bodies: &[Body], gained: f32) -> bool {
        let (a, b) = (&bodies[self.bodies[0]], &bodies[self.bodies[1]]);
        let j = &self.joint;
        let working = match j.kind {
            JointKind::Hinge if self.is_loose() => false,
            JointKind::Hinge if j.motor_torque > 0.0 && j.motor_speed != 0.0 => {
                let angle = self.angle(a, b);
                let at_stop = |[min, max]: [f32; 2]| {
                    if j.motor_speed > 0.0 {
                        angle > max - AT_LIMIT
                    } else {
                        angle < min + AT_LIMIT
                    }
                };
                !self.limits().is_some_and(at_stop)
            }
            JointKind::Spring => {
                let (row, _) = self.row(a, b);
                let damped = j.damping * row.speed(a, b).abs() * (a.inv_mass + b.inv_mass);
                damped > SETTLED || gained > BALANCED
            }
            _ => false,
        };
        working || self.driven
    }

    fn arms(&self, a: &Body, b: &Body) -> [Vec3; 2] {
        [
            a.rot.rotate_vec3(self.held[0]),
            b.rot.rotate_vec3(self.held[1]),
        ]
    }

    /// From the attachment point on A to the one on B.
    fn gap(&self, a: &Body, b: &Body, [ra, rb]: [Vec3; 2]) -> Vec3 {
        self.d + (b.moved - a.moved) + rb - ra
    }

    /// Row along the line between the attachment points, and the current distance.
    fn row(&self, a: &Body, b: &Body) -> (Row, f32) {
        let [ra, rb] = self.arms(a, b);
        let gap = self.gap(a, b, [ra, rb]);
        (Row::new(unit_or(gap, Vec3::Y), ra, rb, a, b), gap.length())
    }

    /// Rotation of B away from its rest orientation, world space.
    fn twist(&self, a: &Body, b: &Body) -> Quat {
        b.rot * (a.rot * self.rest).conjugate()
    }

    fn angle(&self, a: &Body, b: &Body) -> f32 {
        let angle = hinge_angle(self.twist(a, b), self.axis(a));
        // Put the jump by a full turn as far from the allowed range as possible.
        let middle = self.limits().map_or(0.0, |[min, max]| (min + max) * 0.5);
        middle + wrap(angle - middle)
    }

    /// Limits in radians, or `None` when the hinge may turn all the way around.
    fn limits(&self) -> Option<[f32; 2]> {
        let (a, b) = (self.joint.min_angle, self.joint.max_angle);
        ((a - b).abs() < 360.0).then(|| [a.min(b).to_radians(), a.max(b).to_radians()])
    }

    pub fn warm_start(&self, bodies: &mut [Body]) {
        let (mut a, mut b) = self.load(bodies);
        let i = &self.impulses;
        if matches!(self.joint.kind, JointKind::Distance | JointKind::Spring) {
            let (row, _) = self.row(&a, &b);
            row.apply(&mut a, &mut b, i.along);
        } else {
            let axis = self.axis(&a);
            turn(&mut a, &mut b, i.angular + axis * i.axial());
            let arms = self.arms(&a, &b);
            push(&mut a, &mut b, arms, i.linear);
        }
        self.store(bodies, &a, &b);
    }

    /// With `soft` also corrects positions, without it only removes the speed that this added.
    pub fn solve(&mut self, bodies: &mut [Body], soft: Option<Soft>, h: f32) {
        let (mut a, mut b) = self.load(bodies);
        match self.joint.kind {
            JointKind::Hinge if self.is_loose() => self.solve_point(&mut a, &mut b, soft, h),
            JointKind::Weld | JointKind::Hinge => self.solve_fixed(&mut a, &mut b, soft, h),
            JointKind::Point => self.solve_point(&mut a, &mut b, soft, h),
            JointKind::Distance => self.solve_distance(&mut a, &mut b, soft, h),
            // A spring has no position error to correct, so it is done after the first pass.
            JointKind::Spring if soft.is_some() => self.solve_distance(&mut a, &mut b, soft, h),
            JointKind::Spring => {}
        }
        self.store(bodies, &a, &b);
    }

    fn load(&self, bodies: &[Body]) -> (Body, Body) {
        (bodies[self.bodies[0]], bodies[self.bodies[1]])
    }

    fn store(&self, bodies: &mut [Body], a: &Body, b: &Body) {
        for (i, from) in self.bodies.into_iter().zip([a, b]) {
            (bodies[i].v, bodies[i].w) = (from.v, from.w);
        }
    }

    fn solve_point(&mut self, a: &mut Body, b: &mut Body, soft: Option<Soft>, h: f32) {
        let soft = soft.unwrap_or(Soft::RIGID);
        let arms = self.arms(a, b);
        let [ra, rb] = arms;
        let k = [Vec3::X, Vec3::Y, Vec3::Z].map(|e| {
            let turned_a = mul(&a.inv_inertia, ra.cross(e)).cross(ra);
            let turned_b = mul(&b.inv_inertia, rb.cross(e)).cross(rb);
            e * (a.inv_mass + b.inv_mass) + turned_a + turned_b
        });
        let pull = capped(self.gap(a, b, arms) * soft.bias_rate, MAX_PULL_SPEED);
        let speed = b.v + b.w.cross(rb) - a.v - a.w.cross(ra);
        let old = self.impulses.linear;
        let add = solve3(&k, speed + pull) * -soft.mass_scale - old * soft.impulse_scale;
        self.impulses.linear = capped(old + add, self.strength * h);
        push(a, b, arms, self.impulses.linear - old);
    }

    /// Weld or hinge: the attachment point and the rotation solved as one system. Solved in turn
    /// they undo each other when a small body sits at the end of a long arm.
    fn solve_fixed(&mut self, a: &mut Body, b: &mut Body, soft: Option<Soft>, h: f32) {
        let soft = soft.unwrap_or(Soft::RIGID);
        let arms = self.arms(a, b);
        let is_hinge = self.joint.kind == JointKind::Hinge;
        let axis = self.axis(a);
        let (dirs, error) = if is_hinge {
            let t1 = across(axis);
            let own = self.rest.conjugate();
            let own = b.rot.rotate_vec3(own.rotate_vec3(self.axis));
            let lean = axis.cross(own);
            // Opposite axes have no preferred way back, so pick one.
            let error = unit_or(lean, t1) * lean.length().atan2(axis.dot(own));
            ([t1, axis.cross(t1), axis], error)
        } else {
            let error = rotation_vector(self.twist(a, b));
            ([Vec3::X, Vec3::Y, Vec3::Z], error)
        };
        let block = Block::new(a, b, arms, dirs);
        let old = self.impulses;
        let old_turn = old.angular + axis * old.axial();

        let pull = capped(self.gap(a, b, arms) * soft.bias_rate, MAX_PULL_SPEED);
        let turn_back = capped(error * soft.bias_rate, MAX_TURN_SPEED);
        let speed = block.speeds(a, b);
        let bias = block.rows(pull, turn_back);
        // Yield in proportion to the speed that the whole impulse gives, not each part of it.
        let (mut fa, mut fb) = (at_rest(a), at_rest(b));
        push(&mut fa, &mut fb, arms, old.linear);
        turn(&mut fa, &mut fb, old_turn);
        let given = block.speeds(&fa, &fb);
        let mut wanted: [f64; 6] = std::array::from_fn(|i| {
            (-soft.mass_scale * (speed[i] + bias[i]) - soft.impulse_scale * given[i]) as f64
        });
        block.forward(&mut wanted);
        if is_hinge {
            // Speed around the axis once the other rows are satisfied.
            let free = speed[5] + block.carried(&wanted) as f32;
            wanted[5] = self.solve_axis(a, b, soft, h, free, block.inv[5] as f32) as f64;
        } else {
            wanted[5] *= block.inv[5];
        }
        let add = block.backward(wanted);
        let most = self.strength * h;
        self.impulses.linear = capped(old.linear + Vec3::new(add[0], add[1], add[2]), most);
        push(a, b, arms, self.impulses.linear - old.linear);
        let (mut before, mut add_turn) = (old.angular, dirs[0] * add[3] + dirs[1] * add[4]);
        let around = dirs[2] * add[5];
        if is_hinge {
            // The axis turned since the impulse was stored.
            before -= axis * axis.dot(before);
            turn(a, b, around);
        } else {
            add_turn += around;
        }
        self.impulses.angular = capped(before + add_turn, most);
        turn(a, b, self.impulses.angular - before);
    }

    /// Motor and limits of a hinge. Returns the impulse to add around the axis.
    fn solve_axis(
        &mut self,
        a: &Body,
        b: &Body,
        soft: Soft,
        h: f32,
        mut speed: f32,
        mass: f32,
    ) -> f32 {
        let j = self.joint;
        let before = self.impulses.axial();
        if mass <= 0.0 {
            return 0.0;
        }
        // A game may write anything here, and `clamp` would panic.
        let cap = (j.motor_torque * h).max(0.0);
        let wanted = mass * (j.motor_speed.to_radians() - speed);
        let total = (self.impulses.motor + wanted).clamp(-cap, cap);
        speed += (total - self.impulses.motor) / mass;
        self.impulses.motor = total;

        let Some([min, max]) = self.limits() else {
            self.impulses.limits = [0.0; 2];
            return self.impulses.axial() - before;
        };
        let angle = self.angle(a, b);
        for (i, sign, room) in [(0, 1.0, angle - min), (1, -1.0, max - angle)] {
            // Before the limit is reached only the speed that would pass it is removed.
            let (bias, s) = if room > 0.0 {
                (room / h, Soft::RIGID)
            } else {
                ((room * soft.bias_rate).max(-MAX_TURN_SPEED), soft)
            };
            let old = self.impulses.limits[i];
            // Yields to a load, but not to the motor that pushes against it.
            let load = (old + sign * self.impulses.motor).max(0.0).min(old);
            let add = -mass * s.mass_scale * (sign * speed + bias) - s.impulse_scale * load;
            let total = (old + add).max(0.0).min(self.strength * h);
            speed += sign * (total - old) / mass;
            self.impulses.limits[i] = total;
        }
        self.impulses.axial() - before
    }

    fn solve_distance(&mut self, a: &mut Body, b: &mut Body, soft: Option<Soft>, h: f32) {
        let j = self.joint;
        let (row, length) = self.row(a, b);
        let stretch = length - j.rest_length;
        let old = self.impulses.along;
        let add = if j.kind == JointKind::Spring {
            // Spring and damper forces at the end of the substep, which is stable for any values.
            let give = h * (j.damping + h * j.stiffness);
            let give = if give > 0.0 { 1.0 / give } else { 0.0 };
            let wanted = row.speed(a, b) + stretch * h * j.stiffness * give + give * old;
            if give > 0.0 && row.mass > 0.0 {
                -wanted / (1.0 / row.mass + give)
            } else {
                -old
            }
        } else {
            let soft = soft.unwrap_or(Soft::RIGID);
            let pull = (stretch * soft.bias_rate).clamp(-MAX_PULL_SPEED, MAX_PULL_SPEED);
            -row.mass * soft.mass_scale * (row.speed(a, b) + pull) - soft.impulse_scale * old
        };
        let mut most = self.strength * h;
        if j.max_force > 0.0 {
            most = most.min(j.max_force * h);
        }
        let total = (old + add).clamp(-most, most);
        row.apply(a, b, total - old);
        self.impulses.along = total;
    }
}

impl Joint {
    /// Joins `owner` to `target`, or to the world, at `pivot` without moving anything: the
    /// current poses become the rest pose. A distance joint or a spring runs from `pivot` to the
    /// centre of the owner. `None` when an object is missing or is joined to itself.
    pub fn connect(
        world: &World,
        owner: Entity,
        target: Option<Entity>,
        kind: JointKind,
        pivot: DVec3,
        axis: Vec3,
    ) -> Option<Self> {
        let own = End::of(world, owner)?;
        let other = match target {
            Some(e) if e == owner => return None,
            Some(e) => End::of(world, e)?,
            None => End::world_point(DVec3::ZERO),
        };
        let local = |end: &End| end.to_local((pivot - end.pos).as_vec3());
        let line = matches!(kind, JointKind::Distance | JointKind::Spring);
        Some(Self {
            target: target.unwrap_or(Entity::INVALID),
            to_world: target.is_none(),
            kind,
            anchor: if line { Vec3::ZERO } else { local(&own) },
            target_anchor: match target {
                Some(_) => local(&other).as_dvec3(),
                None => pivot,
            },
            axis: other.rot.conjugate().rotate_vec3(unit_or(axis, Vec3::Y)),
            rest_rotation: (other.rot.conjugate() * own.rot).normalize(),
            rest_length: if line {
                (own.pos - pivot).length() as f32
            } else {
                0.0
            },
            ..Self::default()
        })
    }

    /// Same joint for a copy of its owner that stands `step` away.
    pub fn shifted(&self, world: &World, step: DVec3) -> Self {
        let mut joint = *self;
        if joint.to_world {
            joint.target_anchor += step;
        } else if let Some(end) = End::of(world, joint.target) {
            joint.target_anchor += end.to_local(step.as_vec3()).as_dvec3();
        }
        joint
    }

    /// Attachment point on the target, world space.
    pub fn pivot(&self, world: &World) -> Option<DVec3> {
        if self.to_world {
            return Some(self.target_anchor);
        }
        let end = End::of(world, self.target)?;
        let offset = self.target_anchor.as_vec3() * end.scale;
        Some(end.pos + end.rot.rotate_vec3(offset).as_dvec3())
    }

    /// How far the owner has turned around the hinge from its rest pose, in degrees.
    pub fn angle(&self, target_rotation: Quat, owner_rotation: Quat) -> f32 {
        let twist = owner_rotation * (target_rotation * self.rest_rotation).conjugate();
        let axis = target_rotation.rotate_vec3(unit_or(self.axis, Vec3::Y));
        hinge_angle(twist, axis).to_degrees()
    }
}

/// Applies an impulse at the attachment points.
fn push(a: &mut Body, b: &mut Body, [ra, rb]: [Vec3; 2], impulse: Vec3) {
    a.v -= impulse * a.inv_mass;
    a.w -= mul(&a.inv_inertia, ra.cross(impulse));
    b.v += impulse * b.inv_mass;
    b.w += mul(&b.inv_inertia, rb.cross(impulse));
}

fn turn(a: &mut Body, b: &mut Body, impulse: Vec3) {
    a.w -= mul(&a.inv_inertia, impulse);
    b.w += mul(&b.inv_inertia, impulse);
}

/// The same body without its motion.
fn at_rest(body: &Body) -> Body {
    Body {
        v: Vec3::ZERO,
        w: Vec3::ZERO,
        ..*body
    }
}

/// Response of two bodies to an impulse at the attachment point (rows 0 to 2) and to a turning
/// impulse around three directions (rows 3 to 5), factored as `L D Lt`. The last row can be
/// given a value of its own, which is how motors and limits take part.
struct Block {
    arms: [Vec3; 2],
    dirs: [Vec3; 3],
    l: [[f64; 6]; 6],
    /// Inverse of `D`.
    inv: [f64; 6],
}

impl Block {
    fn new(a: &Body, b: &Body, arms: [Vec3; 2], dirs: [Vec3; 3]) -> Self {
        let mut block = Self {
            arms,
            dirs,
            l: [[0.0; 6]; 6],
            inv: [0.0; 6],
        };
        // For a small body on a long arm only a tiny part of these numbers is left for the last
        // rows, so all of this needs the extra digits.
        let straight = f64::from(a.inv_mass) + f64::from(b.inv_mass);
        let mut rows: [[f64; 6]; 6] = Default::default();
        for (i, row) in rows.iter_mut().enumerate().take(3) {
            row[i] = straight;
        }
        for (body, arm) in [(a, arms[0]), (b, arms[1])] {
            if body.inv_inertia == [Vec3::ZERO; 3] {
                continue;
            }
            let [x, y, z] = UNIT.map(|e| arm.cross(e));
            let moments = [x, y, z, dirs[0], dirs[1], dirs[2]].map(double);
            let [x, y, z] = body.inv_inertia.map(double);
            for i in 0..6 {
                let m = moments[i];
                let spin = [dot(x, m), dot(y, m), dot(z, m)];
                for j in 0..=i {
                    rows[i][j] += dot(spin, moments[j]);
                }
            }
        }
        for (i, mut row) in rows.into_iter().enumerate() {
            let scale = row[i];
            for j in 0..i {
                for k in 0..j {
                    row[j] -= row[k] * block.l[j][k];
                }
            }
            for j in 0..i {
                block.l[i][j] = row[j] * block.inv[j];
                row[i] -= row[j] * block.l[i][j];
            }
            block.inv[i] = if row[i] > scale * 1e-12 {
                1.0 / row[i]
            } else {
                0.0
            };
        }
        block
    }

    fn rows(&self, linear: Vec3, angular: Vec3) -> [f32; 6] {
        let [x, y, z] = self.dirs.map(|d| d.dot(angular));
        [linear.x, linear.y, linear.z, x, y, z]
    }

    /// Relative velocity of the attachment points and of the rotations.
    fn speeds(&self, a: &Body, b: &Body) -> [f32; 6] {
        let [ra, rb] = self.arms;
        self.rows(b.v + b.w.cross(rb) - a.v - a.w.cross(ra), b.w - a.w)
    }

    fn forward(&self, v: &mut [f64; 6]) {
        for i in 1..6 {
            for j in 0..i {
                v[i] -= self.l[i][j] * v[j];
            }
        }
    }

    /// What the first five rows add to the speed of the last one.
    fn carried(&self, forward: &[f64; 6]) -> f64 {
        (0..5).map(|j| self.l[5][j] * forward[j]).sum()
    }

    /// Impulses from the result of `forward`, with the last one already known.
    fn backward(&self, mut v: [f64; 6]) -> [f32; 6] {
        for i in (0..5).rev() {
            v[i] *= self.inv[i];
            for j in i + 1..6 {
                v[i] -= self.l[j][i] * v[j];
            }
        }
        v.map(|x| x as f32)
    }
}

fn double(v: Vec3) -> [f64; 3] {
    v.to_array().map(f64::from)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn solve3(k: &[Vec3; 3], v: Vec3) -> Vec3 {
    let across = k[1].cross(k[2]);
    let det = k[0].dot(across);
    if det.abs() < f32::MIN_POSITIVE {
        return Vec3::ZERO;
    }
    Vec3::new(
        v.dot(across),
        k[0].dot(v.cross(k[2])),
        k[0].dot(k[1].cross(v)),
    ) / det
}

fn hinge_angle(twist: Quat, axis: Vec3) -> f32 {
    let along = Vec3::new(twist.x, twist.y, twist.z).dot(axis);
    wrap(2.0 * along.atan2(twist.w))
}

fn wrap(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

/// Axis times angle of the shorter way around.
pub fn rotation_vector(q: Quat) -> Vec3 {
    let sign = if q.w < 0.0 { -1.0 } else { 1.0 };
    let v = Vec3::new(q.x, q.y, q.z) * sign;
    let len = v.length();
    if len < 1e-6 {
        return v * 2.0;
    }
    v * (2.0 * len.atan2(q.w * sign) / len)
}

fn capped(v: Vec3, limit: f32) -> Vec3 {
    let len = v.length();
    if len > limit { v * (limit / len) } else { v }
}

fn unit_or(v: Vec3, fallback: Vec3) -> Vec3 {
    let len = v.length();
    if len > 1e-6 { v / len } else { fallback }
}

/// Some unit vector perpendicular to `n`.
pub fn across(n: Vec3) -> Vec3 {
    let t = if n.x.abs() < 0.6 { Vec3::X } else { Vec3::Y };
    n.cross(t).normalize()
}
