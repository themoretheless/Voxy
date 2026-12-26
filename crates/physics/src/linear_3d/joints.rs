//! Rigid links constrain translations as a single inertial body. Because the
//! scene joint rotation checks keep a rigidly linked component axis-aligned,
//! a sphere merged into a non-spring link has its angular motion locked;
//! spring links act on the merged bodies' translations before the common
//! sweep, once per tick, and do not constrain free angular motion.
mod assembly;
use super::*;
use assembly::Assembly;

/// Part indices are local to the corresponding slice of [Bodies].
/// For compound parts the anchor is relative to the shared authored origin.
#[derive(Clone, Copy, Debug)]
pub enum Handle {
    Box(usize),
    Sphere(usize),
    Capsule(usize),
}

/// The origin of a stationary or externally driven support is already at
/// its pose for the end of the tick. Velocity is used for damping and release.
#[derive(Clone, Copy, Debug)]
pub enum Target {
    Body(Handle),
    Support { center: V, velocity: V },
}

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub rest_length: f64,
    pub stiffness: f64,
    pub damping: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub source: Handle,
    pub target: Target,
    /// Target anchor minus source anchor in world-space length units.
    pub offset: V,
    /// If absent the two anchors must coincide.
    pub spring: Option<Spring>,
}

/// Advance linear contact and sphere-angular dynamics with attached bodies on
/// one time line. A rigid component moves with its total mass, or follows its
/// prescribed support, and its spheres are rotation-locked. An impossible
/// prescribed path or assembly is rejected before publication.
///
/// # Errors
/// As for [super::step]. At most 256 links are allowed. Rejects invalid
/// handles, spring parameters, inconsistent attachments or blocked assembly.
pub fn step_with_links(
    bodies: Bodies<'_>,
    fixed: Statics<'_>,
    gravity: V,
    dt: f64,
    iterations: usize,
    links: &[Link],
) -> Result<(), Error> {
    if links.is_empty() {
        return super::step(bodies, fixed, gravity, dt, iterations);
    }
    if links.len() > 256 {
        return Err(Error::InvalidStep);
    }
    let mut world = World::build(&bodies, fixed)?;
    world.prepare(gravity, dt, iterations)?;
    let resolved = links
        .iter()
        .map(|link| link.resolve(&world, &bodies))
        .collect::<Result<Vec<_>, _>>()?;
    let mut assembly = Assembly::build(&world, &resolved, dt)?;
    assembly.attach(&mut world)?;
    for link in &resolved {
        if let Some(spring) = link.spring {
            assembly.apply_spring(&mut world, link, spring, dt)?;
        }
    }
    world.integrate(dt, iterations, gravity)?;
    assembly.finish(&mut world);
    world.publish(bodies)
}

#[derive(Clone, Copy)]
struct Resolved {
    a: usize,
    b: usize, // Zero is the externally driven support.
    delta: V,
    support_velocity: V,
    spring: Option<Spring>,
}

impl Link {
    fn resolve(self, world: &World<'_>, bodies: &Bodies<'_>) -> Result<Resolved, Error> {
        let owner = |handle| {
            let i = match handle {
                Handle::Box(i) if i < bodies.boxes.len() => i,
                Handle::Sphere(i) if i < bodies.spheres.len() => bodies.boxes.len() + i,
                Handle::Capsule(i) if i < bodies.capsules.len() => {
                    bodies.boxes.len() + bodies.spheres.len() + i
                }
                _ => return Err(Error::InvalidLink),
            };
            Ok(world.parts[i].owner)
        };
        let a = owner(self.source)?;
        let (b, delta, support_velocity) = match self.target {
            Target::Body(id) => (owner(id)?, self.offset, [0.; 3]),
            Target::Support { center, velocity } => (0, add(center, self.offset), velocity),
        };
        if a == b
            || !finite3(delta)
            || !finite3(support_velocity)
            || self.spring.is_some_and(|k| {
                !(k.stiffness.is_finite()
                    && k.stiffness > 0.
                    && k.damping.is_finite()
                    && k.damping >= 0.
                    && k.rest_length.is_finite()
                    && k.rest_length >= 0.)
            })
        {
            return Err(Error::InvalidLink);
        }
        Ok(Resolved {
            a,
            b,
            delta,
            support_velocity,
            spring: self.spring,
        })
    }
}

#[derive(Clone, Copy)]
struct Pin {
    end: V,
    velocity: V,
}

impl Assembly {
    fn predicted(&self, world: &World<'_>, i: usize, dt: f64) -> (V, V) {
        let root = self.root[i];
        let body = world.motions[root];
        let (center, velocity) = self.pins[root].map_or_else(
            || {
                let center = std::array::from_fn(|k| body.velocity[k].mul_add(dt, body.center[k]));
                (center, body.velocity)
            },
            |support| (support.end, support.velocity),
        );
        (add(center, self.offset[i]), velocity)
    }

    fn apply_spring(
        &self,
        world: &mut World<'_>,
        link: &Resolved,
        spring: Spring,
        dt: f64,
    ) -> Result<(), Error> {
        let (a, b) = (self.root[link.a], self.root[link.b]);
        let (ia, ib) = (world.motions[a].inv_mass, world.motions[b].inv_mass);
        if a == b || ia + ib == 0. {
            return Ok(());
        }
        let (x, v) = self.predicted(world, link.a, dt);
        let (y, w) = if b == 0 {
            ([0.; 3], link.support_velocity)
        } else {
            self.predicted(world, link.b, dt)
        };
        let d = sub(sub(x, y), link.delta);
        let length = norm(d);
        let axis = if length > 0. {
            scale(d, length.recip())
        } else {
            [0., 1., 0.]
        };
        let (k, c) = (spring.stiffness, spring.damping);
        // Implicit Hooke force at the predicted free endpoint. Integrating
        // the resulting velocity through CCD includes the positional term.
        let impulse = -dt * (k * (length - spring.rest_length) + c * dot(sub(v, w), axis))
            / (1. + dt * (ia + ib) * (c + dt * k));
        if !impulse.is_finite() {
            return Err(Error::Overflow);
        }
        for (i, mass) in [(a, ia), (b, -ib)] {
            if mass != 0. {
                let body = &mut world.motions[i];
                body.velocity = add(body.velocity, scale(axis, impulse * mass));
                if !finite3(body.velocity) {
                    return Err(Error::Overflow);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
