//! Resolve approaching pairs at a common instant before integrating the
//! remaining part of the tick. All impulses act on complete logical bodies.
use super::{
    broad_phase::{Candidates, Pair},
    rounded::{Gap, Hit},
    *,
};
use crate::math::cross;

const MAX_CONTACTS: usize = 65_536;
const MAX_IMPACTS: usize = 128;

struct Contact {
    a: usize,
    b: usize,
    normal: V,
    rebound: f64,
    friction: f64,
    impulse: f64,
    tangent: V,
    /// Contact-point arm from the centre of body `a`; zero without angular DOF.
    arm_a: V,
    /// Contact-point arm from the centre of body `b`; zero without angular DOF.
    arm_b: V,
    /// Tangential inverse effective mass contributed by rotational inertia.
    angular: f64,
    fixed_faces: u8,
    thickness: f64,
}

impl Contact {
    fn normal_speed(&self, bodies: &[Motion]) -> f64 {
        dot(
            sub(bodies[self.a].velocity, bodies[self.b].velocity),
            self.normal,
        )
    }

    fn unresolved(&self, bodies: &[Motion], dt: f64) -> bool {
        // Limit the unresolved inward displacement relative to the thinnest
        // participating object. Never integrate a fast unsolved pair through
        // a wall just because its time of first impact was zero.
        let shortfall = self.rebound - self.normal_speed(bodies);
        !shortfall.is_finite() || shortfall * dt > self.thickness * f64::EPSILON.sqrt()
    }

    fn apply(&self, bodies: &mut [Motion], impulse: V) {
        let a = &mut bodies[self.a];
        a.velocity = add(a.velocity, scale(impulse, a.inv_mass));
        if self.b != 0 {
            let b = &mut bodies[self.b];
            b.velocity = sub(b.velocity, scale(impulse, b.inv_mass));
        }
    }

    fn apply_tangent(&self, bodies: &mut [Motion], impulse: V) {
        let a = &mut bodies[self.a];
        if a.inv_inertia > 0. {
            let torque = cross(self.arm_a, impulse);
            a.angular_velocity = add(a.angular_velocity, scale(torque, a.inv_inertia));
        }
        if self.b != 0 {
            let b = &mut bodies[self.b];
            if b.inv_inertia > 0. {
                let torque = cross(self.arm_b, impulse);
                b.angular_velocity = sub(b.angular_velocity, scale(torque, b.inv_inertia));
            }
        }
    }

    fn solve(&mut self, bodies: &mut [Motion]) -> bool {
        let before = (self.impulse, self.tangent);
        let (a, b) = (bodies[self.a], bodies[self.b]);
        let inv = a.inv_mass + b.inv_mass;
        let relative = sub(a.velocity, b.velocity);
        let speed = dot(relative, self.normal);
        let next = (self.impulse + (self.rebound - speed) / inv).max(0.);
        let normal_delta = scale(self.normal, next - self.impulse);
        self.impulse = next;
        let mut tangent_delta = [0.; 3];
        if self.friction > 0. {
            // Non-rotating pairs keep the original scalar tangential update
            // bit for bit. A sphere's contact point also moves with omega x r;
            // its radial arm makes the tangential effective mass include
            // rotational inertia, so friction converts sliding into rolling.
            let (slip, inverse) = if self.angular == 0. {
                (sub(relative, scale(self.normal, speed)), inv)
            } else {
                let point_a = add(a.velocity, cross(a.angular_velocity, self.arm_a));
                let point_b = add(b.velocity, cross(b.angular_velocity, self.arm_b));
                let contact = sub(point_a, point_b);
                let normal_speed = dot(contact, self.normal);
                (
                    sub(contact, scale(self.normal, normal_speed)),
                    inv + self.angular,
                )
            };
            let mut candidate = sub(self.tangent, scale(slip, inverse.recip()));
            let length = norm(candidate);
            let limit = self.friction * next;
            if length > limit {
                candidate = scale(candidate, limit / length);
            }
            tangent_delta = sub(candidate, self.tangent);
            self.tangent = candidate;
        }
        let impulse = add(normal_delta, tangent_delta);
        self.apply(bodies, impulse);
        if self.angular != 0. && tangent_delta != [0.; 3] {
            self.apply_tangent(bodies, tangent_delta);
        }
        before != (self.impulse, self.tangent)
    }
}

// Simultaneous impacts in a stack can propagate slower than the configured
// number of local passes. Correct their residual in the space of active
// normal constraints, without materializing a quadratic matrix.
fn refine_normals(contacts: &[Contact], bodies: &mut [Motion]) {
    let active: Vec<_> = contacts
        .iter()
        .filter(|c| c.impulse > 0. || c.normal_speed(bodies) < 0.)
        .collect();
    let mut residual: Vec<_> = active
        .iter()
        .map(|c| c.rebound - c.normal_speed(bodies))
        .collect();
    let mut direction = residual.clone();
    let mut solution = vec![0.; active.len()];
    let mut delta = vec![[0.; 3]; bodies.len()];
    let mut square = residual.iter().map(|v| v * v).sum::<f64>();
    let target = square * 1e-24;
    // Small islands may need one iteration per active row. Bound total
    // work for dense contact graphs instead of truncating a long chain.
    let visits = 4_194_304 / active.len().max(1);
    for _ in 0..active.len().min(visits) {
        if square <= target {
            break;
        }
        delta.fill([0.; 3]);
        for (c, &x) in active.iter().zip(&direction) {
            let f = scale(c.normal, x);
            delta[c.a] = add(delta[c.a], f);
            delta[c.b] = sub(delta[c.b], f);
        }
        let mut energy = 0.;
        for (change, body) in delta.iter_mut().zip(bodies.iter()) {
            energy += dot(*change, *change) * body.inv_mass;
            *change = scale(*change, body.inv_mass);
        }
        if energy <= 0. || !energy.is_finite() {
            return;
        }
        let alpha = square / energy;
        let mut next = 0.;
        for (i, c) in active.iter().enumerate() {
            solution[i] += alpha * direction[i];
            residual[i] -= alpha * dot(c.normal, sub(delta[c.a], delta[c.b]));
            next += residual[i] * residual[i];
        }
        for (d, r) in direction.iter_mut().zip(&residual) {
            *d = r + (next / square) * *d;
        }
        square = next;
    }
    // A dependent set or a solution requiring attraction/slip must stay
    // with the unilateral friction solver. Do not partially apply a block.
    if !square.is_finite()
        || square > target
        || active.iter().zip(&solution).any(|(c, &x)| {
            let total = c.impulse + x;
            !total.is_finite() || total < 0. || norm(c.tangent) > c.friction * total
        })
    {
        return;
    }
    for (c, change) in active.into_iter().zip(solution) {
        c.apply(bodies, scale(c.normal, change));
    }
}

impl World<'_> {
    fn position(&self, part: Part) -> V {
        add(self.motions[part.owner].center, part.offset)
    }

    pub(super) fn gap(&self, Pair(i, j): Pair) -> Gap {
        let a = self.parts[i];
        if let Some(&b) = self.parts.get(j) {
            let relative = sub(self.position(a), self.position(b));
            a.shape.plus(b.shape).gap(
                relative,
                sub(
                    self.motions[a.owner].velocity,
                    self.motions[b.owner].velocity,
                ),
            )
        } else {
            a.shape.triangle_gap(
                self.position(a),
                self.motions[a.owner].velocity,
                &self.triangles[j - self.parts.len()],
            )
        }
    }

    fn material(&self, Pair(i, j): Pair) -> (usize, usize, f64, f64) {
        let a = self.parts[i];
        self.parts
            .get(j)
            .map_or((a.owner, 0, a.rebound, a.friction), |b| {
                // Fixed surfaces prescribe their response. Two dynamic
                // bodies use their combined material, as in the discrete API.
                if b.owner == 0 {
                    return (a.owner, 0, b.rebound, b.friction);
                }
                (
                    a.owner,
                    b.owner,
                    a.rebound.max(b.rebound),
                    a.friction.max(b.friction),
                )
            })
    }

    pub(super) fn impact(&self, pair: Pair, limit: f64) -> Option<Hit> {
        let Pair(i, j) = pair;
        let a = self.parts[i];
        let v = self.motions[a.owner].velocity;
        let (relative, hit) = if let Some(&b) = self.parts.get(j) {
            let speed = sub(v, self.motions[b.owner].velocity);
            if speed == [0.; 3] {
                return None;
            }
            let delta = sub(self.position(a), self.position(b));
            (speed, a.shape.plus(b.shape).impact(delta, speed, limit)?)
        } else {
            if v == [0.; 3] {
                return None;
            }
            (
                v,
                a.shape.cast_triangle(
                    self.position(a),
                    v,
                    limit,
                    &self.triangles[j - self.parts.len()],
                )?,
            )
        };
        (dot(relative, hit.normal) < 0.).then_some(hit)
    }

    pub(super) fn tolerance(&self, pair: Pair) -> f64 {
        let extent = self.parts[pair.0].shape.envelope();
        64. * f64::EPSILON * extent.into_iter().fold(0., f64::max)
    }

    fn project_positions(&mut self, pairs: &[Pair], iterations: usize) -> bool {
        let mut moved = false;
        for _ in 0..iterations {
            let mut corrected = false;
            for &pair in pairs {
                let gap = self.gap(pair);
                if gap.distance >= 0. {
                    continue;
                }
                let (i, j, _, _) = self.material(pair);
                let (a, b) = (self.motions[i], self.motions[j]);
                if a.inv_mass + b.inv_mass == 0. {
                    continue;
                }
                let change = scale(gap.normal, -gap.distance / (a.inv_mass + b.inv_mass));
                self.motions[i].center = add(a.center, scale(change, a.inv_mass));
                if j != 0 {
                    self.motions[j].center = sub(b.center, scale(change, b.inv_mass));
                }
                corrected |=
                    self.motions[i].center != a.center || self.motions[j].center != b.center;
            }
            if !corrected {
                break;
            }
            moved = true;
        }
        moved
    }

    // Identify supporting planes of a static box in the Minkowski sum.
    // A face against one tile already keeps a shared edge out of the next.
    fn fixed_faces(&self, pair: Pair) -> u8 {
        let a = self.parts[pair.0];
        let Some(&b) = self.parts.get(pair.1) else {
            return 0;
        };
        if b.owner != 0 || b.shape.radius != 0. || a.shape.radius != 0. {
            return 0;
        }
        let half = add(a.shape.half, b.shape.half);
        let delta = sub(self.position(a), b.offset);
        let mut planes = 0;
        for i in 0..3 {
            if half[i] > 0. && (delta[i].abs() - half[i]).abs() <= self.tolerance(pair) {
                planes |= 1 << (2 * i + usize::from(delta[i] < 0.));
            }
        }
        planes
    }

    fn collect(
        &self,
        pairs: &[Pair],
        forced: Option<(Pair, Hit)>,
        remaining: f64,
        contacts: &mut Vec<Contact>,
    ) -> Result<(), Error> {
        contacts.clear();
        for &pair in pairs {
            let gap = self.gap(pair);
            if !gap.distance.is_finite() || !finite3(gap.normal) {
                return Err(Error::Overflow);
            }
            let normal = if let Some((_, hit)) = forced.filter(|(key, _)| *key == pair) {
                hit.normal
            } else if gap.distance <= self.tolerance(pair) {
                gap.normal
            } else {
                continue;
            };
            if contacts.len() == MAX_CONTACTS {
                return Err(Error::ContactLimit);
            }
            let (a, b, elasticity, friction) = self.material(pair);
            let relative = sub(self.motions[a].velocity, self.motions[b].velocity);
            let speed = dot(relative, normal);
            if self.motions[a].inv_mass + self.motions[b].inv_mass == 0. {
                // Both trajectories are prescribed. No impulse can reconcile
                // a crossing. Ending exactly at first contact is admissible.
                let tolerance = self.tolerance(pair);
                if gap.distance < -tolerance || remaining * speed < -tolerance {
                    return Err(Error::BlockedLink);
                }
                continue;
            }
            let width = |p: &Part| dot(p.shape.half, normal.map(f64::abs)) + p.shape.radius;
            let thickness =
                width(&self.parts[pair.0]).min(self.parts.get(pair.1).map_or(f64::INFINITY, width));
            let arm = |owner: usize, side: f64| -> V {
                let motion = &self.motions[owner];
                if motion.inv_inertia > 0. {
                    scale(normal, side * motion.angular_radius)
                } else {
                    [0.; 3]
                }
            };
            let arm_a = arm(a, -1.);
            let arm_b = arm(b, 1.);
            let angular = self.motions[a].inv_inertia
                * self.motions[a].angular_radius
                * self.motions[a].angular_radius
                + self.motions[b].inv_inertia
                    * self.motions[b].angular_radius
                    * self.motions[b].angular_radius;
            contacts.push(Contact {
                thickness,
                a,
                b,
                normal,
                friction,
                rebound: -speed.min(0.) * elasticity,
                impulse: 0.,
                tangent: [0.; 3],
                arm_a,
                arm_b,
                angular,
                fixed_faces: self.fixed_faces(pair),
            });
        }
        if contacts.iter().any(|c| c.fixed_faces.count_ones() > 1) {
            let mut faces = vec![0u8; self.motions.len()];
            for c in contacts.iter().filter(|c| c.fixed_faces.is_power_of_two()) {
                faces[c.a] |= c.fixed_faces;
            }
            contacts.retain(|c| c.fixed_faces.count_ones() < 2 || faces[c.a] & c.fixed_faces == 0);
        }
        Ok(())
    }

    pub(super) fn advance(&mut self, time: f64) -> Result<(), Error> {
        for b in &mut self.motions[1..] {
            b.center = std::array::from_fn(|i| b.velocity[i].mul_add(time, b.center[i]));
            if b.inv_inertia > 0. && b.angular_velocity != [0.; 3] && time != 0. {
                b.orientation = crate::rotation::advance(b.orientation, b.angular_velocity, time)
                    .map_err(|_| Error::Overflow)?;
            }
            if !finite3(b.center)
                || !finite3(b.velocity)
                || (b.inv_inertia > 0. && !finite3(b.angular_velocity))
            {
                return Err(Error::Overflow);
            }
        }
        Ok(())
    }

    pub(super) fn integrate(
        &mut self,
        dt: f64,
        iterations: usize,
        gravity: V,
    ) -> Result<(), Error> {
        let mut candidates = Candidates::default();
        let mut contacts = Vec::new();
        let mut remaining = dt;
        let mut forced = None;
        // Test the full motion first for large scenes with many isolated
        // bodies. A failed prediction falls back to current positions,
        // because resolving the initial contacts may shrink the sweep.
        let mut covered = self.dynamic > 24
            && dt > 0.
            && self.motions[1..].iter().any(|m| m.velocity != [0.; 3])
            && candidates.rebuild(self, dt).is_ok();
        for _ in 0..=MAX_IMPACTS {
            if covered {
                if candidates.pairs.is_empty() {
                    self.advance(remaining)?;
                    self.settle(&[], gravity);
                    return Ok(());
                }
                candidates.endpoint(self)?;
            } else {
                candidates.rebuild(self, 0.)?;
            }
            if let Some((pair, _)) = forced
                && let Err(at) = candidates.pairs.binary_search(&pair)
            {
                candidates.pairs.insert(at, pair);
            }
            let moved = self.project_positions(&candidates.pairs, iterations);
            self.collect(&candidates.pairs, forced, remaining, &mut contacts)?;
            for _ in 0..iterations {
                let mut changed = false;
                for contact in &mut contacts {
                    changed |= contact.solve(&mut self.motions);
                }
                // A full pass without a change is a fixed point. No
                // tolerance or shorter iteration budget is needed.
                if !changed {
                    break;
                }
            }
            if contacts.iter().any(|c| c.unresolved(&self.motions, dt)) {
                refine_normals(&contacts, &mut self.motions);
                if contacts.iter().any(|c| c.unresolved(&self.motions, dt)) {
                    return Err(Error::ImpactLimit);
                }
            }
            if remaining == 0. {
                self.settle(&contacts, gravity);
                return Ok(());
            }
            // No new contacts are possible for a stationary world with
            // unchanged positions. Preserve support, including sleep/wake.
            if !moved && self.motions[1..].iter().all(|m| m.velocity == [0.; 3]) {
                self.advance(remaining)?;
                self.settle(&contacts, gravity);
                return Ok(());
            }
            candidates.rebuild(self, remaining)?;
            if candidates.pairs.is_empty() {
                self.advance(remaining)?;
                self.settle(&[], gravity);
                return Ok(());
            }
            forced = None;
            let mut earliest = remaining;
            for &pair in &candidates.pairs {
                if let Some(hit) = self.impact(pair, earliest)
                    && (forced.is_none() || hit.time < earliest)
                    && self.gap(pair).distance > self.tolerance(pair)
                {
                    forced = Some((pair, hit));
                    earliest = hit.time;
                }
            }
            // An impulse changes velocity only after reaching its time of
            // impact. At that instant the old spans still cover the poses.
            covered = true;
            self.advance(earliest)?;
            remaining -= earliest;
        }
        Err(Error::ImpactLimit)
    }

    fn settle(&mut self, contacts: &[Contact], gravity: V) {
        // Propagate support up through stationary stacks. Lateral contact
        // with a wall cannot put a falling body to sleep.
        if contacts.is_empty() {
            for body in &mut self.motions[1..] {
                body.sleeping = false;
            }
            return;
        }
        let mut supported = vec![false; self.motions.len()];
        supported[0] = true;
        for _ in 0..self.motions.len() {
            let mut changed = false;
            for c in contacts {
                let slope = dot(c.normal, gravity);
                if supported[c.b] && !supported[c.a] && (slope < 0. || gravity == [0.; 3]) {
                    supported[c.a] = true;
                    changed = true;
                }
                if supported[c.a] && !supported[c.b] && (slope > 0. || gravity == [0.; 3]) {
                    supported[c.b] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for (m, rest) in self.motions.iter_mut().zip(supported).skip(1) {
            m.sleeping = rest
                && crate::sphere_3d::sleep_speed(m.velocity, m.angular_velocity, m.angular_radius)
                    <= crate::sphere_3d::SLEEP_LINEAR_VELOCITY;
            if m.sleeping {
                m.velocity = [0.; 3];
                m.angular_velocity = [0.; 3];
            }
        }
    }
}
