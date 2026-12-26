//! Conservative projection of the two resident deformation previews. The
//! CPU preview and the actual skinned shell need not agree bit for bit.
use glam::{Mat4, Vec3};
use voxy_render::{SceneBounds, SceneMesh, SurfaceDeformationWeight, VisibilityMode};

#[derive(Debug)]
pub(crate) struct Motion {
    row_weight: f64,
}

impl Motion {
    /// Match the CSR row order and allow negative displacement weights.
    /// Very long rows exceed the f32 accumulation allowance below.
    pub(crate) fn new(offsets: &[u32], weights: &[SurfaceDeformationWeight]) -> Self {
        let row_weight = offsets
            .windows(2)
            .map(|p| {
                let Some(row) = weights.get(p[0] as usize..p[1] as usize) else {
                    return f64::INFINITY;
                };
                if row.len() > 1024 {
                    return f64::INFINITY;
                }
                let sum: f64 = row.iter().map(|x| f64::from(x.weight).abs()).sum();
                if sum.is_finite() { sum } else { f64::INFINITY }
            })
            .fold(0., f64::max);
        Self { row_weight }
    }

    fn expansion(&self, controls: &[[f32; 4]]) -> f64 {
        if !self.row_weight.is_finite() || controls.iter().flatten().any(|x| !x.is_finite()) {
            return f64::INFINITY;
        }
        let delta = controls
            .iter()
            .flat_map(|v| v.iter().take(3))
            .map(|x| f64::from(*x).abs())
            .fold(0., f64::max);
        self.row_weight * delta
    }

    /// surface_rigid_skinning.wgsl makes the largest weight the hemisphere
    /// anchor. With at most four nonnegative influences, projecting the
    /// blended real part on this anchor gives length >= 1/4 (before
    /// roundoff). Dual projection cannot increase length. The resulting
    /// translation is at most four times the largest joint translation.
    fn skinned(
        &self,
        radius: f64,
        palette: &[Mat4],
        offset: Vec3,
        controls: &[[f32; 4]],
    ) -> SceneBounds {
        if palette.iter().any(|m| !m.is_finite()) {
            return SceneBounds {
                min: Vec3::NEG_INFINITY,
                max: Vec3::INFINITY,
            };
        }
        let translation = palette
            .iter()
            .map(|m| m.w_axis.truncate().as_dvec3().length())
            .fold(0., f64::max);
        let reach = radius + 4.1 * translation + self.expansion(controls);
        let pad = Vec3::splat((1.002 * reach + 1e-4 * (1. + offset.as_dvec3().length())) as f32);
        SceneBounds {
            min: offset - pad,
            max: offset + pad,
        }
    }

    pub(crate) fn shell(
        &self,
        source: &SceneMesh,
        palette: &[Mat4],
        offset: Vec3,
        controls: &[[f32; 4]],
    ) -> SceneBounds {
        let radius = source
            .vertices()
            .iter()
            .map(|v| Vec3::from(v.position).as_dvec3().length_squared())
            .fold(0., f64::max)
            .sqrt();
        self.skinned(radius, palette, offset, controls)
    }
}

#[derive(Debug)]
pub(super) struct SecondaryView {
    motion: Motion,
    radius: f64,
    trailing: Option<(SceneBounds, usize)>,
}

impl SecondaryView {
    pub(super) fn new(mesh: &SceneMesh, weighted: usize, trailing: usize, motion: Motion) -> Self {
        // Remote rigid accessories (e.g. the inactive probe) would turn
        // the entire character into a 100m sphere. Partition by triangles,
        // never by individual vertices. Mixed faces stay in the core.
        let pos = |i: u32| Vec3::from(mesh.vertices()[i as usize].position);
        let mut radius2 = 0.0_f32;
        let mut min = Vec3::INFINITY;
        let mut max = Vec3::NEG_INFINITY;
        for tri in mesh.indices().chunks_exact(3) {
            let points = [pos(tri[0]), pos(tri[1]), pos(tri[2])];
            let r2 = points.iter().map(|p| p.length_squared()).fold(0., f32::max);
            if r2 > 16. && tri.iter().all(|&i| i as usize >= weighted) {
                for p in points {
                    min = min.min(p);
                    max = max.max(p);
                }
            } else {
                radius2 = radius2.max(r2);
            }
        }
        let trailing = min
            .is_finite()
            .then_some((SceneBounds { min, max }, trailing));
        Self {
            motion,
            radius: f64::from(radius2).sqrt(),
            trailing,
        }
    }

    pub(super) fn visible(
        &self,
        palette: &[Mat4],
        controls: &[[f32; 4]],
        mvp: Mat4,
        size: [u32; 2],
    ) -> bool {
        if VisibilityMode::configured() == VisibilityMode::Off {
            return true;
        }
        let core = self
            .motion
            .skinned(self.radius, palette, Vec3::ZERO, controls);
        if core.project(mvp, size).is_some() {
            return true;
        }
        let Some((bounds, joint)) = self.trailing else {
            return false;
        };
        let Some(matrix) = palette.get(joint) else {
            return true;
        };
        let (_, rotation, translation) = matrix.to_scale_rotation_translation();
        let linear = glam::Mat3::from_quat(rotation.normalize());
        let center = linear * ((bounds.min + bounds.max) * 0.5) + translation;
        let radius = linear.abs() * ((bounds.max - bounds.min) * 0.5);
        let scale = 1.
            + bounds.min.abs().max(bounds.max.abs()).max_element()
            + translation.abs().max_element();
        let pad = Vec3::splat(0.002 * scale + 1.002 * self.motion.expansion(controls) as f32);
        SceneBounds {
            min: center - radius - pad,
            max: center + radius + pad,
        }
        .project(mvp, size)
        .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_render::SceneVertex;

    fn layer(start: Vec3) -> [SceneVertex; 3] {
        [Vec3::ZERO, Vec3::X, Vec3::Y].map(|v| SceneVertex {
            position: (start + 0.05 * v).to_array(),
            color: [0.4; 4],
            uv: [0.; 2],
        })
    }

    #[test]
    fn rigid_accessory_is_tested_independently_in_its_current_pose() {
        let body = layer(Vec3::Z * 0.5);
        let probe = layer(Vec3::Z * 0.5 + Vec3::X * 100.);
        let mesh = SceneMesh::new([body, probe].concat(), (0..6).collect()).unwrap();
        let view = SecondaryView::new(&mesh, 3, 1, Motion::new(&[0; 7], &[]));
        let visible = |eye: Vec3, pose: Mat4| {
            view.visible(
                &[Mat4::IDENTITY, pose],
                &[],
                Mat4::from_translation(-eye),
                [640, 480],
            )
        };
        assert!(visible(Vec3::ZERO, Mat4::IDENTITY));
        assert!(visible(Vec3::X * 100., Mat4::IDENTITY));
        let yaw = Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        assert!(visible(Vec3::Y * 100., yaw));
        if VisibilityMode::configured() != VisibilityMode::Off {
            assert!(!visible(Vec3::X * 100., yaw));
            assert!(!visible(Vec3::X * 50., Mat4::IDENTITY));
        }
    }

    #[test]
    fn unknown_extents_disable_rejection() {
        let mesh = SceneMesh::new(layer(Vec3::ZERO).to_vec(), vec![0, 1, 2]).unwrap();
        let mvp = Mat4::from_translation(Vec3::X * 50.);
        let malformed = SecondaryView::new(&mesh, 3, 0, Motion::new(&[0, 0, 2, 2], &[]));
        assert!(malformed.visible(&[Mat4::IDENTITY], &[], mvp, [640, 480]));
        let view = SecondaryView::new(&mesh, 3, 0, Motion::new(&[0; 4], &[]));
        assert!(view.visible(&[Mat4::IDENTITY], &[[f32::NAN; 4]], mvp, [640, 480]));
        assert!(view.visible(&[Mat4::NAN], &[], mvp, [640, 480]));
    }

    #[test]
    fn signed_physical_weights_and_hemisphere_blend_expand_shell() {
        let weights = [
            SurfaceDeformationWeight {
                control: 0,
                weight: 2.,
            },
            SurfaceDeformationWeight {
                control: 1,
                weight: -1.,
            },
        ];
        let motion = Motion::new(&[0, 2, 2, 2], &weights);
        let rest = SceneMesh::new(layer(Vec3::X).to_vec(), vec![0, 1, 2]).unwrap();
        let pose = [Mat4::from_translation(Vec3::Y * 0.5)];
        let domain = motion.shell(
            &rest,
            &pose,
            Vec3::X,
            &[[1., 0., 0., 0.], [-1., 0., 0., 0.]],
        );
        assert!(domain.min.x < 1. - 6. && domain.max.x > 1. + 6.);
        assert!(domain.min.y < -6. && domain.max.y > 6.);
    }
}
