//! Eye pigmentation in bind coordinates, separate from lighting and gaze.
use glam::{Vec2, Vec3};

pub const MATERIAL_SHADER: &str = include_str!("female_material.wgsl");

pub const SURFACE_SHADER: &str = include_str!("female_eye_surface.wgsl");

/// Independent material texture: no eye texels are written into the skin/hair atlas.
pub fn material_atlas() -> &'static voxy_model::eye::Rgba8Image {
    use voxy_model::eye::{EyeConfig, Rgba8Image, generate};
    static ATLAS: std::sync::OnceLock<Rgba8Image> = std::sync::OnceLock::new();
    ATLAS.get_or_init(|| {
        let eye = generate(&EyeConfig {
            seed: 42,
            texture_size: 512,
            ..EyeConfig::default()
        })
        .expect("default character eye maps are valid");
        let mut pixels = vec![0_u8; 1536 * 1024 * 4];
        let mut copy = |x0: usize, y0: usize, source: &Rgba8Image| {
            for y in 0..source.height() as usize {
                let src = y * source.width() as usize * 4;
                let dst = ((y0 + y) * 1536 + x0) * 4;
                let len = source.width() as usize * 4;
                pixels[dst..dst + len].copy_from_slice(&source.as_raw()[src..src + len]);
            }
        };
        for (panel, source) in [
            &eye.textures.iris_color,
            &eye.textures.iris_normal,
            &eye.textures.iris_orm,
        ]
        .into_iter()
        .enumerate()
        {
            copy(panel * 512, 0, source);
        }
        for (panel, source) in [
            &eye.textures.sclera_color,
            &eye.textures.sclera_normal,
            &eye.textures.sclera_orm,
        ]
        .into_iter()
        .enumerate()
        {
            copy(panel * 512, 512, source);
        }
        // The eye is opaque. Iris colour textures use zero alpha outside their
        // circular pigment disk; that mask must not discard the sclera through
        // the shared material's early alpha test.
        for pixel in pixels.chunks_exact_mut(4) {
            pixel[3] = 255;
        }
        Rgba8Image::from_raw(1536, 1024, pixels).expect("character eye atlas dimensions")
    })
}

/// Split only legacy globe triangles. Vertex IDs and all deformation streams stay aligned.
pub fn partition_globes(
    mesh: &voxy_render::SceneMesh,
) -> Result<(voxy_render::SceneMesh, voxy_render::SceneMesh), voxy_render::SceneError> {
    let mut body = Vec::new();
    let mut eyes = Vec::new();
    for triangle in mesh.indices().chunks_exact(3) {
        let target = if is_globe_triangle(mesh, triangle) {
            &mut eyes
        } else {
            &mut body
        };
        target.extend_from_slice(triangle);
    }
    let build = |indices| {
        let mut split = voxy_render::SceneMesh::new(mesh.vertices().to_vec(), indices)?;
        if let Some(coordinates) = mesh.explicit_material_coordinates() {
            split = split.with_material_coordinates(coordinates.to_vec())?;
        }
        if let Some(normals) = mesh.authored_normals() {
            split = split.with_normals(normals.to_vec())?;
        }
        Ok(split)
    };
    Ok((build(body)?, build(eyes)?))
}

/// `indices` of `mesh` without the legacy globe triangles, for hosts that draw
/// generated eyes from an index partition of the character mesh.
#[must_use]
pub fn without_globes(mesh: &voxy_render::SceneMesh, indices: &[u32]) -> Vec<u32> {
    indices
        .chunks_exact(3)
        .filter(|triangle| !is_globe_triangle(mesh, triangle))
        .flatten()
        .copied()
        .collect()
}

fn is_globe_triangle(mesh: &voxy_render::SceneMesh, triangle: &[u32]) -> bool {
    triangle
        .iter()
        .all(|&index| is_eye_uv(mesh.vertices()[index as usize].uv))
}

pub fn center(x: f32) -> Vec3 {
    if x > 0. {
        Vec3::new(0.032_892_3, 0.712_416, 0.121_601)
    } else {
        Vec3::new(-0.032_848_5, 0.712_416, 0.121_413)
    }
}
pub fn uv(point: Vec3) -> [f32; 2] {
    let mut offset = point - center(point.x);
    if offset.z < 0. {
        // Keep the same material/normal encoding across the equator. Posterior
        // coordinates remain in the sclera annulus instead of the pupil/iris.
        let projected = Vec2::new(offset.x, offset.y);
        if projected.length() < 0.007 {
            let direction = projected.try_normalize().unwrap_or(Vec2::X);
            offset.x = direction.x * 0.007;
            offset.y = direction.y * 0.007;
        }
    }
    [
        0.1 + 0.2 * ((offset.x / 0.024) + 0.5).clamp(0., 1.),
        0.004 + 0.04 * (0.5 - offset.y / 0.024).clamp(0., 1.),
    ]
}
pub fn is_eye_uv(uv: [f32; 2]) -> bool {
    (0.1..=0.3).contains(&uv[0]) && (0.004..=0.044).contains(&uv[1])
}
fn smooth(a: f32, b: f32, value: f32) -> f32 {
    let t = ((value - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn scleral_pigment(p: Vec2) -> Vec3 {
    let radius = p.length();
    let angle = p.y.atan2(p.x);
    let mut vessels: f32 = 0.;
    for branch in 0..9 {
        let phase = branch as f32 * 2.399963;
        let axis = phase + 0.09 * (radius * 950. + phase).sin();
        let wrapped = (angle - axis).sin().atan2((angle - axis).cos());
        let main = 1. - smooth(0.000045, 0.00016, wrapped.abs() * radius);
        let split_axis = axis + 0.12 * smooth(0.0072, 0.0095, radius);
        let split = (angle - split_axis).sin().atan2((angle - split_axis).cos());
        let fork =
            (1. - smooth(0.000025, 0.00011, split.abs() * radius)) * smooth(0.0073, 0.0082, radius);
        vessels = vessels.max(main.max(fork) * smooth(0.0063, 0.008, radius));
    }
    Vec3::new(0.78, 0.79, 0.75).lerp(Vec3::new(0.78, 0.30, 0.28), vessels * 0.08)
}
pub fn pigment(uv: Vec2) -> Vec3 {
    let p = Vec2::new((uv.x - 0.1) / 0.2 - 0.5, 0.5 - (uv.y - 0.004) / 0.04) * 0.024;
    let radius = p.length();
    let sclera = scleral_pigment(p);
    if radius > 0.0059 {
        return sclera;
    }
    let angle = p.y.atan2(p.x);
    // Integer angular frequencies close at atan2's seam. Unequal phases and
    // radial warping break the mechanically repeated spiral pattern.
    let warp = 0.055 * (angle * 7. + 1.7).sin() + 0.028 * (angle * 13. - 0.8).sin();
    let theta = angle + warp * smooth(0.002, 0.0055, radius);
    let bundle_a = 0.45
        + 0.55
            * smooth(
                -0.65,
                0.75,
                (radius * 4100. + (angle * 17.).sin() * 2.3).sin(),
            );
    let bundle_b = 0.35
        + 0.65
            * smooth(
                -0.7,
                0.8,
                (radius * 5700. + (angle * 29. + 1.1).sin() * 1.8).sin(),
            );
    let fibers = (0.5
        + 0.19 * bundle_a * (theta * 79. + 0.7 * (radius * 1800.).sin()).sin()
        + 0.13 * bundle_b * (theta * 137. + 2.1).sin()
        + 0.09 * (theta * 43. - radius * 900. + 0.3).sin()
        + 0.07 * (theta * 19. + 1.9).sin()
        + 0.08 * (angle * 5. + radius * 1300.).sin())
    .clamp(0., 1.);
    let iris = Vec3::new(0.075, 0.12, 0.065).lerp(Vec3::new(0.25, 0.285, 0.155), fibers);
    let collarette =
        0.0028 + 0.00018 * (angle * 11. + 0.4).sin() + 0.00009 * (angle * 23. - 1.2).sin();
    let inner = smooth(collarette - 0.00045, collarette + 0.00035, radius);
    let warm = Vec3::new(0.17, 0.13, 0.055) * (0.7 + 0.6 * fibers);
    let iris = warm.lerp(iris, inner);
    let crypts = smooth(0.84, 0.98, 0.5 + 0.5 * (angle * 31. + 1.1).sin())
        * (1. - smooth(0.00008, 0.0005, (radius - collarette).abs()));
    let iris = iris * (1. - 0.45 * crypts);
    let ring = smooth(0.00505, 0.0056, radius);
    let iris = iris.lerp(Vec3::new(0.025, 0.039, 0.026), ring * 0.9);
    let color = iris.lerp(sclera, smooth(0.0055, 0.0059, radius));
    Vec3::new(0.0015, 0.002, 0.0025).lerp(color, smooth(0.0019, 0.00215, radius))
}
/// Refine the globe before animation so vertex ray visibility has finer support.
pub fn refined_globe(mesh: &voxy_render::SceneMesh) -> (Vec<voxy_render::SceneVertex>, Vec<u32>) {
    let mut vertices = mesh.vertices().to_vec();
    let mut indices = mesh.indices().to_vec();
    let origin = center(vertices[0].position[0]);
    // The inherited globe is the eyelid-fitting outer surface. Replace only its
    // anterior cap with the anatomical 7.8 mm corneal sphere. This keeps the
    // original rig/gaze path and depth-tested lid contact without a second
    // transparent draw that could paint over the iris.
    let anatomy = voxy_model::eye::EyeAnatomy::default();
    let cornea_center = anatomy.cornea_center_z_m();
    for vertex in &mut vertices {
        let offset = Vec3::from_array(vertex.position) - origin;
        let radial = offset.truncate().length();
        let blend = 1. - smooth(0.00535, 0.00675, radial);
        let mut normal = offset.normalize();
        if offset.z > 0. && blend > 0. {
            let cornea_z = cornea_center
                + (anatomy.cornea_radius_mm.powi(2) * 1e-6 - offset.x.powi(2) - offset.y.powi(2))
                    .max(0.)
                    .sqrt();
            vertex.position = (origin
                + Vec3::new(
                    offset.x,
                    offset.y,
                    offset.z.mul_add(1. - blend, cornea_z * blend),
                ))
            .to_array();
            let cornea_normal = Vec3::new(offset.x, offset.y, cornea_z - cornea_center)
                / (anatomy.cornea_radius_mm * 0.001);
            normal = normal.lerp(cornea_normal, blend).normalize();
        }
        // OBJ vertices have no useful RGB normals. Encode the complete smooth
        // globe, not only the corneal cap, before the gaze transform consumes it.
        vertex.color[..3].copy_from_slice(&(normal * 0.5 + Vec3::splat(0.5)).to_array());
    }
    for _ in 0..2 {
        let mut edges = std::collections::HashMap::new();
        let mut refined = Vec::with_capacity(indices.len() * 4);
        for triangle in indices.chunks_exact(3) {
            let mut midpoint = |a: u32, b: u32| {
                let key = (a.min(b), a.max(b));
                *edges.entry(key).or_insert_with(|| {
                    let va = vertices[a as usize];
                    let vb = vertices[b as usize];
                    let pa = Vec3::from_array(va.position) - origin;
                    let pb = Vec3::from_array(vb.position) - origin;
                    let radius = 0.5 * (pa.length() + pb.length());
                    let direction = (pa + pb).try_normalize().unwrap_or(Vec3::Z);
                    let mut point = origin + direction * radius;
                    let offset = point - origin;
                    let radial = offset.truncate().length();
                    let blend = 1. - smooth(0.00535, 0.00675, radial);
                    if offset.z > 0. && blend > 0. {
                        let cornea_z = cornea_center
                            + (anatomy.cornea_radius_mm.powi(2) * 1e-6
                                - offset.x.powi(2)
                                - offset.y.powi(2))
                            .max(0.)
                            .sqrt();
                        point.z = origin.z + offset.z.mul_add(1. - blend, cornea_z * blend);
                    }
                    let normal_offset = point - origin;
                    let mut normal = normal_offset.normalize();
                    if normal_offset.z > 0. && blend > 0. {
                        let cornea_normal = Vec3::new(
                            normal_offset.x,
                            normal_offset.y,
                            point.z - origin.z - cornea_center,
                        ) / (anatomy.cornea_radius_mm * 0.001);
                        normal = normal.lerp(cornea_normal, blend).normalize();
                    }
                    let mut color = va.color;
                    color[..3].copy_from_slice(&(normal * 0.5 + Vec3::splat(0.5)).to_array());
                    let index = u32::try_from(vertices.len()).expect("eye vertices");
                    vertices.push(voxy_render::SceneVertex {
                        position: point.to_array(),
                        uv: uv(point),
                        color,
                    });
                    index
                })
            };
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]];
            let ab = midpoint(a, b);
            let bc = midpoint(b, c);
            let ca = midpoint(c, a);
            refined.extend([a, ab, ca, ab, b, bc, ca, bc, c, ab, bc, ca]);
        }
        indices = refined;
    }
    (vertices, indices)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_material_has_an_independent_atlas() {
        let atlas = material_atlas();
        assert_eq!((atlas.width(), atlas.height()), (1536, 1024));
        assert!(atlas.as_raw().chunks_exact(4).all(|pixel| pixel[3] == 255));
        assert!(
            atlas
                .as_raw()
                .chunks_exact(4)
                .any(|pixel| pixel != [255; 4])
        );
        let pixel = |x: usize, y: usize| {
            let offset = (y * atlas.width() as usize + x) * 4;
            &atlas.as_raw()[offset..offset + 4]
        };
        // The lower iris must not be overwritten by the scleral panel.
        assert_ne!(pixel(256, 384), pixel(256, 512 + 128));
        assert!(pixel(256, 384)[1] > pixel(256, 384)[0]);
    }
    #[test]
    fn index_partitions_lose_only_whole_globe_triangles() {
        let vertex = |uv| voxy_render::SceneVertex {
            position: [0.; 3],
            uv,
            color: [1.; 4],
        };
        let mesh = voxy_render::SceneMesh::new(
            vec![
                vertex([0.2, 0.02]),
                vertex([0.2, 0.03]),
                vertex([0.25, 0.02]),
                vertex([0.6, 0.5]),
            ],
            vec![0, 1, 2, 0, 1, 3, 3, 1, 0],
        )
        .unwrap();
        assert_eq!(
            without_globes(&mesh, mesh.indices()),
            [0, 1, 3, 3, 1, 0],
            "only the triangle with every vertex on the globe atlas goes"
        );
        assert_eq!(without_globes(&mesh, &[0, 1, 2]), [] as [u32; 0]);
        assert_eq!(
            partition_globes(&mesh).unwrap().0.indices(),
            without_globes(&mesh, mesh.indices())
        );
    }
    #[test]
    fn equator_keeps_a_single_material_and_continuous_sclera_coordinates() {
        let center = center(1.);
        let front = uv(center + Vec3::new(0.009, 0.004, 0.000001));
        let rear = uv(center + Vec3::new(0.009, 0.004, -0.000001));
        assert!(is_eye_uv(front) && is_eye_uv(rear));
        assert!(Vec2::from_array(front).distance(Vec2::from_array(rear)) < 1e-6);
        assert!(pigment(Vec2::from_array(front)).min_element() > 0.7);
    }
    #[test]
    fn refinement_matches_anatomy_and_preserves_valid_topology() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/eye-l.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let (vertices, indices) = refined_globe(&asset.mesh);
        assert_eq!(indices.len(), asset.mesh.indices().len() * 16);
        assert!(indices.iter().all(|&i| (i as usize) < vertices.len()));
        let origin = center(vertices[0].position[0]);
        let radii: Vec<_> = asset
            .mesh
            .vertices()
            .iter()
            .map(|v| Vec3::from_array(v.position).distance(origin))
            .collect();
        let min = radii.iter().copied().fold(f32::INFINITY, f32::min);
        let max = radii.iter().copied().fold(0., f32::max);
        let anatomy = voxy_model::eye::EyeAnatomy::default();
        let cornea_center = anatomy.cornea_center_z_m();
        assert!(vertices.iter().all(|v| {
            let offset = Vec3::from_array(v.position) - origin;
            let r = offset.length();
            let radial = offset.truncate().length();
            let normal = Vec3::from_array(v.color[..3].try_into().unwrap()) * 2.0 - Vec3::ONE;
            let valid = r.is_finite() && (normal.length() - 1.0).abs() < 1e-5;
            if offset.z > 0.0 && radial < 0.00535 {
                let expected_z = cornea_center
                    + (anatomy.cornea_radius_mm.powi(2) * 1e-6
                        - offset.x.powi(2)
                        - offset.y.powi(2))
                    .sqrt();
                valid && (offset.z - expected_z).abs() < 2e-6
            } else if offset.z <= 0.0 || radial > 0.00675 {
                valid && r >= min - 1e-6 && r <= max + 1e-6
            } else {
                // The intervening annulus deliberately blends two different spheres.
                valid
            }
        }));
    }
    #[test]
    fn fibers_close_across_angular_seam() {
        for radius in [0.0024, 0.003, 0.004, 0.0052] {
            let sample = |y: f32| {
                pigment(Vec2::new(
                    0.2 - 0.2 * radius / 0.024,
                    0.024 - 0.04 * y / 0.024,
                ))
            };
            assert!(sample(1e-8).distance(sample(-1e-8)) < 0.001);
        }
    }
    #[test]
    fn pupil_iris_and_sclera_have_distinct_materials() {
        let coordinates = |x: f32| Vec2::new(0.2 + 0.2 * x / 0.024, 0.024);
        let pupil = pigment(coordinates(0.));
        let iris = pigment(coordinates(0.004));
        let sclera = pigment(coordinates(0.009));
        assert!(pupil.max_element() < 0.01);
        assert!(iris.max_element() > 0.05 && iris.max_element() < 0.4);
        assert!(sclera.min_element() > 0.7);
        assert!(is_eye_uv(uv(center(1.) + Vec3::Z * 0.012)));
        let posterior = uv(center(1.) - Vec3::Z * 0.012);
        assert!(is_eye_uv(posterior));
        assert!(pigment(Vec2::from_array(posterior)).min_element() > 0.7);
        assert!(!is_eye_uv([0., 0.]));
        assert!(!is_eye_uv([0.5, 0.5]));
        let dark = pupil_diameter_mm(0.01);
        let bright = pupil_diameter_mm(1000.0);
        assert!(dark > bright && bright >= 1.8 && dark <= 8.0);
        assert!(saccade_peak_angular_velocity_deg_s(15.0) > 300.0);
        assert!((minimum_jerk_saccade_progress(0.5) - 0.5).abs() < 1e-6);
    }
}

/// Computes the peak human saccadic angular velocity in degrees/second from saccade
/// amplitude `amplitude_deg` using Bahill's main-sequence saturating exponential
/// $\omega_{\max} = V_{\text{sat}} (1 - \exp(-A / A_0))$.
#[must_use]
pub fn saccade_peak_angular_velocity_deg_s(amplitude_deg: f32) -> f32 {
    if !amplitude_deg.is_finite() || amplitude_deg <= 0.0 {
        return 0.0;
    }
    let a = amplitude_deg.clamp(0.0, 90.0);
    750.0 * (1.0 - (-a / 16.0).exp())
}

/// Evaluates the normalized minimum-jerk trajectory progress $10 u^3 - 15 u^4 + 6 u^5 \in [0, 1]$
/// for saccadic eye rotation at normalized phase $u \in [0, 1]$.
#[must_use]
pub fn minimum_jerk_saccade_progress(phase: f32) -> f32 {
    if !phase.is_finite() {
        return 0.0;
    }
    let u = phase.clamp(0.0, 1.0);
    u * u * u * (10.0 + u * (-15.0 + 6.0 * u))
}

/// Computes the physiological human pupil diameter in millimeters (`1.8..=8.0 mm`) as a
/// function of adapting luminance `luminance_cd_m2` ($\text{cd/m}^2$) using the Stanley–Davies /
/// Watson–Yellott pupillary light reflex formula.
#[must_use]
pub fn pupil_diameter_mm(luminance_cd_m2: f32) -> f32 {
    if !luminance_cd_m2.is_finite() || luminance_cd_m2 <= 0.0 {
        return 7.75;
    }
    // Field diameter a = 10 deg -> corneal flux density F = L * a = 10 * L
    let f = (luminance_cd_m2 * 10.0).clamp(1e-4, 1e6);
    let x = (f / 846.0).powf(0.41);
    let d = 7.75 - 5.75 * (x / (x + 2.0));
    d.clamp(1.8, 8.0)
}
