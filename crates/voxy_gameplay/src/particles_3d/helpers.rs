//! Particle noise, sub-emitter validation and collision geometry helpers.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum SubEmitterEvent {
    Birth,
    Death,
}

/// Active emitters must have unique names and every sub-emitter / `Trigger`
/// emit target must name one of them. Called whenever the active emitter set
/// changes.
pub(super) fn validate_particle_emitter_links<'a>(
    emitters: impl IntoIterator<Item = &'a ParticleEmitter3D>,
) -> Result<(), GameplayError> {
    let emitters: Vec<&ParticleEmitter3D> = emitters.into_iter().collect();
    let mut names = std::collections::BTreeSet::new();
    for emitter in &emitters {
        if let Some(name) = emitter.name.as_deref()
            && !names.insert(name)
        {
            return Err("duplicate particle emitter name".into());
        }
    }
    for emitter in &emitters {
        for rule in &emitter.sub_emitters {
            if !names.contains(rule.target.as_str()) {
                return Err("missing particle sub-emitter target".into());
            }
        }
        for module in &emitter.modules {
            if let ParticleModule3D::Trigger {
                emit_on_enter,
                emit_on_exit,
                ..
            } = module
            {
                for target in [emit_on_enter, emit_on_exit].into_iter().flatten() {
                    if !names.contains(target.as_str()) {
                        return Err("missing particle trigger emit target".into());
                    }
                }
            }
        }
    }
    Ok(())
}

/// Wraps a billboard angle into `[-PI, PI)` so simulation stays finite.
pub(super) fn wrap_billboard_rotation(angle: f32) -> f32 {
    (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

pub(super) fn noise_hash(seed: u32, x: i32, y: i32, z: i32) -> u32 {
    let mut hash = seed ^ 0x9e37_79b9;
    for word in [x as u32, y as u32, z as u32] {
        hash ^= word.wrapping_mul(0x85eb_ca6b);
        hash = hash.rotate_left(13).wrapping_mul(0xc2b2_ae35);
    }
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x7feb_352d);
    hash ^= hash >> 15;
    hash = hash.wrapping_mul(0x846c_a68b);
    hash ^ (hash >> 16)
}

pub(super) fn noise_lattice(seed: u32, x: i32, y: i32, z: i32) -> f32 {
    (noise_hash(seed, x, y, z) >> 8) as f32 / 16_777_215.0 * 2.0 - 1.0
}

/// One trilinear, smoothstepped value-noise sample in `[-1, 1]`.
pub(super) fn noise_value(seed: u32, point: Vec3) -> f32 {
    if !point.is_finite() {
        return 0.0;
    }
    let cell = point.floor();
    let fraction = point - cell;
    let smooth = fraction * fraction * (3.0 - 2.0 * fraction);
    let x = cell.x as i32;
    let y = cell.y as i32;
    let z = cell.z as i32;
    let x1 = x.wrapping_add(1);
    let y1 = y.wrapping_add(1);
    let z1 = z.wrapping_add(1);
    let lerp = |low: f32, high: f32, amount: f32| low + (high - low) * amount;
    let x00 = lerp(
        noise_lattice(seed, x, y, z),
        noise_lattice(seed, x1, y, z),
        smooth.x,
    );
    let x10 = lerp(
        noise_lattice(seed, x, y1, z),
        noise_lattice(seed, x1, y1, z),
        smooth.x,
    );
    let x01 = lerp(
        noise_lattice(seed, x, y, z1),
        noise_lattice(seed, x1, y, z1),
        smooth.x,
    );
    let x11 = lerp(
        noise_lattice(seed, x, y1, z1),
        noise_lattice(seed, x1, y1, z1),
        smooth.x,
    );
    let y0 = lerp(x00, x10, smooth.y);
    let y1 = lerp(x01, x11, smooth.y);
    lerp(y0, y1, smooth.z)
}

pub(super) fn noise_vector(seed: u32, point: Vec3) -> Vec3 {
    Vec3::new(
        noise_value(seed, point),
        noise_value(seed.wrapping_add(1), point),
        noise_value(seed.wrapping_add(2), point),
    )
}

/// Fractal value noise in emitter-local space. The returned vector is finite
/// and has length at most one, so `strength` bounds the acceleration exactly.
pub(super) fn particle_noise_sample(
    local: Vec3,
    frequency: f32,
    scroll: [f32; 3],
    seed: u32,
    octaves: u8,
) -> Vec3 {
    let base = local * frequency + Vec3::from_array(scroll);
    let mut sum = Vec3::ZERO;
    let mut amplitude = 1.0;
    let mut normalization = 0.0;
    let mut octave_frequency = 1.0;
    for octave in 0..octaves {
        sum += noise_vector(
            seed.wrapping_add(u32::from(octave).wrapping_mul(0x9e37_79b9)),
            base * octave_frequency,
        ) * amplitude;
        normalization += amplitude;
        amplitude *= 0.5;
        octave_frequency *= 2.0;
    }
    if normalization <= 0.0 {
        return Vec3::ZERO;
    }
    let value = sum / normalization;
    let length = value.length();
    if !length.is_finite() {
        return Vec3::ZERO;
    }
    if length > 1.0 { value / length } else { value }
}

/// Shape-relative falloff distance plus local basis vectors for a force field.
///
/// Returned vectors are `(distance, radial, central_axis, vortex_tangent)`.
pub(super) fn field_basis(shape: &ParticleFieldShape3D, point: Vec3) -> (f32, Vec3, Vec3, Vec3) {
    let up = Vec3::Y;
    match shape {
        ParticleFieldShape3D::Sphere { radius } => {
            let length = point.length();
            let radial = if length > 1.0e-12 {
                point / length
            } else {
                Vec3::ZERO
            };
            let tangent = up.cross(radial).normalize_or_zero();
            (length / radius, radial, up, tangent)
        }
        ParticleFieldShape3D::Box { half_extents } => {
            let extents = Vec3::from_array(*half_extents);
            let distance = (point.abs() / extents).max_element();
            let radial = point.normalize_or_zero();
            let tangent = up.cross(radial).normalize_or_zero();
            (distance, radial, up, tangent)
        }
        ParticleFieldShape3D::Cylinder {
            radius,
            half_height,
        } => {
            let radial_planar = Vec3::new(point.x, 0.0, point.z);
            let rho = radial_planar.length();
            let radial = if rho > 1.0e-12 {
                radial_planar / rho
            } else {
                Vec3::ZERO
            };
            let distance = (rho / radius).max(point.y.abs() / half_height);
            let tangent = up.cross(radial).normalize_or_zero();
            (distance, radial, up, tangent)
        }
        ParticleFieldShape3D::Torus {
            major_radius,
            minor_radius,
        } => {
            let radial_planar = Vec3::new(point.x, 0.0, point.z);
            let rho = radial_planar.length();
            let radial = if rho > 1.0e-12 {
                radial_planar / rho
            } else {
                Vec3::ZERO
            };
            let circle_direction = if rho > 1.0e-12 { radial } else { Vec3::X };
            let center = circle_direction * *major_radius;
            let offset = point - center;
            let axis = up.cross(circle_direction).normalize_or_zero();
            let tangent = axis.cross(offset).normalize_or_zero();
            (offset.length() / *minor_radius, radial, axis, tangent)
        }
    }
}

pub(super) struct BoundarySample {
    distance: f32,
    outward: Vec3,
    surface: Vec3,
}

/// Whether a local-space point is strictly inside `shape` (the boundary counts
/// as outside, matching the `Collider` module's containment convention).
pub(super) fn shape_contains(shape: &ParticleFieldShape3D, point: Vec3) -> bool {
    boundary_sample(shape, point).distance < 1.0
}

#[expect(
    clippy::too_many_lines,
    reason = "the four shape formulas share one boundary table for consistent collision semantics"
)]
pub(super) fn boundary_sample(shape: &ParticleFieldShape3D, point: Vec3) -> BoundarySample {
    match shape {
        ParticleFieldShape3D::Sphere { radius } => {
            let length = point.length();
            let outward = if length > 1.0e-12 {
                point / length
            } else {
                Vec3::Y
            };
            BoundarySample {
                distance: length / radius,
                outward,
                surface: outward * *radius,
            }
        }
        ParticleFieldShape3D::Box { half_extents } => {
            let extents = Vec3::from_array(*half_extents);
            let ratios = point.abs() / extents;
            let distance = ratios.max_element();
            let clamped = point.clamp(-extents, extents);
            let delta = point - clamped;
            if delta.length_squared() > 1.0e-12 {
                return BoundarySample {
                    distance,
                    outward: delta.normalize(),
                    surface: clamped,
                };
            }
            let axis = if ratios.x >= ratios.y && ratios.x >= ratios.z {
                0
            } else if ratios.y >= ratios.z {
                1
            } else {
                2
            };
            let sign = if point[axis] >= 0.0 { 1.0 } else { -1.0 };
            let mut outward = Vec3::ZERO;
            outward[axis] = sign;
            let mut surface = point;
            surface[axis] = sign * extents[axis];
            BoundarySample {
                distance,
                outward,
                surface,
            }
        }
        ParticleFieldShape3D::Cylinder {
            radius,
            half_height,
        } => {
            let radial_planar = Vec3::new(point.x, 0.0, point.z);
            let rho = radial_planar.length();
            let radial = if rho > 1.0e-12 {
                radial_planar / rho
            } else {
                Vec3::X
            };
            let distance = (rho / radius).max(point.y.abs() / half_height);
            let outside_radial = rho > *radius;
            let outside_vertical = point.y.abs() > *half_height;
            if outside_radial || outside_vertical {
                let clamped_radial = radial * rho.min(*radius);
                let clamped_y = point.y.clamp(-*half_height, *half_height);
                let surface = Vec3::new(clamped_radial.x, clamped_y, clamped_radial.z);
                let delta = point - surface;
                let outward = if delta.length_squared() > 1.0e-12 {
                    delta.normalize()
                } else if outside_radial {
                    radial
                } else if point.y >= 0.0 {
                    Vec3::Y
                } else {
                    -Vec3::Y
                };
                return BoundarySample {
                    distance,
                    outward,
                    surface,
                };
            }
            if rho / radius >= point.y.abs() / half_height {
                BoundarySample {
                    distance,
                    outward: radial,
                    surface: Vec3::new(radial.x * radius, point.y, radial.z * radius),
                }
            } else {
                let sign = if point.y >= 0.0 { 1.0 } else { -1.0 };
                BoundarySample {
                    distance,
                    outward: Vec3::Y * sign,
                    surface: Vec3::new(point.x, sign * half_height, point.z),
                }
            }
        }
        ParticleFieldShape3D::Torus {
            major_radius,
            minor_radius,
        } => {
            let radial_planar = Vec3::new(point.x, 0.0, point.z);
            let rho = radial_planar.length();
            let circle_direction = if rho > 1.0e-12 {
                radial_planar / rho
            } else {
                Vec3::X
            };
            let center = circle_direction * *major_radius;
            let offset = point - center;
            let length = offset.length();
            let outward = if length > 1.0e-12 {
                offset / length
            } else {
                Vec3::Y
            };
            BoundarySample {
                distance: length / minor_radius,
                outward,
                surface: center + outward * *minor_radius,
            }
        }
    }
}

/// First boundary crossing of a local-space segment with a particle shape.
/// Returns the local surface point and its outward normal.
#[expect(
    clippy::too_many_lines,
    reason = "the four shape intersections share one local-space table for consistent entry points"
)]
pub(super) fn segment_boundary(
    shape: &ParticleFieldShape3D,
    from: Vec3,
    to: Vec3,
) -> Option<(Vec3, Vec3)> {
    let direction = to - from;
    if direction.length_squared() <= 1.0e-20 {
        return None;
    }
    match shape {
        ParticleFieldShape3D::Sphere { radius } => {
            let a = direction.dot(direction);
            let b = 2.0 * from.dot(direction);
            let c = from.dot(from) - radius * radius;
            let discriminant = b * b - 4.0 * a * c;
            if discriminant < 0.0 {
                return None;
            }
            let root = discriminant.sqrt();
            let first = (-b - root) / (2.0 * a);
            let second = (-b + root) / (2.0 * a);
            let t = if (-1.0e-6..=1.0).contains(&first) {
                first.max(0.0)
            } else if (-1.0e-6..=1.0).contains(&second) {
                second.max(0.0)
            } else {
                return None;
            };
            let point = from + direction * t;
            let outward = if point.length_squared() > 1.0e-12 {
                point.normalize()
            } else {
                Vec3::Y
            };
            Some((point, outward))
        }
        ParticleFieldShape3D::Box { half_extents } => {
            let extents = Vec3::from_array(*half_extents);
            let mut enter = f32::NEG_INFINITY;
            let mut exit = f32::INFINITY;
            let mut enter_normal = Vec3::ZERO;
            let mut exit_normal = Vec3::ZERO;
            for axis in 0..3 {
                let start = from[axis];
                let delta = direction[axis];
                if delta.abs() < 1.0e-12 {
                    if start.abs() > extents[axis] {
                        return None;
                    }
                    continue;
                }
                let mut unit = Vec3::ZERO;
                unit[axis] = 1.0;
                let (near_t, far_t, near_normal, far_normal) = if delta > 0.0 {
                    (
                        (-extents[axis] - start) / delta,
                        (extents[axis] - start) / delta,
                        -unit,
                        unit,
                    )
                } else {
                    (
                        (extents[axis] - start) / delta,
                        (-extents[axis] - start) / delta,
                        unit,
                        -unit,
                    )
                };
                if near_t > enter {
                    enter = near_t;
                    enter_normal = near_normal;
                }
                if far_t < exit {
                    exit = far_t;
                    exit_normal = far_normal;
                }
                if enter > exit {
                    return None;
                }
            }
            let use_enter = enter >= -1.0e-6 && enter <= 1.0;
            let t = if use_enter {
                enter.max(0.0)
            } else if exit > 0.0 && exit <= 1.0 {
                exit
            } else {
                return None;
            };
            let outward = if use_enter { enter_normal } else { exit_normal };
            if outward.length_squared() <= 1.0e-12 {
                return None;
            }
            Some((from + direction * t, outward))
        }
        ParticleFieldShape3D::Cylinder {
            radius,
            half_height,
        } => {
            let mut best: Option<(f32, Vec3)> = None;
            let mut consider = |t: f32, normal: Vec3| {
                if !(-1.0e-6..=1.0).contains(&t) {
                    return;
                }
                let t = t.max(0.0);
                if best.is_none_or(|(current, _)| t < current) {
                    best = Some((t, normal));
                }
            };
            let a = direction.x * direction.x + direction.z * direction.z;
            if a > 1.0e-12 {
                let b = 2.0 * (from.x * direction.x + from.z * direction.z);
                let c = from.x * from.x + from.z * from.z - radius * radius;
                let discriminant = b * b - 4.0 * a * c;
                if discriminant >= 0.0 {
                    let root = discriminant.sqrt();
                    for t in [(-b - root) / (2.0 * a), (-b + root) / (2.0 * a)] {
                        let point = from + direction * t;
                        if point.y.abs() <= *half_height + 1.0e-5 {
                            let radial = Vec3::new(point.x, 0.0, point.z);
                            let normal = if radial.length_squared() > 1.0e-12 {
                                radial.normalize()
                            } else {
                                Vec3::X
                            };
                            consider(t, normal);
                        }
                    }
                }
            }
            if direction.y.abs() > 1.0e-12 {
                for sign in [1.0_f32, -1.0] {
                    let plane = sign * *half_height;
                    let t = (plane - from.y) / direction.y;
                    let point = from + direction * t;
                    if point.x * point.x + point.z * point.z <= radius * radius + 1.0e-5 {
                        consider(t, Vec3::Y * sign);
                    }
                }
            }
            let (t, outward) = best?;
            Some((from + direction * t, outward))
        }
        ParticleFieldShape3D::Torus { minor_radius, .. } => {
            let length = direction.length();
            let steps = ((length / (minor_radius * 0.25)).ceil() as usize).clamp(4, 64);
            let mut previous_t = 0.0_f32;
            let mut previous_d = boundary_sample(shape, from).distance - 1.0;
            for step in 1..=steps {
                let t = step as f32 / steps as f32;
                let distance = boundary_sample(shape, from + direction * t).distance - 1.0;
                let crossed = if previous_d <= 0.0 {
                    distance > 0.0
                } else {
                    distance <= 0.0
                };
                if crossed {
                    let mut low = previous_t;
                    let mut high = t;
                    let low_inside = previous_d <= 0.0;
                    for _ in 0..12 {
                        let middle = (low + high) * 0.5;
                        let inside =
                            boundary_sample(shape, from + direction * middle).distance <= 1.0;
                        if inside == low_inside {
                            low = middle;
                        } else {
                            high = middle;
                        }
                    }
                    let hit = from + direction * ((low + high) * 0.5);
                    return Some((hit, boundary_sample(shape, hit).outward));
                }
                previous_t = t;
                previous_d = distance;
            }
            None
        }
    }
}

/// Resolves one collider module for a particle. Returns `(contact, killed)`.
#[expect(
    clippy::too_many_arguments,
    reason = "collider resolution keeps the module parameters explicit at the call site"
)]
pub(super) fn resolve_collider(
    shape: &ParticleFieldShape3D,
    offset: [f32; 3],
    hollow: bool,
    kill: bool,
    restitution: f32,
    friction: f32,
    world: Mat4,
    inverse: Mat4,
    previous: Vec3,
    position: &mut Vec3,
    velocity: &mut Vec3,
) -> (bool, bool) {
    let offset = Vec3::from_array(offset);
    let local_previous = inverse.transform_point3(previous) - offset;
    let local_current = inverse.transform_point3(*position) - offset;
    let before = boundary_sample(shape, local_previous);
    let after = boundary_sample(shape, local_current);
    let hit = if hollow {
        if before.distance <= 1.0 && after.distance > 1.0 {
            segment_boundary(shape, local_previous, local_current)
                .or(Some((after.surface, after.outward)))
        } else {
            None
        }
    } else if before.distance >= 1.0 {
        if after.distance < 1.0 {
            segment_boundary(shape, local_previous, local_current)
                .or(Some((after.surface, after.outward)))
        } else {
            segment_boundary(shape, local_previous, local_current)
        }
    } else {
        Some((after.surface, after.outward))
    };
    let Some((surface_local, outward_local)) = hit else {
        return (false, false);
    };
    if kill {
        return (true, true);
    }
    // Normals transform by inverse-transpose; this keeps non-uniform emitter
    // scale correct instead of rotating the normal by the scale itself.
    let outward_world = inverse
        .transpose()
        .transform_vector3(outward_local)
        .normalize_or_zero();
    if outward_world.length_squared() <= 1.0e-12 {
        return (false, false);
    }
    let allowed_world = if hollow {
        -outward_world
    } else {
        outward_world
    };
    let allowed_local = if hollow {
        -outward_local
    } else {
        outward_local
    };
    let pushed_local = surface_local + offset + allowed_local * 1.0e-4;
    *position = world.transform_point3(pushed_local);
    let normal_speed = velocity.dot(allowed_world);
    if normal_speed < 0.0 {
        let tangent = *velocity - allowed_world * normal_speed;
        *velocity = tangent * (1.0 - friction) + allowed_world * (-normal_speed * restitution);
    }
    (true, false)
}
