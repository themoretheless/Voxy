//! Conservative precision for perspective depth on static triangle draws.
//! A wide camera range can put two nearby surfaces in the same depth bin.
//! Never advance the near plane through an occupied or unknown region.
use crate::{SceneCamera, SceneMesh, SceneProjection};
use glam::{DVec3, Mat4, Vec3};

#[derive(Clone, Copy, Debug)]
struct Bounds {
    min: Vec3,
    max: Vec3,
}

impl Bounds {
    const EMPTY: Self = Self {
        min: Vec3::INFINITY,
        max: Vec3::NEG_INFINITY,
    };

    fn add(&mut self, point: Vec3) {
        self.min = self.min.min(point);
        self.max = self.max.max(point);
    }
}

/// At most 512 local boxes for an immutable mesh, shared across its instances.
/// Every triangle goes into exactly one bin with all three of its vertices.
#[derive(Debug)]
pub struct SceneDepthBounds {
    boxes: Box<[Bounds]>,
}

impl SceneDepthBounds {
    /// A single convex domain protects every triangle made from the source
    /// vertices, including chords introduced by alternate index buffers.
    /// A cluster of base triangles alone cannot guarantee that property.
    #[must_use]
    pub fn for_index_levels(mesh: &SceneMesh) -> Self {
        let crate::SceneBounds { min, max } = crate::SceneBounds::from_mesh(mesh);
        Self {
            boxes: Box::new([Bounds { min, max }]),
        }
    }

    #[must_use]
    pub fn new(mesh: &SceneMesh) -> Self {
        let mut total = Bounds::EMPTY;
        for vertex in mesh.vertices() {
            total.add(Vec3::from_array(vertex.position));
        }
        if mesh.indices().len() <= 24 {
            return Self {
                boxes: Box::new([total]),
            };
        }
        let min = total.min.as_dvec3();
        let span = (total.max.as_dvec3() - min).max(DVec3::splat(f64::MIN_POSITIVE));
        let mut boxes = [Bounds::EMPTY; 512];
        for face in mesh.indices().chunks_exact(3) {
            let vertices = [face[0], face[1], face[2]]
                .map(|i| Vec3::from_array(mesh.vertices()[i as usize].position));
            let mut triangle = Bounds::EMPTY;
            for p in vertices {
                triangle.add(p);
            }
            let center = vertices.map(Vec3::as_dvec3).into_iter().sum::<DVec3>() / 3.;
            // Separate wide planes from small triangles in the same spatial
            // cell. Mixing a floor with a tree could enclose the whole camera.
            let wide = ((triangle.max.as_dvec3() - triangle.min.as_dvec3()) * 4.)
                .cmpgt(span)
                .bitmask() as usize;
            let [x, y, z] = ((center - min) / span * 4.)
                .to_array()
                .map(|v| (v as usize).min(3));
            let bounds = &mut boxes[x + 4 * y + 16 * z + 64 * wide];
            bounds.add(triangle.min);
            bounds.add(triangle.max);
        }
        Self {
            boxes: boxes.into_iter().filter(|b| b.min.is_finite()).collect(),
        }
    }

    #[must_use]
    pub fn allocation_bytes(&self) -> u64 {
        std::mem::size_of_val(self.boxes.as_ref()) as u64
    }

    fn clear_of_eye(&self, model: Mat4, eye: DVec3, radius: f64) -> bool {
        if !model.is_finite() || model.row(3) != glam::Vec4::W || self.boxes.is_empty() {
            return false;
        }
        let model = model.as_dmat4();
        let axes = glam::DMat3::from_mat4(model).abs();
        let translation_scale = eye.abs() + model.w_axis.truncate().abs();
        self.boxes.iter().all(|bounds| {
            let min = bounds.min.as_dvec3();
            let max = bounds.max.as_dvec3();
            let center = model.transform_point3((min + max) * 0.5);
            let extent = axes * ((max - min) * 0.5);
            // Allow for the f32 model and view transforms, including cancellation
            // of a large translation. An ambiguous box keeps the original camera.
            let scale = translation_scale + axes * min.abs().max(max.abs());
            let guard = (scale.max_element() + radius) * (64. * f64::from(f32::EPSILON));
            ((center - eye).abs() - extent).max_element() > radius + guard
        })
    }
}

impl SceneCamera {
    /// Improve opaque depth resolution only if the entire near frustum is empty.
    /// Supply every active part with its current model transform. Pass `None`
    /// for a deformed mesh or any other geometry lacking conservative bounds.
    /// Use the returned projection for both drawing and unprojection.
    #[must_use]
    pub fn fit_opaque_depth<'a>(
        mut self,
        parts: impl IntoIterator<Item = (Mat4, Option<&'a SceneDepthBounds>)>,
    ) -> Self {
        let SceneProjection::Perspective {
            vertical_fov,
            aspect,
            near,
            far,
        } = self.projection
        else {
            return self;
        };
        if self.view_projection().is_err() {
            return self;
        }
        // Limit a 24-bit fixed-point buffer to ten lost bits at the far plane.
        let candidate = far / 1024.;
        if candidate <= near {
            return self;
        }
        // Every point between eye and candidate near plane lies in the eye
        // sphere through its four corners, irrespective of camera orientation.
        let half = (f64::from(vertical_fov) * 0.5).tan();
        let radius =
            f64::from(candidate) * (1. + half * half * (1. + f64::from(aspect).powi(2))).sqrt();
        let mut any = false;
        let mut budget = 65536;
        for (transform, bounds) in parts {
            let Some(bounds) = bounds else {
                return self;
            };
            if bounds.boxes.len() > budget
                || !bounds.clear_of_eye(transform, self.eye.as_dvec3(), radius)
            {
                return self;
            }
            budget -= bounds.boxes.len();
            any = true;
        }
        if any {
            self.projection = SceneProjection::Perspective {
                near: candidate,
                vertical_fov,
                aspect,
                far,
            };
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SceneVertex;

    fn camera() -> SceneCamera {
        SceneCamera {
            eye: Vec3::ZERO,
            target: Vec3::NEG_Z,
            up: Vec3::Y,
            projection: SceneProjection::Perspective {
                vertical_fov: std::f32::consts::FRAC_PI_2,
                aspect: 1.,
                near: 0.01,
                far: 1024.,
            },
        }
    }

    #[test]
    fn fit_retains_near_surfaces_and_unbounded_draws() {
        let cam = camera();
        let bounds = SceneDepthBounds::new(&SceneMesh::quad([1.; 4]));
        let far = Mat4::from_translation(Vec3::NEG_Z * 7.);
        let visible = cam.fit_opaque_depth([(far, Some(&bounds))]);
        assert!(matches!(
            visible.projection,
            SceneProjection::Perspective { near: 1., .. }
        ));
        assert_eq!(cam, cam.fit_opaque_depth([]));
        assert_eq!(
            cam,
            cam.fit_opaque_depth([(far, Some(&bounds)), (far, None)])
        );
        assert_eq!(cam, cam.fit_opaque_depth([(Mat4::NAN, Some(&bounds))]));
        assert_eq!(
            cam,
            cam.fit_opaque_depth([(cam.view_projection().unwrap(), Some(&bounds))])
        );
        let tangent = Mat4::from_translation(Vec3::new(0., 0., -1.));
        assert_eq!(
            cam,
            cam.fit_opaque_depth([(far, Some(&bounds)), (tangent, Some(&bounds))])
        );
        let ortho = SceneCamera {
            projection: SceneProjection::Orthographic {
                left: -1.,
                right: 1.,
                bottom: -1.,
                top: 1.,
                near: 0.,
                far: 1024.,
            },
            ..cam
        };
        assert_eq!(ortho, ortho.fit_opaque_depth([(far, Some(&bounds))]));
    }

    #[test]
    fn separated_faces_can_enclose_the_camera_without_blocking_a_fit() {
        let mut vertices = Vec::new();
        for z in [-4., 5.] {
            for x in -5..5 {
                for [u, v] in [[0., 0.], [0., 1.], [1., 1.]] {
                    vertices.push(SceneVertex {
                        position: [x as f32 + u, v, z],
                        color: [1.; 4],
                        uv: [u, v],
                    });
                }
            }
        }
        let camera = camera();
        let measure = |v: Vec<SceneVertex>| {
            let indices = (0..v.len() as u32).collect();
            let bounds = SceneDepthBounds::new(&SceneMesh::new(v, indices).unwrap());
            assert!(bounds.allocation_bytes() <= 512 * 24);
            camera.fit_opaque_depth([(Mat4::IDENTITY, Some(&bounds))])
        };
        assert_ne!(measure(vertices.clone()), camera);
        // A large triangle crosses the near region. All its vertices and its
        // centroid are outside the eye sphere, so point tests would miss it.
        for p in [[-8., -8., -0.3], [8., -8., -0.3], [0., 8., -0.3]] {
            vertices.push(SceneVertex {
                position: p,
                color: [1.; 4],
                uv: [0.; 2],
            });
        }
        assert_eq!(measure(vertices), camera);
    }

    #[test]
    fn transformed_triangle_oracle_keeps_every_sample_in_front_of_near() {
        let bounds = SceneDepthBounds::new(&SceneMesh::quad([1.; 4]));
        let mut visible = 0;
        let mut fits = 0;
        for i in 0..512 {
            let u = i as f32 * 0.21;
            let mut model = Mat4::from_scale_rotation_translation(
                Vec3::new(-2.0, 0.75, 1.25),
                glam::Quat::from_rotation_y(u),
                Vec3::new(0.4 * u.cos(), 0.1 * u.sin(), -3.0 * u.sin() - 1.5),
            );
            model.y_axis += model.x_axis * 0.25;
            let original = camera();
            let fitted = original.fit_opaque_depth([(model, Some(&bounds))]);
            fits += usize::from(fitted != original);
            let before = original.view_projection().unwrap() * model;
            let after = fitted.view_projection().unwrap() * model;
            for x in -4..=4 {
                for y in -4..=4 {
                    let point = Vec3::new(x as f32 / 8., y as f32 / 8., 0.);
                    let p = before.project_point3(point);
                    if p.x.abs() <= 1. && p.y.abs() <= 1. && (0. ..=1.).contains(&p.z) {
                        visible += 1;
                        assert!((0. ..=1.).contains(&after.project_point3(point).z));
                    }
                }
            }
        }
        assert!(visible > 10000 && fits > 100 && fits < 512);
    }
}
