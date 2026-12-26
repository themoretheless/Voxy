//! Reverse-Z perspective shadow receivers. A caster can be outside the
//! camera yet project onto any point of the frustum along a sunlight ray.
use super::{ClipVolume, DVec2, DVec4, Mat4};
use glam::DMat4;

fn corners(inverse: DMat4, light: DMat4) -> Option<([DVec2; 8], f64)> {
    let mut xy = [DVec2::ZERO; 8];
    let mut peak = DVec4::ZERO;
    let mut min_w = f64::INFINITY;
    for (i, point) in xy.iter_mut().enumerate() {
        let corner = DVec4::new(
            if i & 1 == 0 { -1. } else { 1. },
            if i & 2 == 0 { -1. } else { 1. },
            if i < 4 { 0. } else { 1. },
            1.,
        );
        let p = inverse * corner;
        if !p.is_finite() || p.w < 1e-5 {
            return None;
        }
        let world = p / p.w;
        min_w = min_w.min(p.w);
        peak = peak.max(world.abs());
        let projected = light * world;
        *point = DVec2::new(projected.x, projected.y);
    }
    // xyz/w extrema and minimum w occur at corners of this positive-w
    // frustum. They need not occur at the same corner. Bound both
    // independently before propagating the shader division error.
    // w = w_far(x,y) + z * inverse.z_axis.w with positive terms.
    // Bound z/w by 1 / inverse.z_axis.w instead of charging the near
    // numerator at far-plane depth.
    let base = inverse.x_axis.abs() + inverse.y_axis.abs() + inverse.w_axis.abs();
    if base.w > 64. * min_w {
        return None;
    }
    let eps = 64. * f64::from(f32::EPSILON);
    let relative = (base / min_w + inverse.z_axis.abs() / inverse.z_axis.w) * eps;
    let error = (relative + peak * relative.w) / (1. - relative.w) + peak * eps;
    let round = |i| light.row(i).abs().dot(error);
    let margin = round(0).hypot(round(1));
    if !margin.is_finite() || margin > 0.1 || xy.iter().any(|p| !p.is_finite()) {
        return None;
    }
    Some((xy, margin))
}

fn axes(points: &[DVec2; 8]) -> [DVec2; 6] {
    // Two far-plane axes, plus the two silhouette edges reaching
    // towards the eye. Any directions are safe: bounds below use all
    // corners from both inverses, even if the silhouette is degenerate.
    let a = (points[1] - points[0]).perp().normalize_or_zero();
    let b = (points[2] - points[0]).perp().normalize_or_zero();
    let mut result = [a, -a, b, -b, DVec2::ZERO, DVec2::ZERO];
    let mut used = 4;
    for i in 0..4 {
        let n = (points[i + 4] - points[i]).perp().normalize_or_zero();
        for d in [n, -n] {
            if points.iter().all(|&p| d.dot(p - points[i]) <= 1e-8) {
                result[used] = d;
                used += 1;
                if used == result.len() {
                    return result;
                }
                break;
            }
        }
    }
    result
}

pub(super) fn receivers(camera: Mat4, shadow: Mat4, size: u32) -> Option<ClipVolume> {
    let inv = camera.as_dmat4().inverse();
    let shader = camera.inverse().as_dmat4();
    let light = shadow.as_dmat4();
    // Inverted or unbounded projections and badly conditioned floating
    // origins retain the entire light volume.
    if !light.is_finite()
        || inv.z_axis.w <= 0.
        || shader.z_axis.w <= 0.
        || (camera.as_dmat4() * inv - DMat4::IDENTITY)
            .to_cols_array()
            .iter()
            .any(|v| v.abs() > 1e-8)
    {
        return None;
    }
    let (a, err_a) = corners(inv, light)?;
    let (b, err_b) = corners(shader, light)?;
    let planes = axes(&a).map(|axis| {
        let support = a
            .iter()
            .chain(&b)
            .map(|&v| axis.dot(v))
            .fold(f64::NEG_INFINITY, f64::max);
        let band = axis.abs().element_sum() * 8. / f64::from(size) + err_a.max(err_b) + 0.001;
        let row = light.row(0) * axis.x + light.row(1) * axis.y;
        let mag = light.row(0).abs() * axis.x.abs() + light.row(1).abs() * axis.y.abs();
        (DVec4::W * (support + band) - row, mag)
    });
    Some(ClipVolume { planes })
}

#[cfg(test)]
mod tests {
    use super::super::{ArchiveInstance, PlantBounds};
    use super::*;
    use glam::camera::rh::{
        proj::directx::{orthographic, perspective},
        view::look_at_mat4,
    };
    use glam::{DVec3, Vec3, Vec4};

    #[test]
    fn every_visible_receiver_keeps_casting_rays_even_behind_camera() {
        let sun = Vec3::new(0.42, 0.82, 0.38).normalize();
        let light = orthographic(-300., 300., -300., 300., 0.1, 1200.)
            * look_at_mat4(sun * 600., Vec3::ZERO, Vec3::Y);
        let bound = |p| {
            PlantBounds::transformed(
                Some((DVec3::ZERO, DVec3::ZERO)),
                &ArchiveInstance::new(Mat4::from_translation(p)),
            )
            .unwrap()
        };
        let mut clipped = 0;
        for k in 0..12 {
            let (s, c) = (k as f32 * 0.52).sin_cos();
            let eye = Vec3::new(c, 0.45, s) * 25.;
            let camera = perspective(1.2, 1.7, 512., 0.05) * look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
            let volume = ClipVolume::shadow_receivers(camera, light, 4096).unwrap();
            let inverse = camera.inverse();
            for x in [-1., 0., 1.] {
                for y in [-1., 0., 1.] {
                    for z in [0., 0.0001, 0.01, 0.5, 1.] {
                        let world = inverse * Vec4::new(x, y, z, 1.);
                        let p = world.truncate() / world.w;
                        for d in [-50., 0., 50., 400.] {
                            assert!(volume.intersects(bound(p + sun * d)));
                        }
                    }
                }
            }
            clipped += usize::from(!volume.intersects(bound(eye * 12.)));
        }
        assert!(clipped > 0);
        assert!(ClipVolume::shadow_receivers(Mat4::ZERO, light, 4096).is_none());
        assert!(ClipVolume::shadow_receivers(Mat4::IDENTITY, light, 0).is_none());
    }
}
