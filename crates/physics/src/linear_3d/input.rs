//! Convert typed component slices to one motion per owner. Keep the
//! caller's storage untouched through validation and collision resolution.
use super::*;

impl<'a> World<'a> {
    pub(super) fn build(bodies: &Bodies<'_>, fixed: Statics<'a>) -> Result<Self, Error> {
        let dynamic = bodies.boxes.len() + bodies.spheres.len() + bodies.capsules.len();
        let obstacle_count = fixed.boxes.len() + fixed.spheres.len() + fixed.capsules.len();
        if dynamic > MAX_BODIES_3D
            || obstacle_count > 3 * MAX_BODIES_3D
            || fixed.triangles.len() > 16_384
            || bodies.compounds.len() > bodies.boxes.len()
        {
            return Err(Error::InvalidStep);
        }
        if bodies.boxes.iter().any(|b| !b.valid())
            || bodies.spheres.iter().any(|b| !b.valid())
            || bodies.capsules.iter().any(|b| !b.valid())
            || fixed
                .triangles
                .iter()
                .any(|t| !finite3(t.a) || !finite3(t.b) || !finite3(t.c))
        {
            return Err(Error::InvalidBody);
        }
        let mut world = Self {
            motions: Vec::with_capacity(dynamic + 1),
            parts: Vec::with_capacity(dynamic + obstacle_count),
            triangles: fixed.triangles,
            dynamic,
        };
        world.motions.push(Motion::default());
        let mut bindings = vec![None; bodies.boxes.len()];
        for compound in bodies.compounds {
            world.bind(compound, bodies.boxes, &mut bindings)?;
        }
        for (b, binding) in bodies.boxes.iter().zip(bindings) {
            let (owner, offset) = match binding {
                Some(slot) => slot,
                None => (
                    world.motion(b.center, b.velocity, b.mass, b.sleeping)?,
                    [0.; 3],
                ),
            };
            world.parts.push(Part {
                owner,
                offset,
                shape: Shape::block(b.half_extents),
                rebound: b.restitution,
                friction: b.friction,
            });
        }
        for b in bodies.spheres.iter() {
            let owner = world.angular_motion(b)?;
            world.parts.push(Part {
                owner,
                offset: [0.; 3],
                shape: Shape::round(b.radius, 0.),
                rebound: b.restitution,
                friction: b.friction,
            });
        }
        for b in bodies.capsules.iter() {
            let owner = world.motion(b.center, b.velocity, b.mass, b.sleeping)?;
            world.parts.push(Part {
                owner,
                offset: [0.; 3],
                shape: Shape::round(b.radius, b.half_height),
                rebound: b.restitution,
                friction: b.friction,
            });
        }
        world.add_fixed(fixed)?;
        Ok(world)
    }

    pub(super) fn motion(
        &mut self,
        center: V,
        velocity: V,
        mass: f64,
        sleeping: bool,
    ) -> Result<usize, Error> {
        let inv_mass = mass.recip();
        if !inv_mass.is_finite() || inv_mass <= 0. || !finite3(center) {
            return Err(Error::InvalidBody);
        }
        self.motions.push(Motion {
            center,
            velocity,
            angular_velocity: [0.; 3],
            orientation: [0., 0., 0., 1.],
            inv_mass,
            inv_inertia: 0.,
            angular_radius: 0.,
            sleeping,
        });
        Ok(self.motions.len() - 1)
    }

    pub(super) fn angular_motion(&mut self, body: &SphereBody3D) -> Result<usize, Error> {
        let inv_mass = body.mass.recip();
        let inv_inertia = crate::sphere_3d::solid_sphere_inverse_inertia(body.mass, body.radius);
        if !inv_mass.is_finite()
            || inv_mass <= 0.
            || !inv_inertia.is_finite()
            || inv_inertia <= 0.
            || !finite3(body.center)
            || !finite3(body.velocity)
            || !finite3(body.angular_velocity)
            || !crate::sphere_3d::is_unit_orientation(body.orientation)
        {
            return Err(Error::InvalidBody);
        }
        self.motions.push(Motion {
            center: body.center,
            velocity: body.velocity,
            angular_velocity: body.angular_velocity,
            orientation: body.orientation,
            inv_mass,
            inv_inertia,
            angular_radius: body.radius,
            sleeping: body.sleeping,
        });
        Ok(self.motions.len() - 1)
    }

    fn bind(
        &mut self,
        group: &Compound<'_>,
        boxes: &[Body3D],
        bindings: &mut [Option<(usize, V)>],
    ) -> Result<(), Error> {
        if group.parts.is_empty()
            || group.parts.len() != group.offsets.len()
            || group.parts.len() > boxes.len()
        {
            return Err(Error::InvalidBody);
        }
        let first = boxes.get(group.parts[0]).ok_or(Error::InvalidBody)?;
        let owner = self.motions.len();
        let mut sum = [0.; 3];
        let mut mass = 0.;
        for (&i, &offset) in group.parts.iter().zip(group.offsets) {
            let b = boxes.get(i).ok_or(Error::InvalidBody)?;
            if bindings[i].is_some()
                || !finite3(offset)
                || b.velocity != first.velocity
                || b.sleeping != first.sleeping
            {
                return Err(Error::InvalidBody);
            }
            mass += b.mass;
            sum = add(sum, sub(b.center, offset));
            bindings[i] = Some((owner, offset));
        }
        let count = group.parts.len() as f64;
        let center = sum.map(|c| c / count);
        for (&i, &offset) in group.parts.iter().zip(group.offsets) {
            let part = boxes[i].center;
            for axis in 0..3 {
                let scale = center[axis]
                    .abs()
                    .max(offset[axis].abs())
                    .max(part[axis].abs())
                    .max(1.);
                if (center[axis] + offset[axis] - part[axis]).abs()
                    > (count + 4.) * f64::EPSILON * scale
                {
                    return Err(Error::InvalidBody);
                }
            }
        }
        self.motion(center, first.velocity, mass, first.sleeping)?;
        Ok(())
    }

    fn add_fixed(&mut self, fixed: Statics<'_>) -> Result<(), Error> {
        for b in fixed.boxes {
            StaticBox3D::new(b.center, b.half_extents, b.restitution, b.friction)
                .map_err(|_| Error::InvalidBody)?;
            self.parts.push(Part {
                owner: 0,
                offset: b.center,
                shape: Shape::block(b.half_extents),
                rebound: b.restitution,
                friction: b.friction,
            });
        }
        for s in fixed.spheres {
            StaticSphere3D::new(s.center, s.radius, s.restitution, s.friction)
                .map_err(|_| Error::InvalidBody)?;
            self.parts.push(Part {
                owner: 0,
                offset: s.center,
                shape: Shape::round(s.radius, 0.),
                rebound: s.restitution,
                friction: s.friction,
            });
        }
        for c in fixed.capsules {
            StaticCapsule3D::new(c.center, c.radius, c.half_height, c.restitution, c.friction)
                .map_err(|_| Error::InvalidBody)?;
            self.parts.push(Part {
                owner: 0,
                offset: c.center,
                shape: Shape::round(c.radius, c.half_height),
                rebound: c.restitution,
                friction: c.friction,
            });
        }
        Ok(())
    }

    pub(super) fn publish(&self, bodies: Bodies<'_>) -> Result<(), Error> {
        let pose = |p: &Part| {
            let m = self.motions[p.owner];
            (
                add(m.center, p.offset),
                m.velocity,
                m.sleeping,
                m.angular_velocity,
                m.orientation,
            )
        };
        for p in &self.parts[..self.dynamic] {
            let (x, v, _, angular, orientation) = pose(p);
            if !finite3(x)
                || !finite3(v)
                || !finite3(angular)
                || !orientation.iter().all(|value| value.is_finite())
            {
                return Err(Error::Overflow);
            }
        }
        let mut poses = self.parts.iter().map(pose);
        for b in bodies.boxes {
            let (x, v, sleeping, _, _) = poses.next().expect("one pose per box");
            (b.center, b.velocity, b.sleeping) = (x, v, sleeping);
        }
        for b in bodies.spheres {
            let (x, v, sleeping, angular, orientation) = poses.next().expect("one pose per sphere");
            b.center = x;
            b.velocity = v;
            b.sleeping = sleeping;
            b.angular_velocity = angular;
            b.orientation = orientation;
        }
        for b in bodies.capsules {
            let (x, v, sleeping, _, _) = poses.next().expect("one pose per capsule");
            (b.center, b.velocity, b.sleeping) = (x, v, sleeping);
        }
        Ok(())
    }
}
