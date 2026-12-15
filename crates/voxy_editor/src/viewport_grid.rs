//! A world-aligned reference grid for authoring. Project into the far plane so
//! that it cannot cover (or intercept picking on) geometry below the origin.
use crate::Graphics;
use glam::{Mat4, Vec2, Vec3, Vec4};
use voxy_render::{SceneCamera, SceneError, SceneGeometry, SceneMesh, SceneRenderer, SceneVertex};

#[derive(Debug, PartialEq)]
struct GridKey {
    camera: SceneCamera,
    pixels: [u32; 2],
}

#[derive(Debug)]
pub(crate) struct Grid {
    key: GridKey,
    pub geometry: SceneGeometry,
}

impl Graphics {
    pub(crate) fn prepare_grid(
        &mut self,
        view: u8,
        camera: SceneCamera,
        projection: Mat4,
        pixels: [u32; 2],
    ) -> Result<(), SceneError> {
        let key = GridKey { camera, pixels };
        if self.grids.get(&view).is_some_and(|grid| grid.key == key) {
            return Ok(());
        }
        self.grids.remove(&view);
        let mesh = build(camera, projection, pixels)?;
        if self
            .geometry_bytes()
            .saturating_add(SceneRenderer::mesh_allocation_bytes(&mesh))
            <= self.residency_cache.geometry_budget
        {
            let geometry = self.renderer.upload_mesh(&self.device, &mesh)?;
            self.grids.insert(view, Grid { key, geometry });
        }
        Ok(())
    }
}

// Clip before division. Lines that cross the eye must end at the viewport
// edge instead of projecting backwards across the image.
fn project(a: Vec4, b: Vec4) -> Option<[Vec2; 2]> {
    if !a.is_finite() || !b.is_finite() {
        return None;
    }
    let distances = |v: Vec4| [v.w + v.x, v.w - v.x, v.w + v.y, v.w - v.y, v.z, v.w - v.z];
    let (mut start, mut end) = (0_f32, 1_f32);
    for (p, q) in distances(a).into_iter().zip(distances(b)) {
        if p < 0. && q < 0. {
            return None;
        }
        if p < 0. {
            start = start.max(p / (p - q));
        } else if q < 0. {
            end = end.min(p / (p - q));
        }
    }
    if start >= end {
        return None;
    }
    let mut result = [Vec2::ZERO; 2];
    for (slot, t) in result.iter_mut().zip([start, end]) {
        let v = a.lerp(b, t);
        if v.w <= 0. || !v.is_finite() {
            return None;
        }
        *slot = (v.truncate().truncate() / v.w).clamp(-Vec2::ONE, Vec2::ONE);
    }
    Some(result)
}

fn build(camera: SceneCamera, projection: Mat4, pixels: [u32; 2]) -> Result<SceneMesh, SceneError> {
    let mut vertices = Vec::with_capacity(400);
    let mut indices = Vec::with_capacity(600);
    let mut quad = |points: [Vec2; 4], colors: [[f32; 3]; 4]| {
        let base = vertices.len() as u32;
        for (point, [r, g, b]) in points.into_iter().zip(colors) {
            vertices.push(SceneVertex {
                position: point.extend(1.).to_array(),
                uv: [0., 0.],
                color: [r, g, b, 1.],
            });
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|index| base + index));
    };
    let top = [0.011, 0.017, 0.030];
    let bottom = [0.025, 0.036, 0.054];
    quad(
        [
            -Vec2::ONE,
            Vec2::new(1., -1.),
            Vec2::ONE,
            Vec2::new(-1., 1.),
        ],
        [bottom, bottom, top, top],
    );

    let distance = camera.eye.distance(camera.target);
    // The origin and major lines stay aligned as the camera pans and zooms.
    let unit = 10_f32.powf((distance / 3.).log10().round());
    let cell = unit / 4.;
    let screen = Vec2::new(pixels[0].max(1) as f32, pixels[1].max(1) as f32);
    let target = Vec2::new(camera.target.x, camera.target.z);
    let center = (target / unit).round() * unit;
    for axis in [Vec2::Y, Vec2::X] {
        let along = Vec2::ONE - axis;
        for i in -24_i32..=24 {
            let anchor = center + axis * (i as f32 * cell);
            let point = |sign: f32| {
                let p = anchor + along * (sign * 24. * cell);
                projection * Vec3::new(p.x, 0., p.y).extend(1.)
            };
            let Some([a, b]) = project(point(-1.), point(1.)) else {
                continue;
            };
            let Some(normal) = ((b - a) * screen).try_normalize().map(Vec2::perp) else {
                continue;
            };
            let (width, color) = if anchor.dot(axis).abs() < 0.25 * cell {
                if axis == Vec2::Y {
                    (1.6, [0.26, 0.064, 0.071])
                } else {
                    (1.6, [0.04, 0.15, 0.32])
                }
            } else if i % 4 == 0 {
                (1.2, [0.065, 0.094, 0.13])
            } else {
                (0.85, [0.033, 0.050, 0.073])
            };
            let offset = normal * width / screen;
            quad([a - offset, b - offset, b + offset, a + offset], [color; 4]);
        }
    }
    SceneMesh::new(vertices, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_clips_to_the_visible_half_of_lines_crossing_the_eye() {
        let inside = Vec4::new(0., 0., 0.5, 1.);
        let behind = Vec4::new(0., 1., -0.5, -1.);
        assert!(project(behind, behind).is_none());
        let [a, b] = project(inside, behind).unwrap();
        assert_eq!(a, Vec2::ZERO);
        assert!((b - Vec2::Y).length() < 0.00001);
        assert!(project(Vec4::NAN, inside).is_none());
    }

    #[test]
    fn perspective_and_ortho_grids_leave_depth_at_the_clear_value() {
        for perspective in [false, true] {
            let camera = voxy_render::OrbitView {
                legacy: false,
                perspective,
                yaw: 0.64,
                pitch: 0.35,
                distance: 3.,
                ..Default::default()
            }
            .scene_camera(Vec2::new(960., 540.))
            .unwrap()
            .unwrap();
            let mesh = build(camera, camera.view_projection().unwrap(), [960, 540]).unwrap();
            assert!(mesh.vertices().len() > 16);
            assert!(
                mesh.vertices()
                    .iter()
                    .all(|vertex| vertex.position[2] == 1.)
            );
        }
    }
}
