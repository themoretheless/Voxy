//! Lash, oral and dental appendage geometry for the detailed face.
use super::*;

/// Eight spans and a stable cross-section frame resolve the curled silhouette.
#[expect(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
pub(super) fn curved_lash(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    root: Vec3,
    direction: Vec3,
    bend: Vec3,
    contact: Option<(&physics::hair::TriangleMesh, Vec3, &[[f64; 3]])>,
    radius: f32,
    color: [f32; 4],
) {
    let base = u32::try_from(vertices.len()).expect("lash vertex count");
    const SPANS: u32 = 16;
    const SIDES: u32 = 6;
    let mut points: Vec<_> = (0..=SPANS)
        .map(|row| {
            let t = row as f32 / SPANS as f32;
            root + direction * t + bend * (4. * t * (1. - t))
        })
        .collect();
    let mut corrected = false;
    if let Some((skin, forward, normals)) = contact {
        let trace = (root.x + 0.021336).abs() < 0.00005
            && std::env::var("VOXY_FACE_DIAGNOSTIC_LASH_CONTACT_TRACE").as_deref() == Ok("1");
        for pass in 0..3 {
            let mut moved = false;
            for row in 1..points.len() {
                let point = points[row];
                let t = row as f32 / SPANS as f32;
                let clearance = radius * (0.04 + 0.96 * (1. - t).powf(0.65)) + 0.00001;
                let query = point.to_array().map(f64::from);
                let nearest = if normals.is_empty() {
                    skin.closest_surface(query)
                } else {
                    skin.closest_surface_interpolated(query, normals)
                };
                if let Ok((surface, normal)) = nearest {
                    let surface = Vec3::from_array(surface.map(|v| v as f32));
                    let mut normal = Vec3::from_array(normal.map(|v| v as f32));
                    if normal.dot(forward) < 0. {
                        normal = -normal;
                    }
                    let delta = point - surface;
                    let gap = delta.dot(normal);
                    if trace {
                        eprintln!(
                            "LASH CONTACT TRACE pass={pass} row={row} query={point:?} surface={surface:?} normal={normal:?} distance={} gap={gap}",
                            delta.length()
                        );
                    }
                    if delta.length() < 0.002 && gap < clearance {
                        let correction = normal * (clearance - gap).min(0.0005);
                        // A contact bends a neighborhood instead of one isolated ring.
                        // The root remains fixed, including for contacts near it.
                        for (neighbor, position) in points.iter_mut().enumerate().skip(1) {
                            let distance = neighbor as f32 - row as f32;
                            let weight = (-distance * distance / 8.).exp()
                                * (neighbor as f32 / row as f32).min(1.);
                            *position += correction * weight;
                        }
                        corrected = true;
                        moved = true;
                    }
                }
            }
            // A static contact query cannot change on an identical next pass.
            if !moved {
                break;
            }
        }
    }
    if let Some((skin, forward, _)) = contact {
        for _ in 0..6 {
            let mut moved = false;
            for span in 0..SPANS as usize {
                let t = span as f32 / SPANS as f32;
                let clearance = radius * (0.04 + 0.96 * (1. - t).powf(0.65)) + 0.00001;
                if let Ok(Some((fraction, correction))) = skin.capsule_contact(
                    points[span].to_array().map(f64::from),
                    points[span + 1].to_array().map(f64::from),
                    f64::from(clearance),
                    forward.to_array().map(f64::from),
                ) {
                    let row = span as f32 + fraction as f32;
                    let correction = Vec3::from_array(correction.map(|v| v as f32));
                    for (neighbor, point) in points.iter_mut().enumerate().skip(1) {
                        let d = neighbor as f32 - row;
                        *point += correction
                            * (-d * d / 8.).exp()
                            * (neighbor as f32 / row.max(0.5)).min(1.);
                    }
                    corrected = true;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
    }
    let initial_tangent = (direction + bend * 4.).normalize();
    let reference = if initial_tangent.y.abs() < 0.9 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let initial_u = initial_tangent.cross(reference).normalize();
    for row in 0..=SPANS {
        let t = row as f32 / SPANS as f32;
        let point = points[row as usize];
        let tangent = if corrected {
            (points[(row as usize + 1).min(SPANS as usize)]
                - points[row.saturating_sub(1) as usize])
                .try_normalize()
                .unwrap_or(initial_tangent)
        } else {
            (direction + bend * (4. - 8. * t)).normalize()
        };
        let u = (initial_u - tangent * initial_u.dot(tangent)).normalize();
        let v = tangent.cross(u);
        let r = radius * (0.04 + 0.96 * (1. - t).powf(0.65));
        for segment in 0..SIDES {
            let angle = segment as f32 * std::f32::consts::TAU / SIDES as f32;
            vertices.push(SceneVertex {
                position: (point + (u * angle.cos() + v * angle.sin()) * r).to_array(),
                uv: [-0.25, 0.45],
                color: [
                    color[0],
                    color[1],
                    color[2],
                    color[3] * (1. - 0.36 * t.powi(4)),
                ],
            });
        }
    }
    for row in 0..SPANS {
        for segment in 0..SIDES {
            let a = base + row * SIDES + segment;
            let b = base + row * SIDES + (segment + 1) % SIDES;
            indices.extend([a, b, a + SIDES, b, b + SIDES, a + SIDES]);
        }
    }
}
// Fixed rings keep animated and resident mesh indices stable across poses.
pub(super) fn brow_arc(
    vertices: &mut Vec<SceneVertex>,
    [root, tip, bow]: [Vec3; 3],
    radius: f32,
    color: [f32; 4],
) {
    let axis = (tip - root).normalize_or_zero();
    let reference = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = axis.cross(reference).normalize_or_zero();
    for row in 0..=4 {
        let t = row as f32 * 0.25;
        let p = root.lerp(tip, t) + bow * (4. * t * (1. - t));
        let tangent = (tip - root + bow * (4. - 8. * t)).normalize_or_zero();
        let v = tangent.cross(u).normalize_or_zero();
        let radial = v.cross(tangent);
        let r = radius * (1. - 0.90 * t * t);
        let mut shade = color;
        shade[3] *= (0.70 + 0.30 * (4. * t).min(1.)) * (1. - 0.72 * t.powi(4));
        for c in &mut shade[..3] {
            *c *= 0.81 + 0.43 * t;
        }
        for d in [radial, v, -radial, -v] {
            vertices.push(SceneVertex {
                position: (p + r * d).to_array(),
                uv: [-0.25, 0.59],
                color: shade,
            });
        }
    }
}
pub(super) fn tube(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    a: Vec3,
    b: Vec3,
    radii: [f32; 2],
    color: [f32; 4],
) {
    let axis = (b - a).try_normalize().unwrap_or(Vec3::Z);
    let reference = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = axis.cross(reference).normalize();
    let v = axis.cross(u);
    let base = u32::try_from(vertices.len()).expect("face vertex count");
    for row in 0..2 {
        for segment in 0..4 {
            let angle = segment as f32 * std::f32::consts::FRAC_PI_2;
            let point = if row == 0 { a } else { b };
            let r = radii[row];
            vertices.push(SceneVertex {
                position: (point + (u * angle.cos() + v * angle.sin()) * r).to_array(),
                uv: [0.; 2],
                color,
            });
        }
    }
    for segment in 0..4 {
        let next = (segment + 1) % 4;
        indices.extend([
            base + segment,
            base + next,
            base + 4 + segment,
            base + next,
            base + 4 + next,
            base + 4 + segment,
        ]);
    }
}
/// Two complete dental arches, gingiva, tongue, palate and recessed pharynx.
/// Lower structures share the same jaw displacement as the lower lip.
#[cfg(test)]
pub(super) fn append_oral_anatomy(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    head: Mat4,
    jaw: f32,
) {
    append_oral_anatomy_pose(
        vertices,
        indices,
        head,
        crate::female_face::FacePose {
            jaw,
            ..Default::default()
        },
    );
}
#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
pub(super) fn append_oral_anatomy_pose(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    head: Mat4,
    pose: crate::female_face::FacePose,
) {
    let jaw = pose.jaw;
    let omit_teeth = std::env::var("VOXY_FACE_DIAGNOSTIC_NO_TEETH").as_deref() == Ok("1");
    let mut crowns = Vec::new();
    for lower in [false, true] {
        let drop = if lower { 0.010 * jaw } else { 0. };
        let gum_y = if lower { 0.637 } else { 0.649 } - drop;
        if std::env::var("VOXY_FACE_DIAGNOSTIC_NO_GINGIVA").as_deref() != Ok("1") {
            append_gingival_arch(vertices, indices, head, gum_y, lower);
        }
        // Incisors, canines, premolars and molars, mirrored on each side.
        for side in [-1., 1.] {
            for tooth in 0..8 {
                let angle = (tooth as f32 + 0.5) * std::f32::consts::FRAC_PI_2 / 8.;
                let x = side * 0.025 * angle.sin();
                let z = 0.105 + 0.043 * angle.cos();
                let (width, height, depth) = match tooth {
                    0 | 1 => (0.0023, 0.0034, 0.0016),
                    2 => (0.0021, 0.0035, 0.0022),
                    3 | 4 => (0.0025, 0.0028, 0.0028),
                    _ => (0.0031, 0.0026, 0.0033),
                };
                let center_y = gum_y + if lower { height * 0.8 } else { -height * 0.8 };
                let tooth_frame = head
                    * Mat4::from_translation(Vec3::new(x, center_y, z))
                    * Mat4::from_rotation_y(side * angle);
                crowns.push(CrownEnvelope {
                    inverse: tooth_frame.inverse(),
                    radii: Vec3::new(width, height, depth) + Vec3::splat(0.0002),
                    tooth,
                    lower,
                });
                if !omit_teeth {
                    tooth_crown(
                        vertices,
                        indices,
                        tooth_frame,
                        Vec3::new(width, height, depth),
                        tooth,
                        lower,
                    );
                }
            }
        }
    }
    let start = vertices.len();
    append_tongue(vertices, indices, head, jaw);
    let inverse = head.inverse();
    let aperture = jaw.clamp(0., 1.);
    for vertex in &mut vertices[start..] {
        let mut point = inverse.transform_point3(Vec3::from_array(vertex.position));
        let anterior = ((point.z - 0.103) / 0.036).clamp(0., 1.);
        let weight = anterior * anterior * (3. - 2. * anterior);
        point.y += 0.003 * pose.tongue_lift.clamp(-1., 1.) * aperture * weight;
        point.z += 0.010 * pose.tongue_forward.clamp(0., 1.) * aperture * weight;
        let mut world = head.transform_point3(point);
        if aperture > 0. {
            let retreat = head.transform_vector3(-Vec3::Z * 0.015);
            for crown in &crowns {
                if crown.contains(world) {
                    let mut lo = 0.;
                    let mut hi = 1.;
                    for _ in 0..24 {
                        let t = (lo + hi) * 0.5;
                        if crown.contains(world + retreat * t) {
                            lo = t;
                        } else {
                            hi = t;
                        }
                    }
                    world += retreat * hi;
                }
            }
        }
        vertex.position = world.to_array();
    }
    if std::env::var("VOXY_FACE_DIAGNOSTIC_NO_PALATE").as_deref() != Ok("1") {
        ellipsoid(
            vertices,
            indices,
            head,
            Vec3::new(0., 0.651, 0.118),
            Vec3::new(0.020, 0.0028, 0.019),
            [0.30, 0.09, 0.105, 1.],
        );
    }
    // Buccal lining surrounds the teeth and joins the deeper oral cavity.
    // An open front preserves the lip aperture; side walls cover the head shell
    // that would otherwise be seen as beige skin behind the dental arches.
    if std::env::var("VOXY_FACE_DIAGNOSTIC_NO_BUCCAL").as_deref() != Ok("1") {
        let lining_base = u32::try_from(vertices.len()).expect("buccal lining vertex count");
        for ring in 0..=8 {
            let t = ring as f32 / 8.;
            for segment in 0..24 {
                let angle = segment as f32 * std::f32::consts::TAU / 24.;
                let x = (0.026 - 0.008 * t) * angle.cos();
                let front_x = 0.026 * angle.cos();
                let seam = crate::female_face::mouth_seam(front_x);
                let front_z = 0.148 - 5. * front_x * front_x;
                let lower_weight =
                    crate::female_face::jaw_weight(Vec3::new(front_x, seam - 0.000001, front_z));
                let opening = lower_weight * (-angle.sin()).max(0.) * jaw;
                let front_y = seam + 0.001 * angle.sin() - 0.010 * opening;
                let back_y = 0.640 - 0.005 * jaw + (0.009 + 0.003 * jaw) * angle.sin();
                let point = Vec3::new(
                    x,
                    front_y * (1. - t) + back_y * t,
                    0.148 - 0.040 * t - (5. + 15. * t) * x * x - 0.002 * opening * (1. - t),
                );
                vertices.push(SceneVertex {
                    position: head.transform_point3(point).to_array(),
                    uv: [-1., 0.42],
                    color: [0.23, 0.060, 0.078, 1.],
                });
            }
        }
        for ring in 0..8 {
            for segment in 0..24 {
                let a = lining_base + ring * 24 + segment;
                let b = lining_base + ring * 24 + (segment + 1) % 24;
                indices.extend([a, b, a + 24, b, b + 24, a + 24]);
            }
        }
    }
    // A narrowing tunnel avoids a flat black plate immediately behind the teeth.
    let base = u32::try_from(vertices.len()).expect("pharynx vertex count");
    for ring in 0..=8 {
        let t = ring as f32 / 8.;
        for segment in 0..24 {
            let angle = segment as f32 * std::f32::consts::TAU / 24.;
            let x = (0.018 - 0.011 * t) * angle.cos();
            let point = Vec3::new(
                x,
                0.640 - 0.005 * jaw
                    + (0.009 + 0.003 * jaw - (0.005 + 0.003 * jaw) * t) * angle.sin(),
                0.108 - 0.023 * t - 20. * x * x * (1. - t),
            );
            let light = 1. - 0.85 * t;
            vertices.push(SceneVertex {
                position: head.transform_point3(point).to_array(),
                uv: [-1., 0.55],
                color: [0.12 * light, 0.026 * light, 0.037 * light, 1.],
            });
        }
    }
    for ring in 0..8 {
        for segment in 0..24 {
            let a = base + ring * 24 + segment;
            let b = base + ring * 24 + (segment + 1) % 24;
            indices.extend([a, b, a + 24, b, b + 24, a + 24]);
        }
    }
    ellipsoid(
        vertices,
        indices,
        head,
        Vec3::new(0., 0.640 - 0.005 * jaw, 0.084),
        Vec3::new(0.007, 0.004, 0.002),
        [0.008, 0.002, 0.003, 1.],
    );
    ellipsoid(
        vertices,
        indices,
        head,
        Vec3::new(0., 0.645, 0.106),
        Vec3::new(0.0018, 0.0037, 0.002),
        [0.33, 0.095, 0.11, 1.],
    );
}
pub(super) const CANINE_TAPER: f32 = 0.20;
// One connected arch replaces overlapping independent collars. Scalloping
// follows the dental spacing; this remains a procedural approximation.
pub(super) fn append_gingival_arch(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    head: Mat4,
    gum_y: f32,
    lower: bool,
) {
    const ROWS: u32 = 128;
    const SIDES: u32 = 16;
    let base = vertices.len() as u32;
    for row in 0..=ROWS {
        let angle = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * row as f32 / ROWS as f32;
        let radial = Vec3::new(angle.sin() / 0.025, 0., angle.cos() / 0.043).normalize();
        let center = Vec3::new(0.025 * angle.sin(), gum_y, 0.104 + 0.043 * angle.cos());
        let width = 0.0025 + 0.0013 * angle.sin().abs();
        let scallop = 0.0006 * (32. * angle).cos() * if lower { 1. } else { -1. };
        for side in 0..SIDES {
            let phi = std::f32::consts::TAU * side as f32 / SIDES as f32;
            let toward_teeth = phi.sin() * if lower { 1. } else { -1. };
            let edge_weight = toward_teeth.max(0.).powi(2);
            let local = center
                + radial * (width * phi.cos())
                + Vec3::Y * (0.0024 * phi.sin() + scallop * edge_weight);
            vertices.push(SceneVertex {
                position: head.transform_point3(local).to_array(),
                uv: [-1., 0.36],
                color: [0.38, 0.105, 0.115, 1.],
            });
        }
    }
    for row in 0..ROWS {
        for side in 0..SIDES {
            let a = base + row * SIDES + side;
            let b = base + row * SIDES + (side + 1) % SIDES;
            indices.extend([a, a + SIDES, b, b, a + SIDES, b + SIDES]);
        }
    }
    // Cap both posterior ends without duplicate seam vertices.
    for row in [0, ROWS] {
        let center = vertices[base as usize + row as usize * SIDES as usize
            ..base as usize + (row as usize + 1) * SIDES as usize]
            .iter()
            .map(|v| Vec3::from_array(v.position))
            .sum::<Vec3>()
            / SIDES as f32;
        let cap = vertices.len() as u32;
        vertices.push(SceneVertex {
            position: center.to_array(),
            uv: [-1., 0.36],
            color: [0.38, 0.105, 0.115, 1.],
        });
        for side in 0..SIDES {
            let a = base + row * SIDES + side;
            let b = base + row * SIDES + (side + 1) % SIDES;
            if row == 0 {
                indices.extend([cap, a, b]);
            } else {
                indices.extend([cap, b, a]);
            }
        }
    }
}
pub(super) struct CrownEnvelope {
    pub(super) inverse: Mat4,
    pub(super) radii: Vec3,
    pub(super) tooth: usize,
    pub(super) lower: bool,
}
impl CrownEnvelope {
    pub(super) fn contains(&self, point: Vec3) -> bool {
        let mut p = self.inverse.transform_point3(point) / self.radii;
        let exponent = crown_exponent(self.tooth);
        if self.tooth >= 3 {
            let power = 2. / exponent;
            let remaining = 1. - p.x.abs().powf(power) - p.z.abs().powf(power);
            if remaining <= 0. {
                return false;
            }
            let height = remaining.powf(1. / power);
            let cutting = if self.lower { p.y } else { -p.y };
            let surface = height - crown_fissure_depth(p.x, p.z, height, self.tooth) / self.radii.y;
            return cutting > -height && cutting < surface;
        }
        if self.tooth == 2 {
            let cutting = if self.lower { p.y } else { -p.y };
            p.x /= 1. - CANINE_TAPER * cutting.clamp(0., 1.);
        }
        p.abs().map(|v| v.powf(2. / exponent)).element_sum() < 1.
    }
}
pub(super) fn crown_fissure_depth(x: f32, z: f32, cutting_side: f32, tooth: usize) -> f32 {
    let longitudinal = (-(x / 0.22).powi(2)).exp();
    let crossing = if tooth >= 5 {
        (-(z / 0.24).powi(2)).exp()
    } else {
        0.
    };
    let exposure = ((cutting_side - 0.45) / 0.55).clamp(0., 1.);
    0.0005 * longitudinal.max(crossing) * exposure * exposure
}
pub(super) fn crown_exponent(tooth: usize) -> f32 {
    match tooth.cmp(&2) {
        std::cmp::Ordering::Equal => 0.55,
        std::cmp::Ordering::Less => 0.38,
        std::cmp::Ordering::Greater => 0.5,
    }
}
/// One continuous dorsum avoids overlapping lobes and their internal seam.
pub(super) fn append_tongue(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    head: Mat4,
    jaw: f32,
) {
    let start = vertices.len();
    let center = Vec3::new(0., 0.642 - 0.008 * jaw, 0.121);
    ellipsoid(
        vertices,
        indices,
        Mat4::IDENTITY,
        center,
        Vec3::new(0.016, 0.0035, 0.018),
        [0.40, 0.13, 0.145, 1.],
    );
    for vertex in &mut vertices[start..] {
        let mut local = Vec3::from_array(vertex.position) - center;
        let forward = (local.z / 0.018).max(0.);
        local.x *= 1. - 0.18 * forward * forward;
        let dorsal = (local.y / 0.0035).max(0.);
        let groove =
            (-(local.x / 0.0022).powi(2)).exp() * (1. - (local.z / 0.018).powi(2)).max(0.) * dorsal;
        let dome = (1. - (local.x / 0.016).powi(2)).max(0.)
            * (1. - (local.z / 0.018).powi(2)).max(0.)
            * dorsal;
        local.y += 0.0015 * jaw.clamp(0., 1.) * dome;
        local.y -= 0.00055 * groove;
        vertex.position = head.transform_point3(center + local).to_array();
        if dorsal > 0. {
            // Reserved tongue material range, with bind-space X/Z coordinates.
            vertex.uv = [
                -1.4 + 0.2 * (0.5 + 0.5 * local.x / 0.016),
                0.5 + 0.5 * local.z / 0.018,
            ];
        }
        let warmth = 0.035 * dorsal + 0.025 * forward;
        vertex.color = [0.40 + warmth, 0.13 + warmth * 0.7, 0.145 + warmth * 0.6, 1.];
    }
}
/// Rounded rectangular incisors retain a cutting edge; posterior teeth have
/// broader occlusal surfaces. Canines retain a tapered crown.
pub(super) fn tooth_crown(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    frame: Mat4,
    radii: Vec3,
    tooth: usize,
    lower: bool,
) {
    let start = vertices.len();
    let resolution = if tooth >= 3 { [32, 48] } else { [16, 32] };
    ellipsoid_sampled(
        vertices,
        indices,
        frame,
        Vec3::ZERO,
        radii,
        [0.73, 0.70, 0.61, 1.],
        resolution,
        tooth >= 3,
    );
    let inverse = frame.inverse();
    let exponent = crown_exponent(tooth);
    for (sample, vertex) in vertices[start..].iter_mut().enumerate() {
        let unit = inverse.transform_point3(Vec3::from_array(vertex.position)) / radii;
        let mut shaped = unit.map(|v| {
            if v.abs() < 0.00001 {
                0.
            } else {
                v.signum() * v.abs().powf(exponent)
            }
        });
        let cutting_side = if lower { shaped.y } else { -shaped.y };
        if tooth == 2 {
            shaped.x *= 1. - CANINE_TAPER * cutting_side.max(0.);
        }
        if tooth >= 3 {
            // Carve the occlusal fissures inward: a longitudinal groove leaves
            // two premolar cusps; molars also receive a crossing groove.
            let depth = crown_fissure_depth(shaped.x, shaped.z, cutting_side, tooth);
            shaped.y -= if lower {
                depth / radii.y
            } else {
                -depth / radii.y
            };
        }
        // Cervical enamel is warmer; the cutting edge has less dentin tint.
        let row = sample / (resolution[1] as usize + 1);
        let t = row as f32 / resolution[0] as f32;
        let latitude = if tooth >= 3 {
            0.5 * (1. - (t * std::f32::consts::PI).cos())
        } else {
            t
        };
        let local_y = (latitude * std::f32::consts::PI).cos();
        let canonical_y = local_y.signum() * local_y.abs().powf(exponent);
        let canonical_cutting = if lower { canonical_y } else { -canonical_y };
        let edge = ((canonical_cutting + 1.) * 0.5).clamp(0., 1.);
        let enamel = Vec3::new(0.66, 0.605, 0.49).lerp(Vec3::new(0.77, 0.765, 0.70), edge);
        vertex.color = [enamel.x, enamel.y, enamel.z, 1.];
        // Small labial development lobes give incisors a gently undulating
        // face. The 80 um displacement stays inside the crown contact margin.
        // This is an artistic crown model, not patient-specific anatomy.
        if tooth < 2 && shaped.z > 0. {
            let lobes = [-0.55_f32, 0., 0.55]
                .into_iter()
                .map(|center| (-((shaped.x - center) / 0.22).powi(2)).exp())
                .sum::<f32>();
            let taper = (1. - shaped.y * shaped.y).max(0.) * shaped.z;
            shaped.z += 0.00008 / radii.z * lobes * taper;
        }
        vertex.uv[1] = 0.24 + 0.08 * (1. - edge);
        vertex.position = frame.transform_point3(shaped * radii).to_array();
    }
}
pub(super) fn ellipsoid(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    head: Mat4,
    center: Vec3,
    radii: Vec3,
    color: [f32; 4],
) {
    ellipsoid_sampled(
        vertices,
        indices,
        head,
        center,
        radii,
        color,
        [16, 32],
        false,
    );
}
#[expect(
    clippy::too_many_arguments,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
pub(super) fn ellipsoid_sampled(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    head: Mat4,
    center: Vec3,
    radii: Vec3,
    color: [f32; 4],
    resolution: [u32; 2],
    concentrated_poles: bool,
) {
    let base = u32::try_from(vertices.len()).expect("oral vertex count");
    let [rows, columns] = resolution;
    // Latitude bands omit degenerate pole triangles.
    for row in 0..=rows {
        for column in 0..=columns {
            let t = row as f32 / rows as f32;
            // Superellipsoid crowns stretch the first latitude ring away from
            // the pole. Concentration restores samples inside narrow fissures.
            let latitude = if concentrated_poles {
                0.5 * (1. - (t * std::f32::consts::PI).cos())
            } else {
                t
            };
            let phi = latitude * std::f32::consts::PI;
            let theta = column as f32 * std::f32::consts::TAU / columns as f32;
            let n = Vec3::new(phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin());
            vertices.push(SceneVertex {
                position: head.transform_point3(center + n * radii).to_array(),
                // Negative U tags a wet oral surface; V stores roughness.
                uv: [
                    -1.,
                    if color[0] > 0.6 {
                        0.27
                    } else if color[0] > 0.2 {
                        0.36
                    } else {
                        0.85
                    },
                ],
                color,
            });
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let a = base + row * (columns + 1) + column;
            let b = a + columns + 1;
            if row != 0 {
                indices.extend([a, a + 1, b]);
            }
            if row != rows - 1 {
                indices.extend([a + 1, b + 1, b]);
            }
        }
    }
}
