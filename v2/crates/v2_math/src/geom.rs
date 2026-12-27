use crate::{DVec3, Mat4, Quat, Vec3, Vec4};

/// Linear RGBA color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Default for Color {
    fn default() -> Self {
        Self::WHITE
    }
}

impl Color {
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);
    pub const TRANSPARENT: Self = Self::rgba(0.0, 0.0, 0.0, 0.0);

    #[inline]
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    #[inline]
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    #[inline]
    fn srgb_to_linear(u: u8) -> f32 {
        let c = u as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    #[inline]
    pub fn hex(rgb: u32) -> Self {
        let r = Self::srgb_to_linear(((rgb >> 16) & 0xFF) as u8);
        let g = Self::srgb_to_linear(((rgb >> 8) & 0xFF) as u8);
        let b = Self::srgb_to_linear((rgb & 0xFF) as u8);
        Self::rgb(r, g, b)
    }

    #[inline]
    pub fn hexa(rgba: u32) -> Self {
        let r = Self::srgb_to_linear(((rgba >> 24) & 0xFF) as u8);
        let g = Self::srgb_to_linear(((rgba >> 16) & 0xFF) as u8);
        let b = Self::srgb_to_linear(((rgba >> 8) & 0xFF) as u8);
        let a = (rgba & 0xFF) as f32 / 255.0;
        Self::rgba(r, g, b, a)
    }

    #[inline]
    pub fn to_rgb_array(self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }

    #[inline]
    pub fn to_rgba_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    #[inline]
    pub fn to_vec4(self) -> Vec4 {
        Vec4::new(self.r, self.g, self.b, self.a)
    }
}

/// World transform storing double-precision translation for camera-relative rendering.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translation: DVec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Self = Self {
        translation: DVec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    #[inline]
    pub const fn from_translation(translation: DVec3) -> Self {
        Self {
            translation,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    /// Converts to a camera-relative `Mat4`, subtracting `camera_origin` in `f64` first.
    #[inline]
    pub fn to_camera_relative_mat4(&self, camera_origin: DVec3) -> Mat4 {
        let rel = (self.translation - camera_origin).as_vec3();
        Mat4::from_trs(rel, self.rotation, self.scale)
    }
}

/// Single-precision ray in camera-relative or double-precision world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub origin: DVec3,
    pub dir: Vec3,
}

impl Ray {
    #[inline]
    pub fn new(origin: DVec3, dir: Vec3) -> Self {
        Self {
            origin,
            dir: dir.normalize_or_zero(),
        }
    }
}

/// Axis-aligned bounding box in single-precision space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    #[inline]
    pub const fn new(min: Vec3, max: Vec3) -> Self {
        Self { min, max }
    }

    #[inline]
    pub fn from_center_half(center: Vec3, half_extents: Vec3) -> Self {
        Self {
            min: center - half_extents,
            max: center + half_extents,
        }
    }

    #[inline]
    pub fn center(self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    #[inline]
    pub fn half_extents(self) -> Vec3 {
        (self.max - self.min) * 0.5
    }

    #[inline]
    pub fn intersects(self, other: Self) -> bool {
        self.min.x < other.max.x
            && self.max.x > other.min.x
            && self.min.y < other.max.y
            && self.max.y > other.min.y
            && self.min.z < other.max.z
            && self.max.z > other.min.z
    }

    /// Slab ray-AABB intersection; returns hit distance `t >= 0` within `max_dist`.
    pub fn intersect_ray(self, ray: Ray, max_dist: f32) -> Option<f32> {
        let o = ray.origin.as_vec3();
        let d = ray.dir;
        let mut tmin = 0.0f32;
        let mut tmax = max_dist;
        for (origin, dir, bmin, bmax) in [
            (o.x, d.x, self.min.x, self.max.x),
            (o.y, d.y, self.min.y, self.max.y),
            (o.z, d.z, self.min.z, self.max.z),
        ] {
            if dir.abs() < 1e-8 {
                if origin < bmin || origin > bmax {
                    return None;
                }
            } else {
                let inv = 1.0 / dir;
                let mut t1 = (bmin - origin) * inv;
                let mut t2 = (bmax - origin) * inv;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                }
                tmin = tmin.max(t1);
                tmax = tmax.min(t2);
                if tmin > tmax {
                    return None;
                }
            }
        }
        if tmin >= 0.0 && tmin <= max_dist {
            Some(tmin)
        } else {
            None
        }
    }
}

/// What a camera or a light sees: six planes that look inwards.
#[derive(Clone, Copy, Debug)]
pub struct Frustum {
    planes: [Vec4; 6],
}

impl Frustum {
    /// Of a projection with depths from 0 to 1.
    pub fn new(view_proj: &Mat4) -> Self {
        let row = |r: usize| {
            let [x, y, z, w] = view_proj.cols.map(|c| c[r]);
            Vec4::new(x, y, z, w)
        };
        let (x, y, z, w) = (row(0), row(1), row(2), row(3));
        let planes = [w + x, w - x, w + y, w - y, z, w - z];
        Self {
            planes: planes.map(|p| p * (1.0 / p.truncate().length().max(1e-20))),
        }
    }

    /// Whether some of a box may be seen that `place` turns, stretches and moves. Now and then it
    /// says so of one just outside of a corner, never the other way round.
    pub fn sees(&self, place: &Mat4, bounds: Aabb) -> bool {
        let center = place.transform_point(bounds.center());
        let half = bounds.half_extents().to_array();
        self.planes.iter().all(|plane| {
            let axes = place.cols.iter().zip(half);
            let along = axes.map(|(&[x, y, z, _], h)| plane.truncate().dot(Vec3::new(x, y, z)) * h);
            let reach: f32 = along.map(f32::abs).sum();
            plane.dot(center.extend(1.0)) >= -reach
        })
    }

    pub fn sees_ball(&self, center: Vec3, radius: f32) -> bool {
        let mut planes = self.planes.iter();
        planes.all(|plane| plane.dot(center.extend(1.0)) >= -radius)
    }
}
