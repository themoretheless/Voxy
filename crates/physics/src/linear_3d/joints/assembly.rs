//! Assemble the rigid components first. Corrections to a mismatched
//! initial pose must have a clear path, including against other components.
use super::{Pin, Resolved};
use crate::{
    linear_3d::{Error, Motion, V, World, broad_phase::Candidates},
    math::{add, dot, finite3, scale, sub},
};

pub(super) struct Assembly {
    pub(super) root: Vec<usize>,
    pub(super) offset: Vec<V>,
    pub(super) pins: Vec<Option<Pin>>,
    bodies: Vec<Motion>,
}

fn consistent(a: V, b: V) -> bool {
    finite3(a)
        && finite3(b)
        && (0..3).all(|k| {
            (a[k] - b[k]).abs() <= 256. * f64::EPSILON * a[k].abs().max(b[k].abs()).max(1.)
        })
}

impl Assembly {
    pub(super) fn build(world: &World<'_>, links: &[Resolved], dt: f64) -> Result<Self, Error> {
        let n = world.motions.len();
        let mut graph = vec![Vec::new(); n];
        let mut supports = vec![None; n];
        for link in links.iter().filter(|l| l.spring.is_none()) {
            let Resolved {
                a,
                b,
                delta,
                support_velocity,
                ..
            } = *link;
            if b == 0 {
                let pin = Pin {
                    end: delta,
                    velocity: support_velocity,
                };
                check_pin(&mut supports[a], pin)?;
            } else {
                graph[a].push((b, scale(delta, -1.)));
                graph[b].push((a, delta));
            }
        }
        let mut constraints = Self {
            root: vec![0; n],
            offset: vec![[0.; 3]; n],
            pins: vec![None; n],
            bodies: world.motions.clone(),
        };
        let mut group = Vec::new();
        for i in 1..n {
            if constraints.root[i] != 0 {
                continue;
            }
            constraints.root[i] = i;
            if graph[i].is_empty() && supports[i].is_none() {
                continue;
            }
            group.clear();
            group.push(i);
            let mut index = 0;
            while index < group.len() {
                let j = group[index];
                for &(other, shift) in &graph[j] {
                    let offset = add(constraints.offset[j], shift);
                    if !finite3(offset) {
                        return Err(Error::Overflow);
                    }
                    if constraints.root[other] == 0 {
                        constraints.root[other] = i;
                        constraints.offset[other] = offset;
                        group.push(other);
                    } else if !consistent(constraints.offset[other], offset) {
                        return Err(Error::InvalidLink);
                    }
                }
                index += 1;
            }
            constraints.combine(world, &group, &supports, dt)?;
        }
        Ok(constraints)
    }

    fn combine(
        &mut self,
        world: &World<'_>,
        members: &[usize],
        supports: &[Option<Pin>],
        dt: f64,
    ) -> Result<(), Error> {
        let first = members[0];
        let mut origin = world.motions[first].center;
        let mut mass = 0.;
        let mut momentum = [0.; 3];
        let mut weighted = [0.; 3];
        let mut sleeping = true;
        for &i in members {
            let m = world.motions[i];
            let center = sub(m.center, self.offset[i]);
            if let Some(support) = supports[i] {
                let pin = Pin {
                    end: sub(support.end, self.offset[i]),
                    velocity: support.velocity,
                };
                if self.pins[first].is_none() {
                    origin = center;
                } else if !consistent(center, origin) {
                    return Err(Error::InvalidLink);
                }
                check_pin(&mut self.pins[first], pin)?;
            }
            let w = m.inv_mass.recip();
            mass += w;
            momentum = add(momentum, scale(m.velocity, w));
            weighted = add(weighted, scale(sub(center, world.motions[first].center), w));
            sleeping &= m.sleeping;
            self.bodies[i] = Motion::default();
        }
        let body = if let Some(pin) = self.pins[first] {
            Motion {
                center: origin,
                velocity: sub(pin.end, origin).map(|v| v / dt),
                inv_mass: 0.,
                sleeping: false,
                ..Motion::default()
            }
        } else {
            let inv_mass = mass.recip();
            if !(inv_mass.is_finite() && inv_mass > 0.) {
                return Err(Error::Overflow);
            }
            Motion {
                center: add(origin, scale(weighted, inv_mass)),
                velocity: scale(momentum, inv_mass),
                inv_mass,
                sleeping,
                ..Motion::default()
            }
        };
        if !finite3(body.center) || !finite3(body.velocity) {
            return Err(Error::Overflow);
        }
        self.bodies[first] = body;
        Ok(())
    }

    pub(super) fn attach(&mut self, world: &mut World<'_>) -> Result<(), Error> {
        // The displacement field is a unit-time sweep, separate from the
        // physical velocity. It cannot contribute a spurious impact impulse.
        let mut align = false;
        for (i, m) in world.motions.iter_mut().enumerate().skip(1) {
            let goal = add(self.bodies[self.root[i]].center, self.offset[i]);
            m.velocity = sub(goal, m.center);
            align |= m.velocity != [0.; 3];
        }
        if align {
            self.check_alignment(world)?;
        }
        for p in &mut world.parts[..world.dynamic] {
            p.offset = add(p.offset, self.offset[p.owner]);
            if !finite3(p.offset) {
                return Err(Error::Overflow);
            }
            p.owner = self.root[p.owner];
        }
        world.motions = std::mem::take(&mut self.bodies);
        Ok(())
    }

    fn check_alignment(&self, world: &World<'_>) -> Result<(), Error> {
        let mut candidates = Candidates::default();
        candidates.rebuild(world, 1.)?;
        for pair in candidates.pairs {
            let a = world.parts[pair.0].owner;
            let b = world.parts.get(pair.1).map_or(0, |p| p.owner);
            if self.root[a] == self.root[b] {
                continue;
            }
            let v = sub(world.motions[a].velocity, world.motions[b].velocity);
            if v == [0.; 3] {
                continue;
            }
            let tolerance = world.tolerance(pair);
            let gap = world.gap(pair);
            if !gap.distance.is_finite() || !finite3(gap.normal) {
                return Err(Error::Overflow);
            }
            let blocked = if gap.distance <= tolerance {
                dot(v, gap.normal) < -tolerance
            } else {
                world
                    .impact(pair, 1.)
                    .is_some_and(|hit| dot(v, hit.normal) * (1. - hit.time) < -tolerance)
            };
            if blocked {
                return Err(Error::BlockedLink);
            }
        }
        Ok(())
    }

    pub(super) fn finish(&self, world: &mut World<'_>) {
        for (body, pin) in world.motions.iter_mut().zip(&self.pins) {
            if let Some(pin) = pin {
                body.center = pin.end;
                body.velocity = pin.velocity;
                body.sleeping = false;
            }
        }
    }
}

fn check_pin(slot: &mut Option<Pin>, next: Pin) -> Result<(), Error> {
    if !finite3(next.end)
        || !finite3(next.velocity)
        || slot.is_some_and(|old| {
            !consistent(old.end, next.end) || !consistent(old.velocity, next.velocity)
        })
    {
        return Err(Error::InvalidLink);
    }
    *slot = Some(next);
    Ok(())
}
