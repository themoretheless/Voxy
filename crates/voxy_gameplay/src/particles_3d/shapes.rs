//! Spawn-volume shapes for particle emitters.
//!
//! Every shape samples an offset that is added to the emitter origin without
//! rotation or scale, matching the original `Point` / `Sphere` / `Box`
//! behavior. `+Y` is up:
//!
//! - `Cone`: apex at the origin, extending along `+Y`. Its base radius is
//!   capped by both `radius` and `length * tan(angle)`.
//! - `Circle` and `Rectangle` lie flat in the local `XZ` plane.
//! - `Hemisphere` is the `+Y` half of a solid sphere.
//! - `Donut` is the solid torus around `+Y` with ring radius `radius` and
//!   tube radius `tube_radius` (`tube_radius <= radius`).
//!
//! [`ParticleFieldShape3D`] (the force-field, collider and external-force
//! volume shape family) also lives in this module.

use super::*;

fn default_shape_radius() -> f32 {
    1.0
}
fn default_cone_angle() -> f32 {
    25.0
}
fn default_cone_length() -> f32 {
    5.0
}
fn default_rectangle_half_extents() -> [f32; 2] {
    [1.0, 1.0]
}
fn default_donut_tube_radius() -> f32 {
    0.25
}

/// Spawn-volume shape for an emitter.
///
/// Shapes only affect the spawn offset; emission direction stays controlled by
/// `direction`, `cone_angle` and `spread`. New variants deserialize with
/// sensible defaults for omitted fields; the legacy `Point`, `Sphere` and
/// `Box` variants keep their exact previous encoding and sampling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticleShape3D {
    #[default]
    Point,
    Sphere {
        radius: f32,
    },
    Box {
        half_extents: [f32; 3],
    },
    /// Solid cone with its apex at the origin, extending along `+Y`.
    Cone {
        /// Half-angle in degrees from the `+Y` axis (`0..=90`).
        #[serde(default = "default_cone_angle")]
        angle: f32,
        /// Base radius cap in world units (`0..=1000`).
        #[serde(default = "default_shape_radius")]
        radius: f32,
        /// Height along `+Y` in world units (`0..=1000`).
        #[serde(default = "default_cone_length")]
        length: f32,
    },
    /// Flat disc in the local `XZ` plane.
    Circle {
        #[serde(default = "default_shape_radius")]
        radius: f32,
    },
    /// Solid half sphere on the `+Y` side of the origin.
    Hemisphere {
        #[serde(default = "default_shape_radius")]
        radius: f32,
    },
    /// Flat rectangle in the local `XZ` plane; `half_extents` are `[x, z]`.
    Rectangle {
        #[serde(default = "default_rectangle_half_extents")]
        half_extents: [f32; 2],
    },
    /// Solid torus around `+Y`.
    Donut {
        #[serde(default = "default_shape_radius")]
        radius: f32,
        #[serde(default = "default_donut_tube_radius")]
        tube_radius: f32,
    },
}

impl ParticleShape3D {
    /// Largest accepted shape extent in world units.
    pub const MAX_EXTENT: f32 = 1000.0;

    #[must_use]
    pub fn valid(&self) -> bool {
        let extent = |value: f32| value.is_finite() && (0.0..=Self::MAX_EXTENT).contains(&value);
        match self {
            Self::Point => true,
            Self::Sphere { radius } | Self::Circle { radius } | Self::Hemisphere { radius } => {
                extent(*radius)
            }
            Self::Box { half_extents } => half_extents.iter().copied().all(extent),
            Self::Cone {
                angle,
                radius,
                length,
            } => {
                angle.is_finite()
                    && (0.0..=90.0).contains(angle)
                    && extent(*radius)
                    && extent(*length)
            }
            Self::Rectangle { half_extents } => half_extents.iter().copied().all(extent),
            Self::Donut {
                radius,
                tube_radius,
            } => extent(*radius) && extent(*tube_radius) && tube_radius <= radius,
        }
    }
}

impl ParticleSystem {
    pub(super) fn random_shape_point(&mut self, shape: ParticleShape3D) -> Vec3 {
        match shape {
            ParticleShape3D::Point => Vec3::ZERO,
            ParticleShape3D::Sphere { radius } => {
                let direction = self.random_direction(1.0);
                direction * radius * self.random_unit().cbrt()
            }
            ParticleShape3D::Box { half_extents } => Vec3::new(
                self.random_signed() * half_extents[0],
                self.random_signed() * half_extents[1],
                self.random_signed() * half_extents[2],
            ),
            ParticleShape3D::Cone {
                angle,
                radius,
                length,
            } => {
                let height_fraction = self.random_unit().cbrt();
                let base_radius = radius.min(length * angle.to_radians().tan());
                let radial = base_radius * height_fraction * self.random_unit().sqrt();
                let phi = self.random_unit() * std::f32::consts::TAU;
                Vec3::new(
                    radial * phi.cos(),
                    length * height_fraction,
                    radial * phi.sin(),
                )
            }
            ParticleShape3D::Circle { radius } => {
                let distance = radius * self.random_unit().sqrt();
                let phi = self.random_unit() * std::f32::consts::TAU;
                Vec3::new(distance * phi.cos(), 0.0, distance * phi.sin())
            }
            ParticleShape3D::Hemisphere { radius } => {
                let direction = self.random_direction(2.0);
                Vec3::new(direction.x, direction.y.abs(), direction.z)
                    * radius
                    * self.random_unit().cbrt()
            }
            ParticleShape3D::Rectangle { half_extents } => Vec3::new(
                self.random_signed() * half_extents[0],
                0.0,
                self.random_signed() * half_extents[1],
            ),
            ParticleShape3D::Donut {
                radius,
                tube_radius,
            } => {
                let ring_angle = self.random_unit() * std::f32::consts::TAU;
                let tube_angle = self.random_unit() * std::f32::consts::TAU;
                let tube_distance = tube_radius * self.random_unit().cbrt();
                let radial = radius + tube_distance * tube_angle.cos();
                Vec3::new(
                    radial * ring_angle.cos(),
                    tube_distance * tube_angle.sin(),
                    radial * ring_angle.sin(),
                )
            }
        }
    }
}

/// Bounding shape shared by particle force fields and colliders.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ParticleFieldShape3D {
    Sphere {
        radius: f32,
    },
    Box {
        half_extents: [f32; 3],
    },
    Cylinder {
        radius: f32,
        half_height: f32,
    },
    Torus {
        major_radius: f32,
        minor_radius: f32,
    },
}

impl ParticleFieldShape3D {
    #[must_use]
    pub fn valid(&self) -> bool {
        match self {
            Self::Sphere { radius } => radius.is_finite() && (0.001..=1000.0).contains(radius),
            Self::Box { half_extents } => half_extents
                .iter()
                .all(|extent| extent.is_finite() && (0.001..=1000.0).contains(extent)),
            Self::Cylinder {
                radius,
                half_height,
            } => {
                radius.is_finite()
                    && (0.001..=1000.0).contains(radius)
                    && half_height.is_finite()
                    && (0.001..=1000.0).contains(half_height)
            }
            Self::Torus {
                major_radius,
                minor_radius,
            } => {
                major_radius.is_finite()
                    && (0.001..=1000.0).contains(major_radius)
                    && minor_radius.is_finite()
                    && (0.001..=1000.0).contains(minor_radius)
                    && major_radius > minor_radius
            }
        }
    }
}
