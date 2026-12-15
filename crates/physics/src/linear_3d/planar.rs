//! A planar body has two active axes. Its rendering layer never contributes
//! to collision detection, positional correction or velocity.
use super::*;
use crate::rigid_2d::{Body2D, MAX_BODIES_2D, Rigid2dError, StaticBox2D};

fn xy(p: [f64; 2]) -> V {
    [p[0], p[1], 0.]
}

fn map_error(error: Error) -> Rigid2dError {
    match error {
        Error::ContactLimit | Error::ImpactLimit => Rigid2dError::Capacity,
        Error::InvalidBody | Error::Overflow | Error::BlockedLink | Error::InvalidLink => {
            Rigid2dError::InvalidBody
        }
        Error::InvalidStep => Rigid2dError::InvalidConfig,
    }
}

pub(crate) fn step_planar(
    bodies: &mut [Body2D],
    statics: &[StaticBox2D],
    gravity: [f64; 2],
    dt: f64,
    iterations: usize,
    continuous: bool,
) -> Result<(), Rigid2dError> {
    if bodies.len() > MAX_BODIES_2D
        || statics.len() > MAX_BODIES_2D
        || bodies.iter().any(|b| !b.valid())
        || statics.iter().any(|b| !b.valid())
    {
        return Err(Rigid2dError::InvalidConfig);
    }
    let mut world = World {
        motions: Vec::with_capacity(bodies.len() + 1),
        parts: Vec::with_capacity(bodies.len() + statics.len()),
        dynamic: bodies.len(),
        triangles: &[],
    };
    world.motions.push(Motion::default());
    for b in bodies.iter() {
        let owner = world
            .motion(xy(b.center), xy(b.velocity), b.mass, b.sleeping)
            .map_err(map_error)?;
        world.parts.push(Part {
            owner,
            offset: [0.; 3],
            shape: Shape::block(xy(b.half_extents)),
            rebound: b.restitution,
            friction: b.friction,
        });
    }
    for b in statics {
        world.parts.push(Part {
            owner: 0,
            offset: xy(b.center),
            shape: Shape::block(xy(b.half_extents)),
            rebound: b.restitution,
            friction: b.friction,
        });
    }
    world
        .run(xy(gravity), dt, iterations, continuous)
        .map_err(map_error)?;
    if world.motions.iter().any(|m| {
        !finite3(m.center) || !finite3(m.velocity) || m.center[2] != 0. || m.velocity[2] != 0.
    }) {
        return Err(Rigid2dError::InvalidBody);
    }
    for (b, m) in bodies.iter_mut().zip(&world.motions[1..]) {
        b.center = [m.center[0], m.center[1]];
        b.velocity = [m.velocity[0], m.velocity[1]];
        b.sleeping = m.sleeping;
    }
    Ok(())
}
