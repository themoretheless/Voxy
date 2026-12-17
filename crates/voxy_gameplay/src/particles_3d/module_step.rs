//! Per-particle integration for the Unity-style lifetime modules.
//!
//! `ParticleSystem::step` calls [`integrate_particle`] once per live particle.
//! The fixed stage order (documented at length on [`ParticleModule3D`]) is:
//!
//! 1. velocity modules (`VelocityOverLifetime`)
//! 2. `ForceOverLifetime`
//! 3. legacy `ForceField`/`Noise`
//! 4. `ExternalForces` (scene external-force volume sampling)
//! 5. `LimitVelocityOverLifetime`
//! 6. position integration
//! 7. `Collider`
//! 8. `WorldCollision` (scene support geometry segment probes)
//! 9. `Trigger` (volume containment sampling and event log)
//! 10. `ColorBySpeed`/`SizeBySpeed`/`RotationBySpeed`
//! 11. over-lifetime curves: `color_over_lifetime` gradient,
//!     `size_over_lifetime` and `rotation_over_lifetime` multipliers
//! 12. billboard rotation integration and trail sampling
//!
//! The speed-driven modules synchronise the host-visible `color`, `end_color`,
//! `size`, `end_size` and `angular_velocity` fields from spawn-time base
//! values, so the editor/native renderers keep using their existing
//! `age / lifetime` interpolation without new public fields on [`Particle3D`].
//! The over-lifetime curves then rewrite those same host-visible fields from
//! the BySpeed-modulated values: both colour and size endpoints receive the
//! immediately evaluated value, so the host's linear interpolation yields
//! exactly the curve sample. See `curves` for the semantics.

use super::collision_events::CollisionEventStep;
use super::curves::EmitterCurves3D;
use super::external_forces::{ExternalForceVolume, sample_force};
use super::trigger::TriggerStep;
use super::world_collision::WorldCollisionStep;
use super::*;

/// Spawn-time particle values needed by the new modules without extending the
/// public [`Particle3D`] layout.
#[derive(Clone, Copy, Debug)]
pub(super) struct ParticleBase3D {
    pub color: [f32; 4],
    pub end_color: [f32; 4],
    pub size: f32,
    pub end_size: f32,
    pub angular_velocity: f32,
    /// Deterministic per-particle key for `randomized` `ForceOverLifetime`.
    pub random: u32,
}

/// Bounded world-space emitter velocity from the origin delta of one step.
///
/// A missing/zero delta or `dt == 0` yields zero; the result is clamped to
/// [`ParticleModule3D::MAX_INHERITED_SPEED`] so a teleport cannot inject an
/// unbounded inherited velocity.
pub(super) fn emitter_velocity(delta: Vec3, dt: f32) -> Vec3 {
    if dt <= 0.0 || !delta.is_finite() {
        return Vec3::ZERO;
    }
    let velocity = delta / dt;
    if velocity.is_finite() {
        velocity.clamp_length_max(ParticleModule3D::MAX_INHERITED_SPEED)
    } else {
        Vec3::ZERO
    }
}

pub(super) fn mix32(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^ (value >> 16)
}

/// Deterministic unit vector on the sphere for one particle key.
fn random_unit_vector(key: u32) -> Vec3 {
    let first = mix32(key ^ 0x68bc_21eb);
    let second = mix32(key.wrapping_add(0x9e37_79b9) ^ 0x02e5_be93);
    let z = (first >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0;
    let phi = (second >> 8) as f32 / 16_777_216.0 * std::f32::consts::TAU;
    let radius = (1.0 - z * z).max(0.0).sqrt();
    Vec3::new(radius * phi.cos(), z, radius * phi.sin())
}

fn space_vector(space: ParticleModuleSpace3D, world: Mat4, vector: Vec3) -> Vec3 {
    match space {
        ParticleModuleSpace3D::World => vector,
        ParticleModuleSpace3D::Local => world.transform_vector3(vector),
    }
}

fn space_axis(space: ParticleModuleSpace3D, world: Mat4, axis: usize) -> Vec3 {
    let unit = match axis {
        0 => Vec3::X,
        1 => Vec3::Y,
        _ => Vec3::Z,
    };
    match space {
        ParticleModuleSpace3D::World => unit,
        ParticleModuleSpace3D::Local => world.transform_vector3(unit).normalize_or_zero(),
    }
}

fn rotate_around_axis(vector: Vec3, axis: Vec3, angle: f32) -> Vec3 {
    let (sin, cos) = angle.sin_cos();
    vector * cos + axis.cross(vector) * sin + axis * (axis.dot(vector) * (1.0 - cos))
}

fn lerp(low: f32, high: f32, amount: f32) -> f32 {
    low + (high - low) * amount
}

pub(super) fn speed_range_fraction(speed: f32, range: [f32; 2]) -> f32 {
    let [min, max] = range;
    if max > min {
        ((speed - min) / (max - min)).clamp(0.0, 1.0)
    } else if speed >= max {
        1.0
    } else {
        0.0
    }
}

fn apply_velocity_over_lifetime(
    module: &ParticleModule3D,
    world: Mat4,
    position: Vec3,
    velocity: &mut Vec3,
    displacement: &mut Vec3,
    dt: f32,
) {
    let ParticleModule3D::VelocityOverLifetime {
        linear,
        orbital,
        orbital_offset,
        radial,
        speed_modifier,
        space,
    } = *module
    else {
        return;
    };
    let center =
        world.w_axis.truncate() + space_vector(space, world, Vec3::from_array(orbital_offset));
    *velocity += space_vector(space, world, Vec3::from_array(linear)) * dt;
    let offset = position + *displacement - center;
    let distance = offset.length();
    if distance > 1.0e-6 {
        *velocity += offset / distance * (radial * dt);
    }
    let modifier = if dt > 0.0 {
        speed_modifier.max(0.0).powf(dt)
    } else {
        1.0
    };
    *velocity *= modifier;
    let before = position + *displacement - center;
    let mut relative = before;
    for (axis, angular_speed) in orbital.iter().enumerate() {
        let angle = angular_speed * dt;
        if angle == 0.0 || !angle.is_finite() {
            continue;
        }
        let axis_vector = space_axis(space, world, axis);
        if axis_vector.length_squared() <= 1.0e-12 {
            continue;
        }
        relative = rotate_around_axis(relative, axis_vector, angle);
    }
    *displacement += (relative - before) * modifier;
}

fn apply_force_over_lifetime(
    module: &ParticleModule3D,
    world: Mat4,
    random: u32,
    dt: f32,
    velocity: &mut Vec3,
) {
    let ParticleModule3D::ForceOverLifetime {
        force,
        randomized,
        space,
    } = *module
    else {
        return;
    };
    let force_world = space_vector(space, world, Vec3::from_array(force));
    let acceleration = if randomized {
        force_world.length() * random_unit_vector(random)
    } else {
        force_world
    };
    *velocity += acceleration * dt;
}

fn apply_limit_velocity(module: &ParticleModule3D, dt: f32, velocity: &mut Vec3) {
    let ParticleModule3D::LimitVelocityOverLifetime {
        limit,
        dampen,
        drag,
    } = *module
    else {
        return;
    };
    if drag > 0.0 {
        *velocity *= (-drag * dt).exp();
    }
    if limit <= 0.0 {
        return;
    }
    let speed = velocity.length();
    if speed > limit && speed.is_finite() {
        let target = limit + (speed - limit) * (1.0 - dampen);
        *velocity *= target / speed;
    }
}

/// Integrates one live particle through a simulation step.
#[expect(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "ordered velocity, force, collider, speed, curve and rotation stages stay in one deterministic step"
)]
pub(super) fn integrate_particle(
    particle: &mut Particle3D,
    modules: &[ParticleModule3D],
    world: Mat4,
    inverse: Mat4,
    gravity: f32,
    curves: EmitterCurves3D<'_>,
    base: ParticleBase3D,
    dt: f32,
    world_step: Option<&mut WorldCollisionStep<'_>>,
    trigger_step: Option<&mut TriggerStep<'_>>,
    mut collision_step: Option<&mut CollisionEventStep<'_>>,
    external_forces: &[ExternalForceVolume],
) {
    particle.age += dt;
    let damping = (-particle.damping * dt).exp();
    let gravity = [0.0, gravity, 0.0];
    let mut stepped_velocity = particle.velocity;
    for axis in 0..3 {
        stepped_velocity[axis] = particle.velocity[axis] * damping + gravity[axis] * dt;
    }
    let mut velocity = Vec3::from_array(stepped_velocity);
    let mut position = Vec3::from_array(particle.position);
    let mut displacement = Vec3::ZERO;
    let modules_active = !modules.is_empty() && inverse.is_finite();
    if modules_active {
        for module in modules {
            apply_velocity_over_lifetime(
                module,
                world,
                position,
                &mut velocity,
                &mut displacement,
                dt,
            );
        }
        for module in modules {
            apply_force_over_lifetime(module, world, base.random, dt, &mut velocity);
        }
        // Legacy force fields and noise keep their authored relative order.
        for module in modules {
            match module {
                ParticleModule3D::ForceField {
                    shape,
                    offset,
                    strength_inside,
                    strength_outside,
                    falloff_start,
                    falloff_end,
                    directed,
                    vortex,
                    repulsive,
                    fixed,
                    energy_conservation,
                } => {
                    let local = inverse.transform_point3(position) - Vec3::from_array(*offset);
                    let (distance, radial, axis, tangent) = field_basis(shape, local);
                    let span = (falloff_end - falloff_start).max(f32::EPSILON);
                    let blend = ((distance - falloff_start) / span).clamp(0.0, 1.0);
                    let strength = strength_inside + (strength_outside - strength_inside) * blend;
                    let local_force = axis * *directed + tangent * *vortex + radial * *repulsive;
                    let magnitude = local_force.length();
                    let world_force = if magnitude > 0.0 {
                        let direction = world.transform_vector3(local_force);
                        if direction.length_squared() > 1.0e-12 {
                            direction.normalize() * (strength * magnitude)
                        } else {
                            Vec3::ZERO
                        }
                    } else {
                        Vec3::ZERO
                    };
                    let total = world_force + Vec3::from_array(*fixed) * strength;
                    velocity += total * (*energy_conservation * dt);
                    displacement += total * ((1.0 - energy_conservation) * dt);
                }
                ParticleModule3D::Noise {
                    strength,
                    frequency,
                    scroll,
                    seed,
                    octaves,
                } => {
                    if *strength == 0.0 {
                        continue;
                    }
                    let local = inverse.transform_point3(position);
                    let field = particle_noise_sample(local, *frequency, *scroll, *seed, *octaves);
                    let magnitude = field.length().min(1.0);
                    if magnitude > 0.0 {
                        let world_force = world.transform_vector3(field);
                        velocity += world_force.normalize_or_zero() * (magnitude * *strength * dt);
                    }
                }
                _ => {}
            }
        }
        // Scene external-force volumes: sampled at the same pre-integration
        // position as ForceField/Noise, after the legacy force stages and
        // before LimitVelocityOverLifetime. Containing volumes are summed in
        // scene slot order once per module; a module-free emitter never
        // reaches this loop.
        if !external_forces.is_empty() {
            for module in modules {
                if let ParticleModule3D::ExternalForces { multiplier } = *module {
                    velocity += sample_force(external_forces, position) * (multiplier * dt);
                }
            }
        }
        for module in modules {
            apply_limit_velocity(module, dt, &mut velocity);
        }
        // Bound the integrated speed so compounded speed modifiers (and any
        // extreme legacy field force) cannot grow without limit.
        velocity = if velocity.is_finite() {
            velocity.clamp_length_max(ParticleModule3D::MAX_PARTICLE_SPEED)
        } else {
            Vec3::ZERO
        };
    }
    let mut previous = position;
    position += velocity * dt + displacement;
    let mut alive = true;
    if modules_active {
        for module in modules {
            let ParticleModule3D::Collider {
                shape,
                offset,
                hollow,
                kill,
                restitution,
                friction,
            } = module
            else {
                continue;
            };
            let (contact, killed) = resolve_collider(
                shape,
                *offset,
                *hollow,
                *kill,
                *restitution,
                *friction,
                world,
                inverse,
                previous,
                &mut position,
                &mut velocity,
            );
            if contact {
                previous = position;
            }
            if killed {
                alive = false;
                break;
            }
        }
        if alive {
            if let Some(world_step) = world_step {
                for (module_index, module) in modules.iter().enumerate() {
                    if !matches!(module, ParticleModule3D::WorldCollision { .. }) {
                        continue;
                    }
                    let effect = world_collision::apply(
                        world_step,
                        module,
                        previous,
                        &mut position,
                        &mut velocity,
                    );
                    if !effect.contact {
                        continue;
                    }
                    previous = position;
                    let mut killed = effect.killed;
                    if effect.killed {
                        alive = false;
                    } else if effect.lifetime_loss > 0.0 {
                        particle.lifetime = (particle.lifetime - effect.lifetime_loss).max(0.0);
                        if particle.age >= particle.lifetime {
                            alive = false;
                            killed = true;
                        }
                    }
                    if let Some(collision_step) = collision_step.as_deref_mut() {
                        collision_events::record(
                            collision_step,
                            module_index as u32,
                            &effect,
                            killed,
                        );
                    }
                    if !alive {
                        break;
                    }
                }
            }
            if alive && let Some(trigger_step) = trigger_step {
                alive = !trigger::apply(trigger_step, modules, inverse, position, velocity);
            }
        }
        if !alive {
            particle.age = particle.lifetime;
        }
    }

    // Speed-driven modules read the post-velocity/post-collider speed and
    // rewrite the host-visible fields from their spawn-time base values.
    let speed = velocity.length();
    let mut color = base.color;
    let mut end_color = base.end_color;
    let mut size = base.size;
    let mut end_size = base.end_size;
    let mut angular_velocity = base.angular_velocity;
    if modules_active {
        for module in modules {
            match *module {
                ParticleModule3D::ColorBySpeed {
                    speed_range,
                    tint_min,
                    tint_max,
                } => {
                    let amount = speed_range_fraction(speed, speed_range);
                    for channel in 0..4 {
                        let tint = lerp(tint_min[channel], tint_max[channel], amount);
                        color[channel] *= tint;
                        end_color[channel] *= tint;
                    }
                }
                ParticleModule3D::SizeBySpeed { speed_range, scale } => {
                    let factor = lerp(scale[0], scale[1], speed_range_fraction(speed, speed_range));
                    size *= factor;
                    end_size *= factor;
                }
                ParticleModule3D::RotationBySpeed {
                    speed_range,
                    angular_velocity: rate,
                } => {
                    angular_velocity +=
                        lerp(rate[0], rate[1], speed_range_fraction(speed, speed_range));
                }
                _ => {}
            }
        }
    }
    // Over-lifetime curves compose after the BySpeed stage: the gradient
    // multiplies the (tinted) spawn colour, the size curve multiplies the
    // (scaled) spawn size and the rotation curve multiplies the effective
    // angular velocity. Each rewrite makes both host endpoints equal so the
    // host's linear interpolation renders exactly the sampled value.
    curves.apply(
        particle.age,
        particle.lifetime,
        &mut color,
        &mut end_color,
        &mut size,
        &mut end_size,
        &mut angular_velocity,
    );
    particle.color = color;
    particle.end_color = end_color;
    particle.size = size;
    particle.end_size = end_size;
    particle.angular_velocity = angular_velocity;
    particle.position = position.to_array();
    particle.velocity = velocity.to_array();
    let next_rotation = particle.rotation + angular_velocity * dt;
    particle.rotation = if next_rotation.is_finite() {
        wrap_billboard_rotation(next_rotation)
    } else {
        0.0
    };
}
