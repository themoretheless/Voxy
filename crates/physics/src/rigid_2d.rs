//! Bounded axis-aligned 2D rigid boxes with gravity, restitution and Coulomb friction.
//!
//! This is a discrete iterative solver, not a continuous 2D world: callers bound
//! `dt`, substep when travel is large, and keep bodies axis-aligned. Rotation,
//! polygons and sleeping are intentionally outside this module.
use std::fmt;

pub const MAX_BODIES_2D: usize = 4096;
const POSITION_PERCENT: f64 = 0.8;
const POSITION_SLOP: f64 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rigid2dError {
    InvalidBody,
    InvalidConfig,
    Capacity,
}

impl fmt::Display for Rigid2dError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "2D rigid-body error: {self:?}")
    }
}
impl std::error::Error for Rigid2dError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body2D {
    pub center: [f64; 2],
    pub velocity: [f64; 2],
    pub half_extents: [f64; 2],
    /// Positive finite mass; inverse mass is derived by the solver.
    pub mass: f64,
    pub restitution: f64,
    pub friction: f64,
}

impl Body2D {
    /// # Errors
    /// Rejects nonfinite/empty geometry, nonpositive mass and out-of-range materials.
    pub fn new(
        center: [f64; 2],
        half_extents: [f64; 2],
        mass: f64,
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Rigid2dError> {
        let body = Self {
            center,
            velocity: [0.0; 2],
            half_extents,
            mass,
            restitution,
            friction,
        };
        if body.valid() {
            Ok(body)
        } else {
            Err(Rigid2dError::InvalidBody)
        }
    }

    #[must_use]
    pub fn valid(&self) -> bool {
        self.center.iter().all(|value| value.is_finite())
            && self.velocity.iter().all(|value| value.is_finite())
            && self
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && self.mass.is_finite()
            && self.mass > 0.0
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }

    #[must_use]
    pub fn aabb(&self) -> Aabb2 {
        Aabb2 {
            center: self.center,
            half_extents: self.half_extents,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticBox2D {
    pub center: [f64; 2],
    pub half_extents: [f64; 2],
    pub restitution: f64,
    pub friction: f64,
}

impl StaticBox2D {
    /// # Errors
    /// Rejects nonfinite/empty geometry and out-of-range materials.
    pub fn new(
        center: [f64; 2],
        half_extents: [f64; 2],
        restitution: f64,
        friction: f64,
    ) -> Result<Self, Rigid2dError> {
        let value = Self {
            center,
            half_extents,
            restitution,
            friction,
        };
        if value.valid() {
            Ok(value)
        } else {
            Err(Rigid2dError::InvalidBody)
        }
    }

    #[must_use]
    pub fn valid(&self) -> bool {
        self.center.iter().all(|value| value.is_finite())
            && self
                .half_extents
                .iter()
                .all(|value| value.is_finite() && *value > 0.0)
            && self.restitution.is_finite()
            && (0.0..=1.0).contains(&self.restitution)
            && self.friction.is_finite()
            && self.friction >= 0.0
    }

    #[must_use]
    pub fn aabb(&self) -> Aabb2 {
        Aabb2 {
            center: self.center,
            half_extents: self.half_extents,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb2 {
    pub center: [f64; 2],
    pub half_extents: [f64; 2],
}

/// Advances all bodies by one discrete step against static boxes and each other.
/// Static boxes are immovable. `iterations` resolves the same contacts repeatedly;
/// positional correction uses the standard percentage/slop pair.
/// # Errors
/// Rejects invalid bodies, statics, gravity, timestep, iteration count or capacity.
pub fn step_bodies_2d(
    bodies: &mut [Body2D],
    statics: &[StaticBox2D],
    gravity: [f64; 2],
    dt: f64,
    iterations: usize,
) -> Result<(), Rigid2dError> {
    if bodies.len() > MAX_BODIES_2D
        || !gravity.iter().all(|value| value.is_finite())
        || !dt.is_finite()
        || dt <= 0.0
        || dt > 1.0
        || !(1..=64).contains(&iterations)
        || bodies.iter().any(|body| !body.valid())
        || statics.iter().any(|value| !value.valid())
    {
        return Err(Rigid2dError::InvalidConfig);
    }
    for body in bodies.iter_mut() {
        body.velocity[0] += gravity[0] * dt;
        body.velocity[1] += gravity[1] * dt;
        body.center[0] += body.velocity[0] * dt;
        body.center[1] += body.velocity[1] * dt;
    }
    for _ in 0..iterations {
        for body in bodies.iter_mut() {
            for floor in statics {
                resolve(
                    body,
                    [0.0; 2],
                    0.0,
                    floor.aabb(),
                    floor.restitution,
                    floor.friction,
                );
            }
        }
        for left in 0..bodies.len() {
            for right in left + 1..bodies.len() {
                let (head, tail) = bodies.split_at_mut(right);
                resolve_pair(&mut head[left], &mut tail[0]);
            }
        }
    }
    Ok(())
}

fn resolve(
    body: &mut Body2D,
    other_velocity: [f64; 2],
    inv_other: f64,
    other: Aabb2,
    restitution: f64,
    friction: f64,
) {
    let Some((normal, depth)) = contact(body.aabb(), other) else {
        return;
    };
    let inv_body = 1.0 / body.mass;
    let inv_sum = inv_body + inv_other;
    if inv_sum <= 0.0 {
        return;
    }
    let correction = (depth - POSITION_SLOP).max(0.0) * POSITION_PERCENT / inv_sum;
    body.center[0] += normal[0] * correction * inv_body;
    body.center[1] += normal[1] * correction * inv_body;
    let relative = [
        body.velocity[0] - other_velocity[0],
        body.velocity[1] - other_velocity[1],
    ];
    let normal_speed = relative[0] * normal[0] + relative[1] * normal[1];
    if normal_speed >= 0.0 {
        return;
    }
    let normal_impulse = -(1.0 + restitution.clamp(0.0, 1.0)) * normal_speed / inv_sum;
    body.velocity[0] += normal[0] * normal_impulse * inv_body;
    body.velocity[1] += normal[1] * normal_impulse * inv_body;
    let tangent = [-normal[1], normal[0]];
    let tangent_speed = relative[0] * tangent[0] + relative[1] * tangent[1];
    let tangent_impulse = (-tangent_speed / inv_sum).clamp(
        -friction.max(0.0) * normal_impulse,
        friction.max(0.0) * normal_impulse,
    );
    body.velocity[0] += tangent[0] * tangent_impulse * inv_body;
    body.velocity[1] += tangent[1] * tangent_impulse * inv_body;
}

fn resolve_pair(a: &mut Body2D, b: &mut Body2D) {
    let Some((normal, depth)) = contact(a.aabb(), b.aabb()) else {
        return;
    };
    let inv_a = 1.0 / a.mass;
    let inv_b = 1.0 / b.mass;
    let inv_sum = inv_a + inv_b;
    if inv_sum <= 0.0 {
        return;
    }
    let correction = (depth - POSITION_SLOP).max(0.0) * POSITION_PERCENT / inv_sum;
    a.center[0] += normal[0] * correction * inv_a;
    a.center[1] += normal[1] * correction * inv_a;
    b.center[0] -= normal[0] * correction * inv_b;
    b.center[1] -= normal[1] * correction * inv_b;
    let relative = [a.velocity[0] - b.velocity[0], a.velocity[1] - b.velocity[1]];
    let normal_speed = relative[0] * normal[0] + relative[1] * normal[1];
    if normal_speed >= 0.0 {
        return;
    }
    let restitution = a.restitution.max(b.restitution);
    let normal_impulse = -(1.0 + restitution) * normal_speed / inv_sum;
    a.velocity[0] += normal[0] * normal_impulse * inv_a;
    a.velocity[1] += normal[1] * normal_impulse * inv_a;
    b.velocity[0] -= normal[0] * normal_impulse * inv_b;
    b.velocity[1] -= normal[1] * normal_impulse * inv_b;
    let tangent = [-normal[1], normal[0]];
    let tangent_speed = relative[0] * tangent[0] + relative[1] * tangent[1];
    let friction = a.friction.max(b.friction);
    let tangent_impulse =
        (-tangent_speed / inv_sum).clamp(-friction * normal_impulse, friction * normal_impulse);
    a.velocity[0] += tangent[0] * tangent_impulse * inv_a;
    a.velocity[1] += tangent[1] * tangent_impulse * inv_a;
    b.velocity[0] -= tangent[0] * tangent_impulse * inv_b;
    b.velocity[1] -= tangent[1] * tangent_impulse * inv_b;
}

fn contact(body: Aabb2, other: Aabb2) -> Option<([f64; 2], f64)> {
    let dx =
        (body.center[0] - other.center[0]).abs() - (body.half_extents[0] + other.half_extents[0]);
    let dy =
        (body.center[1] - other.center[1]).abs() - (body.half_extents[1] + other.half_extents[1]);
    if dx >= 0.0 || dy >= 0.0 {
        return None;
    }
    if dx > dy {
        let sign = if body.center[0] >= other.center[0] {
            1.0
        } else {
            -1.0
        };
        Some(([sign, 0.0], -dx))
    } else {
        let sign = if body.center[1] >= other.center[1] {
            1.0
        } else {
            -1.0
        };
        Some(([0.0, sign], -dy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor() -> StaticBox2D {
        StaticBox2D::new([0.0, -0.5], [10.0, 0.5], 0.0, 0.8).unwrap()
    }

    #[test]
    fn falling_box_lands_and_rests_on_the_floor() {
        let mut bodies = [Body2D::new([0.0, 4.0], [0.5, 0.5], 1.0, 0.0, 0.6).unwrap()];
        for _ in 0..180 {
            step_bodies_2d(&mut bodies, &[floor()], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        }
        assert!((bodies[0].center[1] - 0.5).abs() < 0.01);
        assert!(bodies[0].velocity[1].abs() < 0.05);
    }

    #[test]
    fn friction_slows_a_sliding_box() {
        let mut bodies = [Body2D::new([0.0, 0.5], [0.5, 0.5], 1.0, 0.0, 0.7).unwrap()];
        bodies[0].velocity[0] = 5.0;
        let before = bodies[0].velocity[0];
        for _ in 0..30 {
            step_bodies_2d(&mut bodies, &[floor()], [0.0, -9.81], 1.0 / 60.0, 8).unwrap();
        }
        assert!(bodies[0].velocity[0] < before);
        assert!(bodies[0].velocity[0] > 0.0);
    }

    #[test]
    fn stacked_boxes_stay_separated() {
        let mut bodies = [
            Body2D::new([0.0, 0.5], [0.5, 0.5], 1.0, 0.0, 0.6).unwrap(),
            Body2D::new([0.0, 2.5], [0.5, 0.5], 1.0, 0.0, 0.6).unwrap(),
        ];
        for _ in 0..240 {
            step_bodies_2d(&mut bodies, &[floor()], [0.0, -9.81], 1.0 / 60.0, 12).unwrap();
        }
        assert!((bodies[0].center[1] - 0.5).abs() < 0.02);
        assert!((bodies[1].center[1] - 1.5).abs() < 0.05);
        assert!(bodies[1].center[1] > bodies[0].center[1] + 0.9);
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        assert!(Body2D::new([0.0; 2], [0.0, 1.0], 1.0, 0.0, 0.0).is_err());
        assert!(Body2D::new([0.0; 2], [1.0; 2], -1.0, 0.0, 0.0).is_err());
        assert!(StaticBox2D::new([0.0; 2], [1.0; 2], 1.5, 0.0).is_err());
        let mut bodies = [Body2D::new([0.0; 2], [1.0; 2], 1.0, 0.0, 0.0).unwrap()];
        assert_eq!(
            step_bodies_2d(&mut bodies, &[], [0.0, -1.0], 0.0, 1),
            Err(Rigid2dError::InvalidConfig)
        );
        assert_eq!(
            step_bodies_2d(&mut bodies, &[], [0.0, -1.0], 1.0 / 60.0, 0),
            Err(Rigid2dError::InvalidConfig)
        );
    }
}
