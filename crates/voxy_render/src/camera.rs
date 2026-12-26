//! Right-handed cameras with WebGPU/DirectX depth range 0..1.
use glam::camera::rh::{proj::directx, view::look_at_mat4};
use glam::{Mat4, Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SceneProjection {
    Perspective {
        vertical_fov: f32,
        aspect: f32,
        near: f32,
        far: f32,
    },
    Orthographic {
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
        near: f32,
        far: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneCamera {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub projection: SceneProjection,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("invalid camera: expected a finite view and non-degenerate projection")]
pub struct InvalidSceneCamera;

/// Serializable orbit view shared by the editor and packaged runtime.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitView {
    pub legacy: bool,
    pub perspective: bool,
    pub target: Vec3,
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
}
impl Default for OrbitView {
    fn default() -> Self {
        Self {
            legacy: true,
            perspective: false,
            target: Vec3::new(0., 0., 0.5),
            distance: 2.,
            yaw: 0.,
            pitch: 0.,
        }
    }
}
impl OrbitView {
    pub fn valid(&self) -> bool {
        self.target.is_finite()
            && self.target.abs().max_element() <= 1e6
            && self.distance.is_finite()
            && (0.01..=10_000.).contains(&self.distance)
            && self.yaw.is_finite()
            && self.pitch.is_finite()
            && self.pitch.abs() <= 1.5
    }

    /// Adjusts the live camera while preserving its target and projection.
    /// Returns whether the distance changed. Ignores invalid input.
    pub fn scale_distance(&mut self, factor: f32) -> bool {
        if !self.valid() || !factor.is_finite() || factor <= 0. {
            return false;
        }
        let next = (self.distance * factor).clamp(0.01, 10_000.);
        let changed = self.distance.to_bits() != next.to_bits();
        self.distance = next;
        changed
    }

    /// Resolves the authored orbit view for the given viewport size.
    /// # Errors
    /// Rejects invalid view settings and viewport dimensions.
    pub fn scene_camera(&self, size: Vec2) -> Result<Option<SceneCamera>, InvalidSceneCamera> {
        if !self.valid() || !size.is_finite() || size.min_element() <= 0. {
            return Err(InvalidSceneCamera);
        }
        if self.legacy {
            return Ok(None);
        }
        let direction = Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.cos() * self.pitch.cos(),
        );
        let aspect = size.x / size.y;
        let half_height = self.distance * 0.5;
        Ok(Some(SceneCamera {
            eye: self.target + direction * self.distance,
            target: self.target,
            up: Vec3::Y,
            projection: if self.perspective {
                SceneProjection::Perspective {
                    vertical_fov: std::f32::consts::FRAC_PI_3,
                    aspect,
                    near: self.distance * 0.001,
                    far: self.distance * 100.,
                }
            } else {
                SceneProjection::Orthographic {
                    left: -half_height * aspect,
                    right: half_height * aspect,
                    bottom: -half_height,
                    top: half_height,
                    near: 0.,
                    far: self.distance * 100.,
                }
            },
        }))
    }
}

impl SceneCamera {
    /// World-space origin and unit direction through a pixel center. Pixels use
    /// top-left image coordinates. Perspective origins are at the eye;
    /// orthographic origins are on the camera plane, before near clipping.
    /// This preserves participating medium between the eye and the near plane.
    /// # Errors
    /// Rejects invalid cameras, empty viewports and out-of-range pixels.
    pub fn pixel_ray(
        self,
        viewport: [u32; 2],
        pixel: [u32; 2],
    ) -> Result<(Vec3, Vec3), InvalidSceneCamera> {
        self.view_projection()?;
        if viewport.contains(&0) || (0..2).any(|i| pixel[i] >= viewport[i]) {
            return Err(InvalidSceneCamera);
        }
        let forward = (self.target - self.eye)
            .try_normalize()
            .ok_or(InvalidSceneCamera)?;
        let right = forward
            .cross(self.up)
            .try_normalize()
            .ok_or(InvalidSceneCamera)?;
        let up = right.cross(forward);
        // f64 avoids losing the center offset for large integer viewports.
        let u = (f64::from(pixel[0]) + 0.5) / f64::from(viewport[0]);
        let v = (f64::from(pixel[1]) + 0.5) / f64::from(viewport[1]);
        let (origin, direction) = match self.projection {
            SceneProjection::Perspective {
                vertical_fov,
                aspect,
                ..
            } => {
                let scale = f64::from(vertical_fov).mul_add(0.5, 0.).tan();
                let x = ((2. * u - 1.) * scale * f64::from(aspect)) as f32;
                let y = ((1. - 2. * v) * scale) as f32;
                (self.eye, forward + right * x + up * y)
            }
            SceneProjection::Orthographic {
                left,
                right: r,
                bottom,
                top,
                ..
            } => {
                let x = (f64::from(left) + u * (f64::from(r) - f64::from(left))) as f32;
                let y = (f64::from(top) + v * (f64::from(bottom) - f64::from(top))) as f32;
                (self.eye + right * x + up * y, forward)
            }
        };
        if !origin.is_finite() {
            return Err(InvalidSceneCamera);
        }
        Ok((origin, direction.try_normalize().ok_or(InvalidSceneCamera)?))
    }

    /// Reflect eye, target and up across a world-space plane for a capture pass.
    /// The plane normal must be finite and normalizable; unit length is not required.
    /// Projection is preserved.
    /// Use the returned view-projection to project the reflective surface into capture UVs;
    /// it remains right-handed rather than applying an implicit screen-axis flip.
    /// This does not clip geometry behind the reflector or allocate render targets.
    /// # Errors
    /// Rejects invalid source cameras, planes, or nonfinite reflected cameras.
    pub fn reflected(
        self,
        plane_point: Vec3,
        plane_normal: Vec3,
    ) -> Result<Self, InvalidSceneCamera> {
        self.view_projection()?;
        if !plane_point.is_finite() || !plane_normal.is_finite() {
            return Err(InvalidSceneCamera);
        }
        let normal = plane_normal.try_normalize().ok_or(InvalidSceneCamera)?;
        let reflect_point = |point: Vec3| point - 2.0 * (point - plane_point).dot(normal) * normal;
        let reflected = Self {
            eye: reflect_point(self.eye),
            target: reflect_point(self.target),
            up: self.up - 2.0 * self.up.dot(normal) * normal,
            projection: self.projection,
        };
        reflected.view_projection()?;
        Ok(reflected)
    }
    /// Conservative screen-error scale for an axis-aligned view-space domain.
    /// Bounds must enclose source and approximate geometry in this camera's view.
    /// Handles viewport/projection aspect mismatch by using the larger pixel scale.
    /// None requests base geometry for perspective near-plane crossing.
    /// # Errors
    /// Rejects invalid cameras, viewport dimensions and unordered/nonfinite bounds.
    pub fn lod_pixel_scale(
        self,
        view_min: Vec3,
        view_max: Vec3,
        viewport: [u32; 2],
    ) -> Result<Option<f64>, crate::LodError> {
        self.view_projection()
            .map_err(|_| crate::LodError::InvalidProjection)?;
        if !view_min.is_finite()
            || !view_max.is_finite()
            || view_min.cmpgt(view_max).any()
            || viewport.contains(&0)
        {
            return Err(crate::LodError::InvalidProjection);
        }
        let width = f64::from(viewport[0]);
        let height = f64::from(viewport[1]);
        match self.projection {
            SceneProjection::Perspective {
                vertical_fov,
                aspect,
                near,
                ..
            } => {
                let radial = f64::from(view_min.x.abs().max(view_max.x.abs()))
                    .hypot(f64::from(view_min.y.abs().max(view_max.y.abs())));
                crate::LodPolicy::perspective_pixel_scale(
                    height.max(width / f64::from(aspect)),
                    f64::from(vertical_fov),
                    -f64::from(view_max.z),
                    radial,
                    f64::from(near),
                )
            }
            SceneProjection::Orthographic {
                left,
                right,
                bottom,
                top,
                ..
            } => {
                let horizontal = crate::LodPolicy::orthographic_pixel_scale(
                    width,
                    f64::from(right) - f64::from(left),
                )?;
                let vertical = crate::LodPolicy::orthographic_pixel_scale(
                    height,
                    f64::from(top) - f64::from(bottom),
                )?;
                Ok(Some(horizontal.max(vertical)))
            }
        }
    }

    /// # Errors
    /// Rejects non-finite or degenerate views and invalid frusta.
    pub fn view_projection(self) -> Result<Mat4, InvalidSceneCamera> {
        self.view_projection_with_depth(false)
    }

    /// Reversed-Z view-projection (`near -> 1.0`, `far -> 0.0`), matching the primary
    /// voxel renderer's `Depth32Float` + `GreaterEqual` depth buffer convention.
    /// # Errors
    /// Rejects non-finite or degenerate views and invalid frusta.
    pub fn view_projection_reverse_z(self) -> Result<Mat4, InvalidSceneCamera> {
        self.view_projection_with_depth(true)
    }

    fn view_projection_with_depth(self, reverse_z: bool) -> Result<Mat4, InvalidSceneCamera> {
        let direction = self.target - self.eye;
        if !self.eye.is_finite()
            || !self.target.is_finite()
            || !self.up.is_finite()
            || direction.length_squared() <= f32::EPSILON
            || direction.cross(self.up).length_squared() <= f32::EPSILON
        {
            return Err(InvalidSceneCamera);
        }
        let projection = match self.projection {
            SceneProjection::Perspective {
                vertical_fov,
                aspect,
                near,
                far,
            } => {
                if ![vertical_fov, aspect, near, far]
                    .into_iter()
                    .all(f32::is_finite)
                    || !(0.0..std::f32::consts::PI).contains(&vertical_fov)
                    || vertical_fov == 0.0
                    || aspect <= 0.0
                    || near <= 0.0
                    || far <= near
                {
                    return Err(InvalidSceneCamera);
                }
                if reverse_z {
                    directx::perspective(vertical_fov, aspect, far, near)
                } else {
                    directx::perspective(vertical_fov, aspect, near, far)
                }
            }
            SceneProjection::Orthographic {
                left,
                right,
                bottom,
                top,
                near,
                far,
            } => {
                if ![left, right, bottom, top, near, far]
                    .into_iter()
                    .all(f32::is_finite)
                    || right <= left
                    || top <= bottom
                    || near < 0.0
                    || far <= near
                {
                    return Err(InvalidSceneCamera);
                }
                if reverse_z {
                    directx::orthographic(left, right, bottom, top, far, near)
                } else {
                    directx::orthographic(left, right, bottom, top, near, far)
                }
            }
        };
        let result = projection * look_at_mat4(self.eye, self.target, self.up);
        if result.is_finite() {
            Ok(result)
        } else {
            Err(InvalidSceneCamera)
        }
    }
}

impl SceneCamera {
    /// Collect stable source indices for the standard (non-jittered) projection.
    /// Pass world-space bounding spheres with any animation or jitter margin
    /// already included. The archive SIMD path uses unnormalised clip planes.
    pub fn visible_spheres(self, spheres: &[(Vec3, f32)]) -> Result<Vec<usize>, crate::SceneError> {
        use crate::SceneError;
        use glam::Vec4;
        if spheres
            .iter()
            .any(|(c, r)| !c.is_finite() || !r.is_finite() || *r < 0.)
        {
            return Err(SceneError::InvalidGeometry);
        }
        let vp = self
            .view_projection()
            .map_err(|_| SceneError::InvalidTransform)?;
        let [x, y, z, w] = vp.transpose().to_cols_array_2d().map(Vec4::from_array);
        let planes = [w + x, w - x, w + y, w - y, z, w - z].map(|p| (p, p.truncate().length()));
        if planes
            .iter()
            .any(|(p, n)| !p.is_finite() || !n.is_finite() || *n == 0.)
        {
            return Err(SceneError::InvalidTransform);
        }
        // Avoid ambiguous comparisons (infinity minus infinity) in the SIMD
        // dot product for extreme but finite inputs. Keep the whole batch.
        let bound = planes
            .iter()
            .map(|(p, n)| p.abs().max_element().max(*n))
            .fold(1., f32::max);
        let limit = (f32::MAX / 8.) / bound;
        if limit < 1.
            || spheres
                .iter()
                .any(|(c, r)| c.abs().max_element().max(*r) > limit)
        {
            return Ok((0..spheres.len()).collect());
        }
        let mut out = Vec::new();
        crate::archive_frustum::ArchiveFrustumGroups::new(spheres).collect(&planes, &mut out);
        Ok(out)
    }
}

#[test]
fn scene_sphere_selection_keeps_tangent_and_rejects_bad_bounds() {
    let cam = crate::SceneCamera {
        eye: Vec3::ZERO,
        target: Vec3::NEG_Z,
        up: Vec3::Y,
        projection: crate::SceneProjection::Orthographic {
            left: -1.,
            right: 1.,
            top: 1.,
            bottom: -1.,
            near: 0.,
            far: 2.,
        },
    };
    assert_eq!(
        cam.visible_spheres(&[
            (Vec3::NEG_Z, 0.),
            (Vec3::new(1.5, 0., -1.), 0.5),
            (Vec3::new(1.6, 0., -1.), 0.5),
            (Vec3::Z, 0.),
            (-3. * Vec3::Z, 0.)
        ])
        .unwrap(),
        [0, 1]
    );
    assert!(cam.visible_spheres(&[(Vec3::ZERO, -0.1)]).is_err());
    assert!(cam.visible_spheres(&[(Vec3::NAN, 1.)]).is_err());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_affects_only_the_orbit_distance_and_respects_document_limits() {
        for perspective in [false, true] {
            let mut view = OrbitView {
                legacy: false,
                perspective,
                ..Default::default()
            };
            let target = view.target;
            for invalid in [0., -2., f32::NAN, f32::INFINITY] {
                assert!(!view.scale_distance(invalid));
            }
            assert!(view.scale_distance(0.5));
            assert_eq!(view.distance.to_bits(), 1_f32.to_bits());
            for (factor, expected) in [(1e-20, 0.01_f32), (f32::MAX, 10_000.)] {
                assert!(view.scale_distance(factor));
                assert_eq!(view.distance.to_bits(), expected.to_bits());
                assert!(!view.scale_distance(factor));
                let camera = view.scene_camera(Vec2::splat(1024.)).unwrap().unwrap();
                assert_eq!(camera.target, target);
                assert_eq!(
                    matches!(camera.projection, SceneProjection::Perspective { .. }),
                    perspective
                );
                assert!(camera.view_projection().is_ok());
            }
        }
    }

    fn camera(projection: SceneProjection) -> SceneCamera {
        SceneCamera {
            eye: Vec3::ZERO,
            target: Vec3::NEG_Z,
            up: Vec3::Y,
            projection,
        }
    }

    #[test]
    fn reflection_preserves_plane_distances_and_projection_parity() {
        let source = SceneCamera {
            eye: Vec3::new(1.0, 2.0, 4.0),
            target: Vec3::new(0.0, 0.5, 0.0),
            up: Vec3::Y,
            projection: SceneProjection::Perspective {
                vertical_fov: 1.0,
                aspect: 1.5,
                near: 0.1,
                far: 100.0,
            },
        };
        for (point, normal) in [
            (Vec3::ZERO, Vec3::Y),
            (
                Vec3::new(0.5, -1.0, 2.0),
                Vec3::new(1.0, 2.0, 3.0).normalize(),
            ),
        ] {
            let mirrored = source.reflected(point, normal * 3.0).unwrap();
            assert_eq!(mirrored.projection, source.projection);
            for (original, result) in [(source.eye, mirrored.eye), (source.target, mirrored.target)]
            {
                assert!(
                    ((original - point).dot(normal) + (result - point).dot(normal)).abs() < 1e-5
                );
                let tangent = (original - result).cross(normal);
                assert!(tangent.length() < 1e-5);
            }
            let twice = mirrored.reflected(point, normal).unwrap();
            assert!(twice.eye.distance(source.eye) < 1e-5);
            assert!(twice.target.distance(source.target) < 1e-5);
            assert!(twice.up.distance(source.up) < 1e-5);
            let probe = Vec3::new(0.3, 0.4, -1.0);
            let reflected_probe = probe - 2.0 * (probe - point).dot(normal) * normal;
            let original_clip = source.view_projection().unwrap().project_point3(probe);
            let capture_clip = mirrored
                .view_projection()
                .unwrap()
                .project_point3(reflected_probe);
            assert!(
                (capture_clip - Vec3::new(-original_clip.x, original_clip.y, original_clip.z))
                    .length()
                    < 1e-5
            );
            let reversed = source.reflected(point, -normal).unwrap();
            assert!(reversed.eye.distance(mirrored.eye) < 1e-5);
        }
    }

    #[test]
    fn reflected_orthographic_camera_and_invalid_planes() {
        let source = camera(SceneProjection::Orthographic {
            left: -2.0,
            right: 2.0,
            bottom: -1.0,
            top: 1.0,
            near: 0.0,
            far: 10.0,
        });
        let reflected = source.reflected(Vec3::ZERO, Vec3::Z).unwrap();
        assert!(reflected.target.distance(Vec3::Z) < 1e-6);
        assert_eq!(reflected.projection, source.projection);
        for normal in [
            Vec3::ZERO,
            Vec3::splat(f32::NAN),
            Vec3::splat(f32::INFINITY),
        ] {
            assert!(source.reflected(Vec3::ZERO, normal).is_err());
        }
        assert!(source.reflected(Vec3::splat(f32::NAN), Vec3::Y).is_err());
    }

    #[test]
    fn perspective_depth_and_foreshortening() {
        let vp = camera(SceneProjection::Perspective {
            vertical_fov: std::f32::consts::FRAC_PI_2,
            aspect: 1.0,
            near: 1.0,
            far: 10.0,
        })
        .view_projection()
        .unwrap();
        assert!(vp.project_point3(Vec3::new(0.0, 0.0, -1.0)).z.abs() < 1e-5);
        assert!((vp.project_point3(Vec3::new(0.0, 0.0, -10.0)).z - 1.0).abs() < 1e-5);
        let close = vp.project_point3(Vec3::new(1.0, 0.0, -2.0));
        let far = vp.project_point3(Vec3::new(1.0, 0.0, -4.0));
        assert!((close.x - far.x * 2.0).abs() < 1e-5);

        let rev = camera(SceneProjection::Perspective {
            vertical_fov: std::f32::consts::FRAC_PI_2,
            aspect: 1.0,
            near: 1.0,
            far: 10.0,
        })
        .view_projection_reverse_z()
        .unwrap();
        assert!((rev.project_point3(Vec3::new(0.0, 0.0, -1.0)).z - 1.0).abs() < 1e-5);
        assert!(rev.project_point3(Vec3::new(0.0, 0.0, -10.0)).z.abs() < 1e-5);
    }

    #[test]
    fn orthographic_scale_is_independent_of_distance() {
        let vp = camera(SceneProjection::Orthographic {
            left: -2.0,
            right: 2.0,
            bottom: -2.0,
            top: 2.0,
            near: 0.0,
            far: 10.0,
        })
        .view_projection()
        .unwrap();
        assert!(
            (vp.project_point3(Vec3::new(1.0, 0.0, -2.0)).x
                - vp.project_point3(Vec3::new(1.0, 0.0, -8.0)).x)
                .abs()
                < 1e-5
        );
    }

    #[test]
    fn rejects_invalid_frusta_and_parallel_up() {
        let projection = SceneProjection::Perspective {
            vertical_fov: 0.0,
            aspect: 1.0,
            near: 1.0,
            far: 10.0,
        };
        assert!(camera(projection).view_projection().is_err());
        let mut view = camera(SceneProjection::Orthographic {
            left: -1.0,
            right: 1.0,
            bottom: -1.0,
            top: 1.0,
            near: 0.0,
            far: 10.0,
        });
        view.up = Vec3::NEG_Z;
        assert!(view.view_projection().is_err());
    }
    #[test]
    fn lod_camera_scale_accounts_for_aspect_and_near_plane() {
        let view = camera(SceneProjection::Perspective {
            vertical_fov: std::f32::consts::FRAC_PI_2,
            aspect: 1.0,
            near: 0.1,
            far: 100.0,
        });
        let point = Vec3::new(0.0, 0.0, -10.0);
        let square = view
            .lod_pixel_scale(point, point, [1000, 1000])
            .unwrap()
            .unwrap();
        let wide = view
            .lod_pixel_scale(point, point, [2000, 1000])
            .unwrap()
            .unwrap();
        assert!((square - 50.0).abs() < 0.000_01);
        assert!((wide - square * 2.0).abs() < 0.000_01);
        let near = Vec3::new(0.0, 0.0, -0.1);
        assert!(
            view.lod_pixel_scale(near, near, [1000, 1000])
                .unwrap()
                .is_none()
        );
        assert!(view.lod_pixel_scale(point, point, [0, 1000]).is_err());
        assert!(
            view.lod_pixel_scale(Vec3::ONE, Vec3::ZERO, [1000, 1000])
                .is_err()
        );
    }
    #[test]
    fn pixel_rays_reproject_to_centers_for_both_lenses() {
        let projections = [
            SceneProjection::Perspective {
                vertical_fov: 0.8,
                aspect: 1.7,
                near: 0.3,
                far: 50.,
            },
            SceneProjection::Orthographic {
                left: -2.,
                right: 4.,
                bottom: -3.,
                top: 1.,
                near: 0.,
                far: 50.,
            },
            SceneProjection::Orthographic {
                left: -2.,
                right: 4.,
                bottom: -3.,
                top: 1.,
                near: 0.3,
                far: 50.,
            },
        ];
        for projection in projections {
            let view = SceneCamera {
                eye: Vec3::new(3., 2., 4.),
                target: Vec3::new(1., -1., 0.),
                up: Vec3::new(0.3, 1., 0.2),
                projection,
            };
            let matrix = view.view_projection().unwrap();
            let forward = (view.target - view.eye).normalize();
            for viewport in [[1, 1], [17, 9], [8, 14]] {
                for pixel in [
                    [0, 0],
                    [viewport[0] / 2, viewport[1] / 2],
                    [viewport[0] - 1, viewport[1] - 1],
                ] {
                    let (origin, direction) = view.pixel_ray(viewport, pixel).unwrap();
                    assert!((direction.length() - 1.).abs() < 1e-6);
                    match projection {
                        SceneProjection::Perspective { .. } => assert_eq!(origin, view.eye),
                        SceneProjection::Orthographic { .. } => {
                            assert!((origin - view.eye).dot(forward).abs() < 1e-6);
                            assert!((direction - forward).length() < 1e-6);
                        }
                    }
                    for distance in [1., 5., 20.] {
                        let clip = matrix * (origin + direction * distance).extend(1.);
                        let ndc = clip.truncate() / clip.w;
                        let expected_x = 2. * (pixel[0] as f32 + 0.5) / viewport[0] as f32 - 1.;
                        let expected_y = 1. - 2. * (pixel[1] as f32 + 0.5) / viewport[1] as f32;
                        assert!((ndc.x - expected_x).abs() < 3e-6);
                        assert!((ndc.y - expected_y).abs() < 3e-6);
                    }
                }
            }
            assert!(view.pixel_ray([0, 9], [0, 0]).is_err());
            assert!(view.pixel_ray([8, 9], [8, 0]).is_err());
        }
    }
}
