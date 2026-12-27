//! Point and spot lights of a picture. Every object gets the set of those that reach it.

use crate::RenderCamera;
use v2_ecs::{Inactive, PointLight, SpotLight, TransformComponent, World};
use v2_math::{Aabb, ByteBuf, Color, Frustum, Mat4, Vec3};

/// As many as a set has bits.
pub(crate) const MAX_LIGHTS: usize = 64;
const LIGHT_SIZE: u64 = 48;

struct Light {
    /// Relative to the camera.
    position: Vec3,
    range: f32,
    color: Vec3,
    direction: Vec3,
    /// Cosines of the angles up to which it is at its brightest and at which it ends.
    cone: [f32; 2],
}

pub(crate) struct Lights {
    lights: Vec<Light>,
    /// How many more would be seen.
    pub dropped: u32,
}

impl Lights {
    /// Those that may light something in the picture. Too many of them are sorted by how bright
    /// they are for the camera.
    pub fn gather(world: &World, camera: &RenderCamera, view: &Frustum) -> Self {
        let mut found: Vec<(f32, Light)> = Vec::new();
        let mut add = |e, color: Color, intensity: f32, range, cone: Option<[f32; 2]>| {
            let Some(tr) = world.get::<TransformComponent>(e) else {
                return;
            };
            let position = (tr.position - camera.position).as_vec3();
            if world.has::<Inactive>(e) || intensity <= 0.0 || !view.sees_ball(position, range) {
                return;
            }
            let light = Light {
                position,
                range,
                color: Vec3::new(color.r, color.g, color.b) * intensity,
                direction: cone.map_or(Vec3::ZERO, |_| tr.rotation.rotate_vec3(Vec3::NEG_Z)),
                // Without a direction every cosine is zero.
                cone: cone.map_or([-1.0, -2.0], |c| c.map(|deg| deg.to_radians().cos())),
            };
            found.push((intensity / position.length_sq().max(1.0), light));
        };
        for (e, l) in world.iter::<PointLight>() {
            add(e, l.color, l.intensity, l.range, None);
        }
        for (e, l) in world.iter::<SpotLight>() {
            let cone = Some([l.inner_deg, l.outer_deg]);
            add(e, l.color, l.intensity, l.range, cone);
        }
        let dropped = found.len().saturating_sub(MAX_LIGHTS);
        if dropped > 0 {
            found.sort_by(|a, b| b.0.total_cmp(&a.0));
            found.truncate(MAX_LIGHTS);
        }
        Self {
            lights: found.into_iter().map(|(_, light)| light).collect(),
            dropped: dropped as u32,
        }
    }

    pub fn len(&self) -> usize {
        self.lights.len()
    }

    /// Bits of the lights that reach into a box that `place` turns, stretches and moves.
    pub fn reaching(&self, place: &Mat4, bounds: Aabb) -> [u32; 2] {
        let mut set = [0; 2];
        if self.lights.is_empty() {
            return set;
        }
        let center = place.transform_point(bounds.center());
        let half = bounds.half_extents().to_array();
        let axes = place.cols.iter().zip(half);
        let reach = axes.fold(Vec3::ZERO, |sum, (&[x, y, z, _], h)| {
            sum + Vec3::new(x, y, z).abs() * h
        });
        for (i, light) in self.lights.iter().enumerate() {
            let apart = ((light.position - center).abs() - reach).max(Vec3::ZERO);
            if apart.length_sq() <= light.range * light.range {
                set[i / 32] |= 1 << (i % 32);
            }
        }
        set
    }

    pub fn bytes(&self) -> ByteBuf {
        let mut out = ByteBuf::with_capacity(self.lights.len() * LIGHT_SIZE as usize);
        for light in &self.lights {
            out.push_vec4(light.position.extend(light.range));
            out.push_vec4(light.color.extend(light.cone[0]));
            out.push_vec4(light.direction.extend(light.cone[1]));
        }
        out
    }
}

pub(crate) fn make_light_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lights"),
        size: MAX_LIGHTS as u64 * LIGHT_SIZE,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use v2_math::Quat;

    #[test]
    fn an_object_gets_every_light_that_reaches_a_point_of_it() {
        let mut seed = 3u32;
        let mut random = |min: f32, max: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            min + (max - min) * (seed >> 8) as f32 / (1 << 24) as f32
        };
        let mut spot = |reach: f32| {
            let mut one = || random(-reach, reach);
            Vec3::new(one(), one(), one())
        };
        let light = |position: Vec3| Light {
            position,
            range: 2.0,
            color: Vec3::ONE,
            direction: Vec3::ZERO,
            cone: [-1.0, -2.0],
        };
        let lights = Lights {
            lights: (0..MAX_LIGHTS).map(|_| light(spot(12.0))).collect(),
            dropped: 0,
        };
        let bounds = Aabb::new(Vec3::new(-1.0, 0.0, -0.5), Vec3::new(1.0, 2.0, 0.5));
        let mut unneeded = 0;
        for _ in 0..200 {
            let turn = spot(3.0);
            let turn = Quat::from_euler_yxz(turn.x, turn.y, turn.z);
            let place = Mat4::from_trs(spot(10.0), turn, spot(2.0));
            let set = lights.reaching(&place, bounds);
            let mut needed = [0; 2];
            for _ in 0..200 {
                let inside = bounds.center() + spot(1.0) * bounds.half_extents();
                let point = place.transform_point(inside);
                for (i, light) in lights.lights.iter().enumerate() {
                    if (light.position - point).length() < light.range {
                        needed[i / 32] |= 1 << (i % 32);
                    }
                }
            }
            for word in 0..2 {
                assert_eq!(needed[word] & !set[word], 0, "a light is missing");
                unneeded += (set[word] & !needed[word]).count_ones();
            }
        }
        // Not simply all of them.
        assert!(unneeded < 200 * 6, "{unneeded}");
    }
}
