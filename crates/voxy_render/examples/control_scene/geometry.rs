use super::*;
use std::f32::consts::{PI, TAU};

// A shared domain with both endpoints at the seam. The coarse grid samples
// every other meridian and parallel. The linear interpolation bound over each
// coarse cell is below .024 object units (sum of two parameter steps squared,
// divided by 8, plus their mixed term and floating-point slack).
pub fn globe() -> Result<(SceneMesh, LodIndexSet)> {
    let mut v = Vec::new();
    for y in 0..=32 {
        let lat = (y as f32 / 32. - 0.5) * PI;
        for x in 0..=64 {
            let lon = x as f32 / 64. * TAU;
            v.push(SceneVertex {
                position: [lon.sin() * lat.cos(), lat.sin(), lon.cos() * lat.cos()],
                uv: [x as f32 / 64., y as f32 / 32.],
                color: [1.; 4],
            });
        }
    }
    let indices = |s: u32| {
        let mut indices = Vec::new();
        for y in (0..32).step_by(s as usize) {
            for x in (0..64).step_by(s as usize) {
                let a = y * 65 + x;
                let b = a + s;
                let c = a + 65 * s;
                let d = c + s;
                indices.extend([a, b, c, b, d, c]);
            }
        }
        indices
    };
    let fine = indices(1);
    let lod = LodIndexSet::new(v.len(), vec![(0., fine.clone()), (0.024, indices(2))])
        .map_err(lod_error)?;
    let normals = v.iter().map(|v| v.position).collect();
    Ok((SceneMesh::new(v, fine)?.with_normals(normals)?, lod))
}

pub fn pennant() -> Result<SkinnedMesh> {
    let mut v = Vec::new();
    let mut indices = Vec::new();
    for i in 0..=32u32 {
        let t = i as f32 / 32.;
        let b = (t * 65535.).round() as u16;
        for side in [-1., 1.] {
            v.push(SkinnedVertex {
                position: [side * (0.48 - 0.25 * t), 2.5 * t, 0.],
                normal: [0., 0., 1.],
                uv: [f32::midpoint(side, 1.), t],
                joints: [0, 1, 0, 0],
                weights: [65535 - b, b, 0, 0],
            });
        }
        if i < 32 {
            let a = i * 2;
            indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }
    Ok(SkinnedMesh::new(v, indices, 2)?)
}

pub fn camera(phase: f32) -> SceneCamera {
    SceneCamera {
        eye: Vec3::new(1.5 * phase.sin(), 3.3, 9. + phase.cos()),
        target: Vec3::new(0., 1., -1.),
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 0.69,
            aspect: 16. / 9.,
            near: 0.1,
            far: 60.,
        },
    }
}

pub fn lights(enabled: bool) -> ShadowSettings {
    ShadowSettings {
        light_from_world: glam::camera::rh::proj::directx::perspective(1.65, 1., 0.2, 35.)
            * glam::camera::rh::view::look_at_mat4(LIGHT, Vec3::ZERO, Vec3::Y),
        bias: 0.0005,
        filter: ShadowFilter::Pcf3x3,
        enabled,
    }
}

pub fn markers() -> Vec<(Vec3, f32)> {
    (-32..=32)
        .flat_map(|x| {
            (-2..=2).map(move |row| {
                (
                    Vec3::new(
                        x as f32 * 0.47,
                        1.8 + 0.32 * row as f32 + (x as f32 * 0.35).cos() * 0.5,
                        -4. + 0.12 * row as f32,
                    ),
                    0.14,
                )
            })
        })
        .collect()
}

// Independent conservative oracle. A box enclosing each quad must
// lie beyond at least one homogeneous clip plane before we can reject it.
pub fn check_oracle(camera: SceneCamera, spheres: &[(Vec3, f32)], visible: &[usize]) -> Result<()> {
    let vp = camera.view_projection()?.as_dmat4();
    for (i, &(center, radius)) in spheres.iter().enumerate() {
        if visible.contains(&i) {
            continue;
        }
        // The actual marker quad has half-width .078 in x and y.
        let mut outside = [true; 6];
        for mask in 0..8 {
            let corner = glam::DVec3::from_array(
                [0, 1, 2].map(|a| if mask & (1 << a) == 0 { -1. } else { 1. }),
            );
            let [x, y, z, w] = (vp * (center.as_dvec3() + corner * 0.078).extend(1.)).to_array();
            for (flag, d) in outside
                .iter_mut()
                .zip([w + x, w - x, w + y, w - y, z, w - z])
            {
                *flag &= d < -1e-6;
            }
        }
        if radius < 0.078 * 2f32.sqrt() || !outside.contains(&true) {
            return Err(format!("unproven cull {i}").into());
        }
    }
    Ok(())
}
