//! Surface-attached brow/lash/fuzz strands and animated oral geometry.
// Small fixed tessellation counts fit f32 exactly.
use glam::{Mat3, Mat4, Quat, Vec3};
use voxy_render::SceneVertex;

/// Brow follicles per side.
const BROW_STRANDS: usize = 940;
/// Upper lash rows from the lid margin outwards: count, rise above the margin (m),
/// length and radius relative to the front row.
const UPPER_LASH_ROWS: [(usize, f32, f32, f32); 3] = [
    (58, 0.00015, 1.0, 1.0),
    (50, 0.00036, 0.84, 0.88),
    (38, 0.00056, 0.63, 0.72),
];
/// Lower lash rows: count, drop below the margin (m), relative length.
const LOWER_LASH_ROWS: [(usize, f32, f32); 2] = [(34, 0.00015, 1.0), (22, 0.00036, 0.7)];
/// Lashes grow in tufts whose tips lean together along the lid.
const LASH_TUFTS: f32 = 17.0;
/// Length of the lid margin between the canthi.
const LASH_LINE_M: f32 = 0.028;
/// Fractions of the margin that carry lashes: none grow beside the tear duct and
/// the rows stop short of the outer canthus.
const UPPER_LASH_SPAN: [f32; 2] = [0.13, 0.89];
const LOWER_LASH_SPAN: [f32; 2] = [0.19, 0.88];
#[cfg(test)]
pub(crate) const LASHES_PER_SIDE: usize = UPPER_LASH_ROWS[0].0
    + UPPER_LASH_ROWS[1].0
    + UPPER_LASH_ROWS[2].0
    + LOWER_LASH_ROWS[0].0
    + LOWER_LASH_ROWS[1].0;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Brow,
    Lash,
    LowerLash,
    Fuzz,
}
#[derive(Clone, Copy, Debug)]
struct Strand {
    roots: [usize; 3],
    weights: Vec3,
    direction: Vec3,
    radius: f32,
    kind: Kind,
    side: f32,
    bind_frame: Quat,
}
#[derive(Debug)]
pub struct FaceFeatures {
    strands: Vec<Strand>,
    lash_motion: Vec<physics_bio::secondary_motion::SecondaryMotion>,
    seams: Vec<([u32; 3], [Vec3; 3])>,
    eye_tissue: crate::female_eye_tissue::EyeTissue,
    lash_skin_vertices: Vec<usize>,
    lash_skin_triangles: Vec<[usize; 3]>,
    lash_contact_cache: std::cell::RefCell<Option<physics::hair::TriangleMesh>>,
}
#[allow(dead_code)]
mod appendages;
use appendages::*;

impl FaceFeatures {
    pub fn advance_lashes(&mut self, dt: f64, acceleration: [f64; 3]) -> Result<(), &'static str> {
        let candidate = self.prepare_lashes(dt, acceleration)?;
        self.publish_lashes(candidate);
        Ok(())
    }
    pub fn prepare_lashes(
        &self,
        dt: f64,
        acceleration: [f64; 3],
    ) -> Result<Vec<physics_bio::secondary_motion::SecondaryMotion>, &'static str> {
        let mut candidate = self.lash_motion.clone();
        for (strand, motion) in self.strands.iter().zip(&mut candidate) {
            if matches!(strand.kind, Kind::Lash | Kind::LowerLash) {
                motion.step(dt, acceleration, [0.; 3])?;
            }
        }
        Ok(candidate)
    }
    pub fn publish_lashes(
        &mut self,
        candidate: Vec<physics_bio::secondary_motion::SecondaryMotion>,
    ) {
        self.lash_motion = candidate;
    }
    #[cfg(test)]
    pub(crate) fn lash_checkpoint(&self) -> Vec<[[f64; 3]; 2]> {
        self.lash_motion
            .iter()
            .map(|motion| [motion.offset(), motion.velocity()])
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn prepare_lash_checkpoint(
        &self,
        states: Vec<[[f64; 3]; 2]>,
    ) -> Result<Vec<physics_bio::secondary_motion::SecondaryMotion>, &'static str> {
        if states.len() != self.lash_motion.len() {
            return Err("invalid lash checkpoint count");
        }
        let mut motions = self.lash_motion.clone();
        for (motion, state) in motions.iter_mut().zip(states) {
            motion.restore_kinematics(state)?;
        }
        Ok(motions)
    }

    pub fn exchange_lashes(
        &mut self,
        candidate: &mut Vec<physics_bio::secondary_motion::SecondaryMotion>,
    ) {
        std::mem::swap(&mut self.lash_motion, candidate);
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn new(body: &[SceneVertex], indices: &[u32]) -> Self {
        let face: Vec<[usize; 3]> = indices
            .chunks_exact(3)
            .filter_map(|ids| {
                let ids: [usize; 3] = std::array::from_fn(|i| ids[i] as usize);
                if ids.iter().any(|&i| i >= body.len()) {
                    return None;
                }
                let center = ids
                    .iter()
                    .map(|&i| Vec3::from_array(body[i].position))
                    .sum::<Vec3>()
                    / 3.;
                (center.y > 0.62 && center.y < 0.79 && center.z > 0.105 && center.x.abs() < 0.09)
                    .then_some(ids)
            })
            .collect();
        let lid_contour = crate::female_face::LidContour::new(body, indices);
        let mut strands = Vec::new();
        let mut add = |point: Vec3, direction: Vec3, radius: f32, kind| {
            let (roots, weights, _) = face
                .iter()
                .map(|&ids| {
                    let triangle = ids.map(|i| Vec3::from_array(body[i].position));
                    // Preserve aperture XY placement while selecting its front surface.
                    let metric = if matches!(kind, Kind::Lash | Kind::LowerLash) {
                        Vec3::new(1., 1., 0.12)
                    } else {
                        Vec3::ONE
                    };
                    let weights =
                        closest_triangle_weights(point * metric, triangle.map(|p| p * metric));
                    let projected =
                        triangle[0] * weights.x + triangle[1] * weights.y + triangle[2] * weights.z;
                    (
                        ids,
                        weights,
                        ((point - projected) * metric).length_squared(),
                    )
                })
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .expect("actual facial surface");
            strands.push(Strand {
                roots,
                weights,
                direction,
                radius,
                kind,
                side: point.x.signum(),
                bind_frame: skin_frame(roots.map(|i| Vec3::from_array(body[i].position)))
                    .unwrap_or(Quat::IDENTITY),
            });
        };
        for side in [-1., 1.] {
            for i in 0..BROW_STRANDS {
                // Stratify along the arch and sample the width independently.
                // Inner hairs stand up, the two edges converge at the tail.
                let seed = i + if side > 0. { 8111 } else { 10427 };
                let t = (i as f32 + groom_noise(seed)) / BROW_STRANDS as f32;
                let row = (groom_noise(seed + 713) + groom_noise(seed + 1361) - 1.) * 0.72
                    + (groom_noise(seed + 2311) - 0.5) * 0.56;
                let arch = (t * (0.81 + 0.19 * t) * std::f32::consts::PI).sin();
                let tail = t * t;
                // Stagger the nose-side boundary. The first follicles grow
                // upwards independently and merge into a lower outer stream.
                let head = (1. - t / 0.245).max(0.).powi(2);
                let down = groom_noise(seed + 136) < 0.18 + 0.22 * head;
                let edge = row.abs().clamp(0., 1.);
                let width = 0.0052 * (1. - 0.64 * tail) + 0.00025 * arch;
                let x = 0.0112
                    + 0.0478 * t
                    + head * (0.0009 * row + 0.0038 * (groom_noise(seed + 1603) - 0.5));
                let y = 0.7363 + (0.0070 + 0.00024 * side) * arch - 0.0021 * tail + row * width;
                let z = 0.144 - 0.035 * t;
                // Neighbouring follicles share flow, with less alignment at the edges.
                let flow = (t * 34. + side * 1.7).sin() * (0.06 + 0.09 * edge);
                let lean = flow + 1.03 * (1. - t).powi(4) + 0.30 - 0.92 * tail - 0.59 * row
                    + (0.48 + 0.24 * head) * (groom_noise(seed + 333) - 0.5);
                let length = (0.0031 + 0.0038 * groom_noise(seed + 211))
                    * (1. - 0.29 * tail - 0.09 * head)
                    * if down { 0.65 } else { 1. };
                let taper = (1. - 0.31 * tail - 0.34 * head)
                    * (1. - 0.51 * edge * edge)
                    * if down { 0.72 } else { 1. };
                add(
                    Vec3::new(side * x, y, z),
                    Vec3::new(side * lean.cos(), lean.sin(), 0.) * length,
                    (0.000040 + 0.000039 * groom_noise(seed + 1867)) * taper,
                    Kind::Brow,
                );
            }
            // Staggered rows leave the anterior lid margin: the front row is the
            // longest, the rows behind it fill in with shorter and finer hairs.
            // Each row binds to its own triangles on the moving lid.
            for (row, (count, rise, row_length, row_radius)) in
                UPPER_LASH_ROWS.into_iter().enumerate()
            {
                for i in 0..count {
                    // Stratified roots preserve ordering while avoiding a comb-like row.
                    // Each side and row has a different deterministic groom.
                    let seed = i + 389 * row + if side > 0. { 193 } else { 71 };
                    let jitter = groom_noise(seed);
                    let along =
                        ((i as f32 + 0.5 + 0.9 * (jitter - 0.5)) / count as f32).clamp(0., 1.);
                    let t = UPPER_LASH_SPAN[0] + (UPPER_LASH_SPAN[1] - UPPER_LASH_SPAN[0]) * along;
                    let arc = (t * std::f32::consts::PI).sin();
                    let lean = lash_tuft_lean(t, row, seed);
                    // Lashes shorten toward the inner corner.
                    let inner = 0.70 + 0.30 * (along / 0.14).min(1.);
                    // Correlated length breaks the uniform tip envelope within each row.
                    let group = (t * LASH_TUFTS + 0.37 * row as f32).floor() as usize;
                    let bundle = 0.85
                        + 0.30 * groom_noise(8101 + group * 13 + row * 71 + usize::from(side > 0.));
                    let length =
                        (0.78 + 0.40 * groom_noise(seed + 409)) * row_length * inner * bundle;
                    let fan = (groom_noise(seed + 523) - 0.5) * 0.0011;
                    let x = 0.019 + LASH_LINE_M * t;
                    add(
                        Vec3::new(
                            side * x,
                            lid_contour.aperture_at(side * x)[1] + rise + 0.00009 * jitter,
                            0.145,
                        ),
                        Vec3::new(
                            side * (-0.0007 + 0.0037 * t + fan + lean),
                            (0.0029 + 0.0024 * arc) * length,
                            (0.0033 + 0.0018 * arc) * length,
                        ),
                        (0.000046 + 0.000026 * groom_noise(seed + 811)) * row_radius,
                        Kind::Lash,
                    );
                }
            }
            for (row, (count, drop, row_length)) in LOWER_LASH_ROWS.into_iter().enumerate() {
                for i in 0..count {
                    let seed = i + 389 * row + if side > 0. { 2101 } else { 2503 };
                    let jitter = groom_noise(seed);
                    let along =
                        ((i as f32 + 0.5 + 0.9 * (jitter - 0.5)) / count as f32).clamp(0., 1.);
                    let t = LOWER_LASH_SPAN[0] + (LOWER_LASH_SPAN[1] - LOWER_LASH_SPAN[0]) * along;
                    let arc = (t * std::f32::consts::PI).sin();
                    let lean = 0.95 * lash_tuft_lean(t, row + UPPER_LASH_ROWS.len(), seed);
                    let length = (0.44 + 0.76 * groom_noise(seed + 409))
                        * row_length
                        * (0.72 + 0.28 * (along / 0.25).min(1.));
                    let x = 0.019 + LASH_LINE_M * t;
                    add(
                        Vec3::new(
                            side * x,
                            lid_contour.aperture_at(side * x)[0] - drop - 0.00006 * jitter,
                            0.145,
                        ),
                        Vec3::new(
                            side * (-0.00065
                                + 0.0023 * t
                                + 0.00095 * (groom_noise(seed + 127) - 0.5)
                                + lean),
                            -(0.0014 + 0.0017 * arc) * length,
                            (0.0014 + 0.0006 * arc) * length,
                        ),
                        0.000020 + 0.000022 * groom_noise(seed + 811),
                        Kind::LowerLash,
                    );
                }
            }
            for i in 0..110 {
                let t = i as f32 / 109.;
                let x = side * (0.05 + 0.016 * ((i * 37 % 101) as f32 / 100.));
                let y = 0.649 + 0.057 * t;
                let z = 0.127 - 0.013 * t;
                add(
                    Vec3::new(x, y, z),
                    Vec3::new(side * 0.0003, -0.0009, 0.0005),
                    0.000_035,
                    Kind::Fuzz,
                );
            }
        }
        let seams = indices
            .chunks_exact(3)
            .filter_map(|ids| {
                if ids.iter().any(|&i| i as usize >= body.len()) {
                    return None;
                }
                let rest =
                    std::array::from_fn(|i| Vec3::from_array(body[ids[i] as usize].position));
                is_seal(rest).then_some(([ids[0], ids[1], ids[2]], rest))
            })
            .collect();
        let eye_tissue = crate::female_eye_tissue::EyeTissue::new(
            body,
            &face,
            &lid_contour,
            closest_triangle_weights,
        );
        let contact_faces: Vec<_> = face
            .iter()
            .copied()
            .filter(|ids| {
                let [a, b, c] = ids.map(|i| Vec3::from_array(body[i].position));
                let center = (a + b + c) / 3.;
                center.y > 0.685 && center.y < 0.74 && (b - a).cross(c - a).z > 0.
            })
            .collect();
        let lash_skin_vertices: Vec<_> = contact_faces
            .iter()
            .flatten()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let mapping: std::collections::BTreeMap<_, _> = lash_skin_vertices
            .iter()
            .enumerate()
            .map(|(i, &v)| (v, i))
            .collect();
        let lash_skin_triangles = contact_faces
            .iter()
            .map(|ids| ids.map(|i| mapping[&i]))
            .collect();
        Self {
            lash_motion: strands
                .iter()
                .map(|_| {
                    physics_bio::secondary_motion::SecondaryMotion::new(
                        physics_bio::secondary_motion::Config {
                            frequency: 24.,
                            damping_ratio: 0.3,
                        },
                    )
                    .unwrap()
                })
                .collect(),
            strands,
            seams,
            eye_tissue,
            lash_skin_vertices,
            lash_skin_triangles,
            lash_contact_cache: Default::default(),
        }
    }
    // Surface attachment inputs and existing render buffers.
    pub fn append(
        &self,
        body: &[SceneVertex],
        normals: &[Vec3],
        vertices: &mut Vec<SceneVertex>,
        indices: &mut Vec<u32>,
        head: Mat4,
        pose: crate::female_face::FacePose,
    ) {
        self.append_configured(
            body,
            normals,
            vertices,
            indices,
            head,
            pose,
            &crate::face_parameters::FaceParameters::default(),
        );
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn append_configured(
        &self,
        body: &[SceneVertex],
        normals: &[Vec3],
        vertices: &mut Vec<SceneVertex>,
        indices: &mut Vec<u32>,
        head: Mat4,
        pose: crate::female_face::FacePose,
        parameters: &crate::face_parameters::FaceParameters,
    ) {
        self.append_configured_with_bindings(
            body, normals, vertices, indices, head, pose, parameters, None,
        );
    }
    #[expect(
        clippy::too_many_lines,
        clippy::too_many_arguments,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn append_configured_with_bindings(
        &self,
        body: &[SceneVertex],
        normals: &[Vec3],
        vertices: &mut Vec<SceneVertex>,
        indices: &mut Vec<u32>,
        head: Mat4,
        pose: crate::female_face::FacePose,
        parameters: &crate::face_parameters::FaceParameters,
        inherited_colors: Option<&mut Vec<voxy_render::SurfaceColorBinding>>,
    ) {
        let trace = std::env::var_os("VOXY_FACE_MESH_TRACE").is_some();
        let mut checkpoint = std::time::Instant::now();
        let mut mark = |stage| {
            if trace {
                eprintln!(
                    "FACE FEATURES stage={stage} ms={:.3}",
                    checkpoint.elapsed().as_secs_f64() * 1000.
                );
                checkpoint = std::time::Instant::now();
            }
        };
        let contact_disabled =
            std::env::var("VOXY_FACE_DIAGNOSTIC_NO_LASH_CONTACT").as_deref() == Ok("1");
        // Derived spatial data belongs to this feature instance, not to simulation state.
        // Untimed refit updates current geometry and clears stale motion history.
        let mut contact_cache = self.lash_contact_cache.borrow_mut();
        if !contact_disabled {
            let points: Vec<_> = self
                .lash_skin_vertices
                .iter()
                .map(|&i| body[i].position.map(f64::from))
                .collect();
            let refitted = contact_cache
                .as_mut()
                .is_some_and(|mesh| mesh.refit(&points).is_ok());
            if !refitted {
                // Never query stale geometry when admission fails. Match the fresh-build
                // path's no-contact behavior if the current surface cannot be constructed.
                *contact_cache =
                    physics::hair::TriangleMesh::new(&points, &self.lash_skin_triangles).ok();
            }
        }
        let contact = if contact_disabled {
            None
        } else {
            contact_cache.as_ref()
        };
        mark("contact_surface");
        // Resolve named controls once per append, preserving every strand's density rule.
        let controls = [
            [
                "brow_hair_density",
                "brow_hair_length",
                "brow_hair_thickness",
            ],
            ["lashes_density", "lashes_length", "lashes_thickness"],
            ["_density", "_length", "_thickness"],
        ]
        .map(|names| names.map(|name| parameters.value(name).unwrap_or(1.)));
        let forward = head.transform_vector3(Vec3::Z).normalize();
        let contact_normals: Vec<_> = self
            .lash_skin_vertices
            .iter()
            .map(|&i| normals[i].to_array().map(f64::from))
            .collect();
        let omit_lashes = std::env::var("VOXY_FACE_DIAGNOSTIC_NO_LASHES").as_deref() == Ok("1");
        let omit_rims = std::env::var("VOXY_FACE_DIAGNOSTIC_NO_RIMS").as_deref() == Ok("1");
        let hinge_only =
            std::env::var("VOXY_FACE_DIAGNOSTIC_LASH_HINGE_ONLY").as_deref() == Ok("1");
        let mut brow_roots = Vec::new();
        for (index, strand) in self.strands.iter().enumerate() {
            if matches!(strand.kind, Kind::Lash | Kind::LowerLash) && omit_lashes {
                continue;
            }
            let [density, length, thickness] = controls[match strand.kind {
                Kind::Brow => 0,
                Kind::Lash | Kind::LowerLash => 1,
                Kind::Fuzz => 2,
            }];
            let visible = density >= 1. || ((index * 73 % 101) as f32 / 100.) < density;
            let mut n = Vec3::ZERO;
            let mut root = Vec3::ZERO;
            for component in 0..3 {
                let index = strand.roots[component];
                n += normals[index] * strand.weights[component];
                root += Vec3::from_array(body[index].position) * strand.weights[component];
            }
            let n = n.try_normalize().unwrap_or(Vec3::Z);
            let root = root + n * 0.00008;
            let blink = pose.blink_for_side(strand.side);
            let lash = matches!(strand.kind, Kind::Lash | Kind::LowerLash);
            let lower = matches!(strand.kind, Kind::LowerLash);
            let fallback_rotation = if lower {
                Quat::from_rotation_x(-0.35 * blink.clamp(0., 1.))
            } else {
                lash_rotation(blink)
            };
            // Transport the complete lash shape with its attachment triangle.
            // The posed frame already includes blink, rig and head movement.
            let rotation = lash
                .then(|| skin_frame(strand.roots.map(|i| Vec3::from_array(body[i].position))))
                .flatten()
                .map(|frame| {
                    let surface = frame * strand.bind_frame.conjugate();
                    let hinge = Quat::from_mat4(&head) * fallback_rotation;
                    if hinge_only {
                        hinge
                    } else {
                        constrain_lash_rotation(surface, hinge, blink)
                    }
                });
            let transport = |vector: Vec3| {
                rotation.map_or_else(
                    || head.transform_vector3(fallback_rotation * vector),
                    |frame| frame * vector,
                )
            };
            let mut direction = strand.direction * length;
            if matches!(strand.kind, Kind::Lash | Kind::LowerLash) {
                direction = transport(direction);
            } else {
                direction = head.transform_vector3(direction);
            }
            let mut color = match strand.kind {
                Kind::Brow => [0.078, 0.043, 0.025, 1.],
                Kind::Lash | Kind::LowerLash => [0.038, 0.025, 0.02, 1.],
                Kind::Fuzz => [0.43, 0.31, 0.21, 1.],
            };
            if !matches!(strand.kind, Kind::Fuzz) {
                // Narrow pigment variation for dense brows. Keep the sparse
                // lash rows distinct, with less pigment in the lower lid.
                let variation = groom_noise(index + 561);
                let tone = match strand.kind {
                    Kind::Brow => 0.74 + 0.68 * variation,
                    Kind::LowerLash => 1.25 + 1.20 * variation,
                    _ => 0.68 + 0.74 * variation,
                };
                for c in &mut color[..3] {
                    *c *= tone;
                }
            }
            if !visible {
                color[3] = 0.;
            }
            if matches!(strand.kind, Kind::Lash | Kind::LowerLash) {
                let mut bend = transport(lash_bend(strand.direction, lower, index)) * length;
                if let Some(motion) = self.lash_motion.get(index) {
                    // Root stays attached; inertial bending is resolved before existing skin contacts.
                    bend +=
                        head.transform_vector3(Vec3::from_array(motion.offset().map(|v| v as f32)));
                }
                curved_lash(
                    vertices,
                    indices,
                    root,
                    direction,
                    bend,
                    contact.map(|skin| (skin, forward, contact_normals.as_slice())),
                    strand.radius * thickness,
                    color,
                );
            } else if matches!(strand.kind, Kind::Brow) {
                // Follow the moving forehead tangent instead of pointing
                // straight into space where the temple turns away.
                let tangent = (direction - n * direction.dot(n)).normalize_or_zero();
                let sweep = head.transform_vector3(Vec3::new(strand.side, -0.42, 0.));
                let across = (sweep - n * sweep.dot(n)).normalize_or_zero();
                let len = direction.length();
                let tip = root + (0.83 * tangent + 0.17 * across) * len + n * 0.00020;
                let bow = (tangent - across) * (0.065 * len)
                    + n * (0.00010 + 0.00018 * groom_noise(index + 978));
                brow_roots.push(vertices.len() as u32);
                brow_arc(vertices, [root, tip, bow], strand.radius * thickness, color);
            } else {
                tube(
                    vertices,
                    indices,
                    root,
                    root + direction,
                    [strand.radius * thickness, strand.radius * thickness * 0.2],
                    color,
                );
            }
        }
        // Draw the shafts emerging from the skin before any translucent tips.
        // Preserve fixed topology through brow raises and blinks.
        for row in 0..4 {
            for &base in &brow_roots {
                for k in 0..4 {
                    let a = base + row * 4 + k;
                    let b = base + row * 4 + (k + 1) % 4;
                    indices.extend([a, b, a + 4, b, b + 4, a + 4]);
                }
            }
        }
        mark("strands");
        if !omit_rims {
            self.eye_tissue
                .append(body, normals, vertices, indices, head, pose);
        }
        mark("eye_tissue");
        self.append_lips_with_bindings(body, vertices, indices, head, pose, inherited_colors);
        mark("lips");
        append_oral_anatomy_pose(vertices, indices, head, pose);
        mark("oral_anatomy");
    }
    #[cfg(test)]
    fn append_lips(
        &self,
        body: &[SceneVertex],
        vertices: &mut Vec<SceneVertex>,
        indices: &mut Vec<u32>,
        head: Mat4,
        pose: crate::female_face::FacePose,
    ) {
        self.append_lips_with_bindings(body, vertices, indices, head, pose, None);
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn append_lips_with_bindings(
        &self,
        body: &[SceneVertex],
        vertices: &mut Vec<SceneVertex>,
        indices: &mut Vec<u32>,
        head: Mat4,
        pose: crate::female_face::FacePose,
        mut inherited_colors: Option<&mut Vec<voxy_render::SurfaceColorBinding>>,
    ) {
        if std::env::var("VOXY_FACE_DIAGNOSTIC_NO_LIP_REPLACEMENT").as_deref() == Ok("1") {
            return;
        }
        let debug_bind = std::env::var("VOXY_FACE_DIAGNOSTIC_LIP_BIND").as_deref() == Ok("1");
        // The two uniform subdivisions are common to all seam triangles.
        let mut tiles = vec![[Vec3::X, Vec3::Y, Vec3::Z]];
        for _ in 0..2 {
            tiles = tiles
                .into_iter()
                .flat_map(|[a, b, c]| {
                    let ab = (a + b) * 0.5;
                    let bc = (b + c) * 0.5;
                    let ca = (c + a) * 0.5;
                    [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
                })
                .collect();
        }
        let mut polygon = Vec::with_capacity(6);
        let mut polygon_weights = Vec::with_capacity(6);
        for &(ids, original) in &self.seams {
            let factor = |p: Vec3| {
                let smooth = |a: f32, b: f32, x: f32| {
                    let q = ((x - a) / (b - a)).clamp(0., 1.);
                    q * q * (3. - 2. * q)
                };
                crate::female_face::mouth_displacement(p, pose.jaw) * smooth(0.08, 0.12, p.z)
            };
            let source = ids.map(|i| body[i as usize]);
            let factors = original.map(factor);
            for &weights in &tiles {
                let rest =
                    weights.map(|w| original[0] * w.x + original[1] * w.y + original[2] * w.z);
                let inherited =
                    weights.map(|w| factors[0] * w.x + factors[1] * w.y + factors[2] * w.z);
                let mut posed = weights.map(|w| SceneVertex {
                    position: (Vec3::from_array(source[0].position) * w.x
                        + Vec3::from_array(source[1].position) * w.y
                        + Vec3::from_array(source[2].position) * w.z)
                        .to_array(),
                    uv: std::array::from_fn(|i| {
                        source[0].uv[i] * w.x + source[1].uv[i] * w.y + source[2].uv[i] * w.z
                    }),
                    color: std::array::from_fn(|i| {
                        source[0].color[i] * w.x
                            + source[1].color[i] * w.y
                            + source[2].color[i] * w.z
                    }),
                });
                let displaced = rest.map(factor);
                for i in 0..3 {
                    let correction = head.transform_vector3(displaced[i] - inherited[i]);
                    posed[i].position =
                        (Vec3::from_array(posed[i].position) + correction).to_array();
                }
                let inherited = displaced;
                let distances = rest.map(seam_distance);
                let bind_normal = (rest[1] - rest[0])
                    .cross(rest[2] - rest[0])
                    .try_normalize()
                    .unwrap_or(Vec3::Z);
                let inner_lip =
                    rest.iter().map(|p| p.z).sum::<f32>() / 3. < 0.150 && bind_normal.z < 0.35;
                for upper in [true, false] {
                    polygon.clear();
                    polygon_weights.clear();
                    for edge in 0..3 {
                        let next = (edge + 1) % 3;
                        let inside = if upper {
                            distances[edge] >= 0.
                        } else {
                            distances[edge] <= 0.
                        };
                        let next_inside = if upper {
                            distances[next] >= 0.
                        } else {
                            distances[next] <= 0.
                        };
                        if inside {
                            polygon.push(posed[edge]);
                            if inherited_colors.is_some() {
                                polygon_weights.push(weights[edge]);
                            }
                        }
                        if inside != next_inside {
                            let t = seam_intersection(rest[edge], rest[next]);
                            let a = posed[edge];
                            let b = posed[next];
                            let bind = rest[edge].lerp(rest[next], t);
                            let existing = inherited[edge] * (1. - t) + inherited[next] * t;
                            let desired = if upper {
                                Vec3::ZERO
                            } else {
                                factor(Vec3::new(
                                    bind.x,
                                    crate::female_face::mouth_seam(bind.x) - 0.000_001,
                                    bind.z,
                                ))
                            };
                            let correction = head.transform_vector3(desired - existing);
                            polygon.push(SceneVertex {
                                position: (Vec3::from_array(a.position)
                                    .lerp(Vec3::from_array(b.position), t)
                                    + correction)
                                    .to_array(),
                                uv: std::array::from_fn(|i| a.uv[i] * (1. - t) + b.uv[i] * t),
                                color: std::array::from_fn(|i| {
                                    a.color[i] * (1. - t) + b.color[i] * t
                                }),
                            });
                            if inherited_colors.is_some() {
                                polygon_weights.push(weights[edge] * (1. - t) + weights[next] * t);
                            }
                        }
                    }
                    if inner_lip {
                        for vertex in &mut polygon {
                            vertex.uv = [-1., 0.36];
                            vertex.color = [0.35, 0.085, 0.10, 1.];
                        }
                    }
                    let base = u32::try_from(vertices.len()).expect("lip vertices");
                    if debug_bind
                        && [119594_u32, 119588, 114385]
                            .into_iter()
                            .any(|id| id >= base && id < base + polygon.len() as u32)
                    {
                        eprintln!(
                            "LIP BIND base={base} upper={upper} inner={inner_lip} rest={rest:?} normal={bind_normal:?}"
                        );
                    }
                    if !inner_lip && let Some(bindings) = inherited_colors.as_deref_mut() {
                        bindings.extend(polygon_weights.iter().enumerate().map(|(i, w)| {
                            voxy_render::SurfaceColorBinding {
                                sources: ids,
                                target: base + i as u32,
                                weights: w.to_array(),
                                padding: 0.,
                            }
                        }));
                    }
                    vertices.extend_from_slice(&polygon);
                    for i in 1..polygon.len().saturating_sub(1) {
                        indices.extend([
                            base,
                            base + u32::try_from(i).unwrap(),
                            base + u32::try_from(i + 1).unwrap(),
                        ]);
                    }
                }
            }
        }
    }
}
/// Closest-point barycentrics, including edge and vertex Voronoi regions.
fn closest_triangle_weights(point: Vec3, triangle: [Vec3; 3]) -> Vec3 {
    let [a, b, c] = triangle;
    let ab = b - a;
    let ac = c - a;
    if ab.cross(ac).length_squared() < 1e-20 {
        let nearest = triangle
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.distance_squared(point)
                    .total_cmp(&b.distance_squared(point))
            })
            .unwrap()
            .0;
        return [Vec3::X, Vec3::Y, Vec3::Z][nearest];
    }
    let ap = point - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0. && d2 <= 0. {
        return Vec3::X;
    }
    let bp = point - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0. && d4 <= d3 {
        return Vec3::Y;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0. && d1 >= 0. && d3 <= 0. {
        let v = d1 / (d1 - d3);
        return Vec3::new(1. - v, v, 0.);
    }
    let cp = point - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0. && d5 <= d6 {
        return Vec3::Z;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0. && d2 >= 0. && d6 <= 0. {
        let w = d2 / (d2 - d6);
        return Vec3::new(1. - w, 0., w);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0. && d4 - d3 >= 0. && d5 - d6 >= 0. {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return Vec3::new(0., 1. - w, w);
    }
    let denominator = va + vb + vc;
    if denominator.abs() < 1e-20 {
        return Vec3::X;
    }
    let v = vb / denominator;
    let w = vc / denominator;
    Vec3::new(1. - v - w, v, w)
}
fn seam_distance(point: Vec3) -> f32 {
    point.y - crate::female_face::mouth_seam(point.x)
}
fn seam_intersection(a: Vec3, b: Vec3) -> f32 {
    let mut low = 0.;
    let mut high = 1.;
    let positive = seam_distance(a) >= 0.;
    for _ in 0..24 {
        let middle = (low + high) * 0.5;
        if (seam_distance(a.lerp(b, middle)) >= 0.) == positive {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) * 0.5
}
fn is_seal(points: [Vec3; 3]) -> bool {
    let center = (points[0] + points[1] + points[2]) / 3.;
    let crosses = points.iter().any(|&p| seam_distance(p) < 0.)
        && points.iter().any(|&p| seam_distance(p) >= 0.);
    // Include the narrow adjoining lip band, so nonlinear jaw weights are
    // resolved inside its triangles instead of leaving a coarse inner shelf.
    let adjoining = seam_distance(center).abs() < 0.003 && center.z > 0.150 && center.z < 0.155;
    center.x.abs() < 0.032 && center.z > 0.132 && (crosses || adjoining)
}
/// Remove sealed lip triangles for replacement with two clipped lip surfaces.
/// The bind-pose replacement covers the same surface; source OBJ stays intact.
/// The topology is chosen once, so opening the jaw does not resize GPU buffers.
pub fn open_mouth_surface(vertices: &[SceneVertex], indices: &mut Vec<u32>) -> usize {
    let before = indices.len();
    let mut kept = Vec::with_capacity(before);
    for triangle in indices.chunks_exact(3) {
        let points: [Vec3; 3] =
            std::array::from_fn(|i| Vec3::from_array(vertices[triangle[i] as usize].position));
        if !is_seal(points) {
            kept.extend_from_slice(triangle);
        }
    }
    *indices = kept;
    (before - indices.len()) / 3
}
// Local tube basis and endpoint notation.
fn groom_noise(seed: usize) -> f32 {
    let mut bits = (seed as u32).wrapping_add(0x9e37_79b9);
    bits = (bits ^ (bits >> 16)).wrapping_mul(0x85eb_ca6b);
    bits = (bits ^ (bits >> 13)).wrapping_mul(0xc2b2_ae35);
    bits ^= bits >> 16;
    (bits >> 8) as f32 / 16_777_215.
}
/// Sideways lean of a lash tip toward the middle of its tuft, in metres along the
/// lid. Rows are offset so tufts of neighbouring rows interleave.
fn lash_tuft_lean(t: f32, row: usize, seed: usize) -> f32 {
    let phase = t * LASH_TUFTS + 0.37 * row as f32;
    let tuft = phase.floor();
    let from_middle = phase - tuft - 0.5;
    let gather = 0.22 + 0.34 * groom_noise(tuft as usize * 31 + row * 7 + 4409);
    // A few strays cross their neighbours instead of joining them.
    let stray = if groom_noise(seed + 2957) < 0.12 {
        -0.7
    } else {
        1.
    };
    -from_middle / LASH_TUFTS * LASH_LINE_M * gather * stray
}

fn lash_rotation(blink: f32) -> Quat {
    Quat::from_rotation_x(1.45 * blink.clamp(0., 1.))
}

// Bound the transverse curl by each strand's own length. The former fixed
// bow could reverse the root tangent on short corner lashes and form a hook.
fn lash_bend(direction: Vec3, lower: bool, seed: usize) -> Vec3 {
    let curl = 0.7 + 0.6 * groom_noise(seed + 1201);
    let lateral = 0.0005 * (groom_noise(seed + 1601) - 0.5);
    Vec3::new(
        lateral * if lower { 0.5 } else { 1. },
        -direction.y * (0.11 * curl),
        direction.z * (0.14 * curl),
    )
}

// The root follows the posed triangle. Near closure, constrain its orientation
// around a lid hinge to avoid following local fold inversions as a rigid turn.
// The allowance is an artistic rig limit, not measured anatomy.
const CLOSED_LASH_DEVIATION: f32 = 0.12;
fn constrain_lash_rotation(surface: Quat, hinge: Quat, blink: f32) -> Quat {
    let angle = surface.angle_between(hinge);
    let limited = if angle > CLOSED_LASH_DEVIATION {
        hinge.slerp(surface, CLOSED_LASH_DEVIATION / angle)
    } else {
        surface
    };
    let t = ((blink - 0.5) / 0.5).clamp(0., 1.);
    surface.slerp(limited, t * t * (3. - 2. * t)).normalize()
}

fn skin_frame(triangle: [Vec3; 3]) -> Option<Quat> {
    let tangent = (triangle[1] - triangle[0]).try_normalize()?;
    let normal = (triangle[1] - triangle[0])
        .cross(triangle[2] - triangle[0])
        .try_normalize()?;
    let bitangent = normal.cross(tangent);
    Some(Quat::from_mat3(&Mat3::from_cols(tangent, bitangent, normal)).normalize())
}
#[cfg(test)]
mod tests {
    #[test]
    fn lash_contact_preserves_root_and_clears_a_plane_with_its_radius() {
        let skin = physics::hair::TriangleMesh::new(
            &[
                [-0.1, -0.1, 0.],
                [0.1, -0.1, 0.],
                [0.1, 0.1, 0.],
                [-0.1, 0.1, 0.],
            ],
            &[[0, 1, 2], [0, 2, 3]],
        )
        .unwrap();
        let root = Vec3::new(0., 0., 0.0002);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        curved_lash(
            &mut vertices,
            &mut indices,
            root,
            Vec3::new(0., 0.004, -0.0004),
            Vec3::new(0., 0., 0.0001),
            Some((&skin, Vec3::Z, &[])),
            0.000035,
            [1.; 4],
        );
        let center = vertices[..6]
            .iter()
            .map(|v| Vec3::from_array(v.position))
            .sum::<Vec3>()
            / 6.;
        assert!(center.distance(root) < 1e-8);
        assert!(
            vertices
                .iter()
                .all(|v| v.position.iter().all(|x| x.is_finite()) && v.position[2] >= 0.0000099)
        );
        voxy_render::SceneMesh::new(vertices, indices).unwrap();
    }
    #[test]
    fn gingival_arch_is_closed_connected_and_faces_outward() {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        append_gingival_arch(&mut vertices, &mut indices, Mat4::IDENTITY, 0.649, false);
        let mut edges = std::collections::HashMap::<(u32, u32), (usize, i32)>::new();
        for triangle in indices.chunks_exact(3) {
            let p = triangle
                .iter()
                .map(|&i| Vec3::from_array(vertices[i as usize].position))
                .collect::<Vec<_>>();
            assert!((p[1] - p[0]).cross(p[2] - p[0]).length_squared() > 1e-18);
            for k in 0..3 {
                let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
                let entry = edges.entry((a.min(b), a.max(b))).or_default();
                entry.0 += 1;
                entry.1 += if a < b { 1 } else { -1 };
            }
        }
        assert!(
            edges
                .values()
                .all(|&(count, orientation)| count == 2 && orientation == 0)
        );
        let mut neighbours = vec![Vec::new(); vertices.len()];
        for &(a, b) in edges.keys() {
            neighbours[a as usize].push(b as usize);
            neighbours[b as usize].push(a as usize);
        }
        let mut visited = vec![false; vertices.len()];
        let mut pending = vec![0];
        while let Some(i) = pending.pop() {
            if visited[i] {
                continue;
            }
            visited[i] = true;
            pending.extend(neighbours[i].iter().copied());
        }
        assert!(visited.iter().all(|&v| v));
        let triangle = &indices[64 * 16 * 6..64 * 16 * 6 + 3];
        let p: Vec<_> = triangle
            .iter()
            .map(|&i| Vec3::from_array(vertices[i as usize].position))
            .collect();
        assert!((p[1] - p[0]).cross(p[2] - p[0]).z > 0.);
        assert_eq!(
            vertices.len() as isize - edges.len() as isize + (indices.len() / 3) as isize,
            2
        );
        if let Some(path) = std::env::var_os("VOXY_GUM_MESH_CAPTURE") {
            let positions: Vec<_> = vertices.iter().map(|v| v.position).collect();
            std::fs::write(path, serde_json::to_vec(&(positions, &indices)).unwrap()).unwrap();
        }
        SceneMesh::new(vertices, indices).unwrap();
    }
    #[test]
    fn crown_contact_excludes_fissure_space_but_keeps_cusps_and_cervical_face() {
        let frame =
            Mat4::from_translation(Vec3::new(0.01, 0.64, 0.13)) * Mat4::from_rotation_y(0.4);
        for tooth in [3, 5] {
            for lower in [false, true] {
                let crown = CrownEnvelope {
                    inverse: frame.inverse(),
                    radii: Vec3::new(0.0031, 0.0026, 0.0033),
                    tooth,
                    lower,
                };
                let sign = if lower { 1. } else { -1. };
                let contains = |p| crown.contains(frame.transform_point3(p));
                assert!(!contains(Vec3::new(0., sign * 0.0024, 0.)));
                assert!(contains(Vec3::new(0., sign * 0.0020, 0.)));
                assert!(contains(Vec3::new(0.0012, sign * 0.0024, 0.0012)));
                assert!(contains(Vec3::new(0., -sign * 0.0024, 0.)));
                assert!(!contains(Vec3::new(0.004, 0., 0.)));
            }
        }
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn actual_lash_curls_never_reverse_the_open_lid_root_tangent() {
        let asset = ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            ObjLimits::default(),
        )
        .unwrap();
        let features = FaceFeatures::new(asset.mesh.vertices(), asset.mesh.indices());
        let mut checked = 0;
        for (index, strand) in features.strands.iter().enumerate() {
            if !matches!(strand.kind, Kind::Lash | Kind::LowerLash) {
                continue;
            }
            let bend = lash_bend(
                strand.direction,
                matches!(strand.kind, Kind::LowerLash),
                index,
            );
            for step in 0..=32 {
                let t = step as f32 / 32.;
                let tangent = strand.direction + bend * (4. - 8. * t);
                assert!(
                    tangent.y * strand.direction.y > 0.,
                    "lash {index} hooks back into its lid at {t}"
                );
                assert!(
                    tangent.z > 0.,
                    "lash {index} doubles back toward the eye at {t}"
                );
            }
            checked += 1;
        }
        assert_eq!(checked, 2 * LASHES_PER_SIDE);
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn actual_closed_lash_contact_does_not_form_sharp_segment_reversals() {
        let mut preview = crate::face_preview::FacePreview::new().unwrap();
        for closure in [0., 0.5, 1.] {
            let mesh = preview
                .sample_blink(0., Vec3::new(0.033, 0.714, 0.20), closure)
                .unwrap();
            let lashes: Vec<_> = mesh
                .vertices()
                .iter()
                .filter(|v| v.uv == [-0.25, 0.45])
                .collect();
            assert_eq!(lashes.len(), 2 * LASHES_PER_SIDE * 102);
            for (strand, vertices) in lashes.chunks_exact(102).enumerate() {
                let centers: Vec<_> = vertices
                    .chunks_exact(6)
                    .map(|ring| {
                        ring.iter()
                            .map(|v| Vec3::from_array(v.position))
                            .sum::<Vec3>()
                            / 6.
                    })
                    .collect();
                for span in 0..centers.len() - 2 {
                    let a = (centers[span + 1] - centers[span]).normalize();
                    let b = (centers[span + 2] - centers[span + 1]).normalize();
                    assert!(
                        a.dot(b) > std::f32::consts::FRAC_1_SQRT_2,
                        "lash {strand} at closure {closure}, span {span} bends over 45 degrees"
                    );
                }
            }
        }
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn actual_upper_lash_tips_point_down_at_full_closure() {
        let asset = ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            ObjLimits::default(),
        )
        .unwrap();
        let features = FaceFeatures::new(asset.mesh.vertices(), asset.mesh.indices());
        let contour =
            crate::female_face::LidContour::new(asset.mesh.vertices(), asset.mesh.indices());
        let mut posed = asset.mesh.vertices().to_vec();
        let count = posed.len();
        crate::female_face::deform_with_contour(
            &mut posed,
            count,
            crate::female_face::FacePose {
                blink: 1.,
                ..Default::default()
            },
            Some(&contour),
        );
        for strand in features
            .strands
            .iter()
            .filter(|s| matches!(s.kind, Kind::Lash))
        {
            let frame =
                skin_frame(strand.roots.map(|i| Vec3::from_array(posed[i].position))).unwrap();
            let rotation = constrain_lash_rotation(
                frame * strand.bind_frame.conjugate(),
                lash_rotation(1.),
                1.,
            );
            assert!(
                (rotation * strand.direction).y < 0.,
                "upper lash points up at full closure"
            );
        }
    }
    #[test]
    fn closed_lash_rotation_limits_fold_twist_and_preserves_head_motion() {
        let head = Quat::from_rotation_y(0.7);
        let hinge = head * lash_rotation(1.);
        let surface = head * Quat::from_rotation_x(-0.9);
        let closed = constrain_lash_rotation(surface, hinge, 1.);
        assert!(closed.angle_between(hinge) <= CLOSED_LASH_DEVIATION + 0.00001);
        assert!(constrain_lash_rotation(surface, hinge, 0.).angle_between(surface) < 0.001);
        let local = constrain_lash_rotation(head.conjugate() * surface, lash_rotation(1.), 1.);
        assert!((head * local).angle_between(closed) < 0.001);
    }
    #[test]
    fn lash_attachment_frame_tracks_rigid_motion_and_rejects_collapsed_skin() {
        let triangle = [Vec3::ZERO, Vec3::X * 0.002, Vec3::Y * 0.001];
        let bind = skin_frame(triangle).unwrap();
        let motion = Quat::from_rotation_y(0.4) * Quat::from_rotation_x(0.8);
        let posed = triangle.map(|p| motion * p + Vec3::new(0.1, 0.7, 0.13));
        let transport = skin_frame(posed).unwrap() * bind.conjugate();
        let direction = Vec3::new(0.001, 0.004, 0.003);
        assert!((transport * direction - motion * direction).length() < 1e-7);
        assert!(((transport * direction).length() - direction.length()).abs() < 1e-7);
        assert!(skin_frame([Vec3::ZERO; 3]).is_none());
    }
    #[test]
    fn blink_rotates_lash_shape_without_shortening_it() {
        let direction = Vec3::new(0.001, 0.004, 0.003);
        let bend = Vec3::new(0., -0.0018, 0.0012);
        for closure in [0., 0.25, 0.5, 0.75, 1.] {
            let rotation = lash_rotation(closure);
            for t in [0.25, 0.5, 0.75, 1.] {
                let before = direction * t + bend * (4. * t * (1. - t));
                let after = rotation * direction * t + rotation * bend * (4. * t * (1. - t));
                assert!((before.length() - after.length()).abs() < 1e-7);
            }
        }
        assert!((lash_rotation(1.) * direction).y < 0.);
    }
    use super::*;
    use voxy_render::{ObjAsset, ObjLimits, SceneMesh};
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn rendered_follicle_follows_animated_triangle_without_vertex_snapping() {
        let asset = ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            ObjLimits::default(),
        )
        .unwrap();
        let features = FaceFeatures::new(asset.mesh.vertices(), asset.mesh.indices());
        let strand = features.strands[0];
        let normals = vec![Vec3::Z; asset.mesh.vertices().len()];
        let render = |body: &[SceneVertex]| {
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            features.append(
                body,
                &normals,
                &mut vertices,
                &mut indices,
                Mat4::IDENTITY,
                Default::default(),
            );
            vertices[..4]
                .iter()
                .map(|v| Vec3::from_array(v.position))
                .sum::<Vec3>()
                / 4.
        };
        let rest = render(asset.mesh.vertices());
        let mut body = asset.mesh.vertices().to_vec();
        for (component, index) in strand.roots.iter().enumerate() {
            body[*index].position[1] += 0.002 * (component as f32 + 1.);
        }
        let moved = render(&body);
        let expected = 0.002 * (strand.weights.x + 2. * strand.weights.y + 3. * strand.weights.z);
        assert!((moved.y - rest.y - expected).abs() < 0.0000002);
    }
    #[test]
    fn follicle_projection_handles_surface_edges_and_degenerate_triangles() {
        let triangle = [Vec3::ZERO, Vec3::X, Vec3::Y];
        assert!(
            closest_triangle_weights(Vec3::new(0.2, 0.3, 1.), triangle)
                .distance(Vec3::new(0.5, 0.2, 0.3))
                < 1e-6
        );
        for point in [Vec3::new(2., 2., 1.), Vec3::new(-1., 0.2, 0.), Vec3::ZERO] {
            let weights = closest_triangle_weights(point, triangle);
            assert!(
                weights.is_finite()
                    && weights.min_element() >= 0.
                    && (weights.element_sum() - 1.).abs() < 1e-6
            );
        }
        assert!(closest_triangle_weights(Vec3::Z, [Vec3::ZERO; 3]).is_finite());
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn actual_follicles_have_distributed_surface_anchors() {
        let asset = ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            ObjLimits::default(),
        )
        .unwrap();
        let features = FaceFeatures::new(asset.mesh.vertices(), asset.mesh.indices());
        assert!(features.strands.iter().all(|s| s.weights.is_finite()
            && s.weights.min_element() >= -1e-6
            && (s.weights.element_sum() - 1.).abs() < 1e-5));
        let interior = features
            .strands
            .iter()
            .filter(|s| s.weights.min_element() > 0.01)
            .count();
        assert!(
            interior > 40,
            "only {interior} follicles projected inside faces"
        );
    }
    #[test]
    fn curved_seam_intersection_is_shared_by_both_lip_boundaries() {
        let a = Vec3::new(0.005, 0.648, 0.15);
        let b = Vec3::new(0.007, 0.643, 0.153);
        let t = seam_intersection(a, b);
        assert!(t > 0. && t < 1.);
        let forward = a.lerp(b, t);
        let reverse = b.lerp(a, seam_intersection(b, a));
        assert!(forward.distance(reverse) < 0.0000002);
        assert!(seam_distance(forward).abs() < 0.0000001);
        assert!(crate::female_face::mouth_seam(0.007) > crate::female_face::mouth_seam(0.026));
    }
    #[test]
    fn incisor_has_broad_cutting_edge_and_enamel_material() {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        tooth_crown(
            &mut vertices,
            &mut indices,
            Mat4::IDENTITY,
            Vec3::new(0.0023, 0.0034, 0.0016),
            0,
            false,
        );
        let edge: Vec<_> = vertices
            .iter()
            .filter(|v| v.position[1] < -0.0031)
            .collect();
        assert!(edge.iter().any(|v| v.position[0] > 0.0015));
        assert!(edge.iter().any(|v| v.position[0] < -0.0015));
        assert!(
            vertices
                .iter()
                .all(|v| v.uv[0] == -1. && (0.24..=0.320001).contains(&v.uv[1]))
        );
        let contact = CrownEnvelope {
            inverse: Mat4::IDENTITY,
            radii: Vec3::new(0.0023, 0.0034, 0.0016) + Vec3::splat(0.0002),
            tooth: 0,
            lower: false,
        };
        assert!(
            vertices
                .iter()
                .all(|v| contact.contains(Vec3::from_array(v.position))),
            "labial lobes must remain inside the tongue contact envelope"
        );
        SceneMesh::new(vertices, indices).unwrap();
    }
    #[test]
    fn posterior_crowns_have_inward_fissures_and_mirrored_cutting_faces() {
        let mut captured = Vec::new();
        for tooth in [3, 5] {
            let build = |lower| {
                let mut vertices = Vec::new();
                let mut indices = Vec::new();
                tooth_crown(
                    &mut vertices,
                    &mut indices,
                    Mat4::IDENTITY,
                    Vec3::new(0.0031, 0.0026, 0.0033),
                    tooth,
                    lower,
                );
                SceneMesh::new(vertices, indices).unwrap()
            };
            let upper = build(false);
            let lower = build(true);
            captured.push((
                tooth,
                lower
                    .vertices()
                    .iter()
                    .map(|v| v.position)
                    .collect::<Vec<_>>(),
                lower.indices().to_vec(),
            ));
            assert_eq!(upper.indices(), lower.indices());
            for mesh in [&upper, &lower] {
                let sign = if std::ptr::eq(mesh, &raw const upper) {
                    -1.
                } else {
                    1.
                };
                let center = mesh
                    .vertices()
                    .iter()
                    .find(|v| {
                        v.position[0].abs() < 1e-7
                            && v.position[2].abs() < 1e-7
                            && v.position[1] * sign > 0.
                    })
                    .unwrap();
                assert!((center.position[1].abs() - 0.0021).abs() < 1e-6);
                assert!(
                    mesh.vertices()
                        .iter()
                        .any(|v| v.position[1] * sign > 0.0023),
                    "cusps must stand above the central fissure"
                );
                assert!(
                    mesh.vertices()
                        .iter()
                        .all(|v| v.position[1].abs() <= 0.0026001)
                );
            }
        }
        if let Some(path) = std::env::var_os("VOXY_DENTAL_MESH_CAPTURE") {
            std::fs::write(path, serde_json::to_vec(&captured).unwrap()).unwrap();
        }
    }
    #[test]
    fn tongue_motion_preserves_topology_and_closed_mouth_rest() {
        let build = |jaw, lift, forward| {
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            append_oral_anatomy_pose(
                &mut vertices,
                &mut indices,
                Mat4::IDENTITY,
                crate::female_face::FacePose {
                    jaw,
                    tongue_lift: lift,
                    tongue_forward: forward,
                    ..Default::default()
                },
            );
            (vertices, indices)
        };
        assert_eq!(build(0., 0., 0.), build(0., 1., 1.));
        let rest = build(0.8, 0., 0.);
        let active = build(0.8, 0.7, 0.65);
        assert_eq!(rest.1, active.1);
        assert!(
            rest.0
                .iter()
                .zip(&active.0)
                .any(|(a, b)| b.position[2] - a.position[2] > 0.003)
        );
        assert!(
            active
                .0
                .iter()
                .all(|v| Vec3::from_array(v.position).is_finite())
        );
    }
    #[test]
    fn buccal_aperture_keeps_upper_edge_and_corners_fixed() {
        let front = |jaw| {
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            append_oral_anatomy(&mut vertices, &mut indices, Mat4::IDENTITY, jaw);
            vertices
                .iter()
                .filter(|v| v.uv == [-1., 0.42])
                .take(24)
                .map(|v| Vec3::from_array(v.position))
                .collect::<Vec<_>>()
        };
        let closed = front(0.);
        let open = front(1.);
        for segment in 0..=12 {
            assert!(
                closed[segment].distance(open[segment]) < 1e-7,
                "upper edge/corner moved at segment {segment}"
            );
        }
        assert!(closed[18].y - open[18].y > 0.009);
        assert!(closed[18].z - open[18].z > 0.0019);
    }
    #[test]
    fn buccal_lining_and_pharynx_share_the_same_boundary() {
        for jaw in [0., 0.45, 0.9, 1.] {
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            append_oral_anatomy(&mut vertices, &mut indices, Mat4::IDENTITY, jaw);
            let lining: Vec<_> = vertices.iter().filter(|v| v.uv == [-1., 0.42]).collect();
            let throat: Vec<_> = vertices.iter().filter(|v| v.uv == [-1., 0.55]).collect();
            assert_eq!(lining.len(), 9 * 24);
            assert_eq!(throat.len(), 9 * 24);
            for segment in 0..24 {
                let a = Vec3::from_array(lining[8 * 24 + segment].position);
                let b = Vec3::from_array(throat[segment].position);
                assert!(
                    a.distance(b) < 1e-7,
                    "jaw={jaw} segment={segment}: {a:?} vs {b:?}"
                );
            }
        }
    }
    #[test]
    fn oral_anatomy_keeps_topology_and_moves_lower_jaw() {
        let build = |jaw| {
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            append_oral_anatomy(&mut vertices, &mut indices, Mat4::IDENTITY, jaw);
            SceneMesh::new(vertices, indices).unwrap()
        };
        let closed = build(0.);
        let open = build(1.);
        assert_eq!(closed.indices(), open.indices());
        let fixed = closed
            .vertices()
            .iter()
            .zip(open.vertices())
            .filter(|(a, b)| a.position == b.position)
            .count();
        let lowered = closed
            .vertices()
            .iter()
            .zip(open.vertices())
            .filter(|(a, b)| a.position[1] - b.position[1] > 0.009)
            .count();
        assert!(
            fixed > 2500,
            "upper arch and palate should remain attached to skull"
        );
        assert!(lowered > 2500, "lower teeth and gingiva should follow jaw");
        assert!(
            open.vertices().iter().any(|v| v.position[2] < 0.085),
            "pharynx must have depth"
        );
    }
    #[test]
    fn split_upper_lip_does_not_inherit_posterior_lower_lip_roll() {
        let original = [
            Vec3::new(-0.001, 0.648, 0.150),
            Vec3::new(0.001, 0.648, 0.150),
            Vec3::new(0., 0.644, 0.150),
        ];
        let mut body: Vec<_> = original
            .iter()
            .map(|p| SceneVertex {
                position: p.to_array(),
                uv: [0.; 2],
                color: [1.; 4],
            })
            .collect();
        let pose = crate::female_face::FacePose {
            jaw: 1.,
            ..Default::default()
        };
        crate::female_face::deform(&mut body, 3, pose);
        let features = FaceFeatures {
            strands: Vec::new(),
            lash_motion: Vec::new(),
            seams: vec![([0, 1, 2], original)],
            eye_tissue: Default::default(),
            lash_skin_vertices: Vec::new(),
            lash_skin_triangles: Vec::new(),
            lash_contact_cache: Default::default(),
        };
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        features.append_lips(&body, &mut vertices, &mut indices, Mat4::IDENTITY, pose);
        let upper: Vec<_> = vertices.iter().filter(|v| v.position[1] > 0.645).collect();
        assert!(!upper.is_empty());
        assert!(
            upper.iter().all(|v| (v.position[2] - 0.150).abs() < 2e-7),
            "upper lip inherited lower-lip Z displacement"
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn neutral_lip_split_preserves_original_surface_area() {
        let asset = ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            ObjLimits::default(),
        )
        .unwrap();
        let features = FaceFeatures::new(asset.mesh.vertices(), asset.mesh.indices());
        let area = |points: [Vec3; 3]| {
            (points[1] - points[0])
                .cross(points[2] - points[0])
                .length()
                * 0.5
        };
        let reference: f32 = features.seams.iter().map(|(_, p)| area(*p)).sum();
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        features.append_lips(
            asset.mesh.vertices(),
            &mut vertices,
            &mut indices,
            Mat4::IDENTITY,
            Default::default(),
        );
        let split: f32 = indices
            .chunks_exact(3)
            .map(|ids| {
                area(std::array::from_fn(|i| {
                    Vec3::from_array(vertices[ids[i] as usize].position)
                }))
            })
            .sum();
        assert!((reference - split).abs() / reference < 1e-5);
        SceneMesh::new(vertices, indices).unwrap();
    }
    #[test]
    fn opening_preserves_the_rest_of_the_source_mesh() {
        let asset = ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            ObjLimits::default(),
        )
        .unwrap();
        let original = asset.mesh.indices();
        let mut indices = original.to_vec();
        let count = open_mouth_surface(asset.mesh.vertices(), &mut indices);
        assert!(
            (50..400).contains(&count),
            "mouth aperture removed {count} triangles"
        );
        assert!(indices.len() > original.len() * 99 / 100);
        SceneMesh::new(asset.mesh.vertices().to_vec(), indices.clone()).unwrap();
        assert_eq!(open_mouth_surface(asset.mesh.vertices(), &mut indices), 0);
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn attachments_follow_surface_and_topology_is_stable() {
        let asset = ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            ObjLimits::default(),
        )
        .unwrap();
        let features = FaceFeatures::new(asset.mesh.vertices(), asset.mesh.indices());
        assert_eq!(
            features.strands.len(),
            2 * (BROW_STRANDS + LASHES_PER_SIDE + 110)
        );
        let lower: Vec<_> = features
            .strands
            .iter()
            .filter(|s| matches!(s.kind, Kind::LowerLash))
            .collect();
        assert_eq!(
            lower.len(),
            2 * (LOWER_LASH_ROWS[0].0 + LOWER_LASH_ROWS[1].0)
        );
        for strand in lower {
            assert!(strand.direction.y < 0.);
            assert!(strand.side == -1. || strand.side == 1.);
            let root = strand
                .roots
                .iter()
                .enumerate()
                .map(|(k, &i)| {
                    Vec3::from_array(asset.mesh.vertices()[i].position) * strand.weights[k]
                })
                .sum::<Vec3>();
            assert_eq!(strand.side, root.x.signum());
            assert!(
                (0.018..=0.049).contains(&root.x.abs()),
                "lower lash escaped to nose or temple: {root:?}"
            );
            assert!(
                (0.704..=0.712).contains(&root.y),
                "lower lash escaped the lower rim: {root:?}"
            );
        }
        let normals = vec![Vec3::Z; asset.mesh.vertices().len()];
        let mut previous = None;
        for blink in [0., 0.5, 1.] {
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            features.append(
                asset.mesh.vertices(),
                &normals,
                &mut vertices,
                &mut indices,
                Mat4::IDENTITY,
                crate::female_face::FacePose {
                    blink,
                    jaw: 0.55,
                    ..Default::default()
                },
            );
            let mesh = SceneMesh::new(vertices, indices).unwrap();
            if let Some((v, i)) = previous {
                assert_eq!(mesh.vertices().len(), v);
                assert_eq!(mesh.indices().len(), i);
            }
            previous = Some((mesh.vertices().len(), mesh.indices().len()));
            assert_eq!(
                mesh.vertices()
                    .iter()
                    .filter(|v| v.uv == [-0.25, 0.45])
                    .count(),
                2 * LASHES_PER_SIDE * 102
            );
            let brows = mesh.vertices().iter().filter(|v| v.uv == [-0.25, 0.59]);
            assert_eq!(brows.clone().count(), 2 * BROW_STRANDS * 5 * 4);
            assert!(
                brows
                    .into_iter()
                    .all(|v| Vec3::from_array(v.position).is_finite())
            );
            assert!(mesh.vertices().iter().all(|v| v.uv == [0.; 2]
                || v.uv == [-0.25, 0.45]
                || v.uv == [-0.25, 0.59]
                || (v.uv[0] == -1. && (0.15..=0.9).contains(&v.uv[1]))
                || ((-1.4..=-1.2).contains(&v.uv[0]) && (0.0..=1.0).contains(&v.uv[1]))));
        }
    }
}

#[cfg(test)]
mod inertial_lash_regression {
    use super::*;
    #[test]
    fn lashes_respond_to_acceleration_and_settle_without_moving_the_attachment() {
        let strand = Strand {
            roots: [0, 1, 2],
            weights: Vec3::new(1., 0., 0.),
            direction: Vec3::Y * 0.005,
            radius: 0.00004,
            kind: Kind::Lash,
            side: 1.,
            bind_frame: Quat::IDENTITY,
        };
        let mut features = FaceFeatures {
            strands: vec![strand],
            lash_motion: vec![
                physics_bio::secondary_motion::SecondaryMotion::new(
                    physics_bio::secondary_motion::Config {
                        frequency: 24.,
                        damping_ratio: 0.3,
                    },
                )
                .unwrap(),
            ],
            seams: vec![],
            eye_tissue: Default::default(),
            lash_skin_vertices: vec![],
            lash_skin_triangles: vec![],
            lash_contact_cache: Default::default(),
        };
        let original = format!("{:?}", features.lash_motion);
        let discarded = features.prepare_lashes(1. / 240., [0., 20., 0.]).unwrap();
        assert!(discarded[0].offset()[1].abs() > 0.);
        assert_eq!(format!("{:?}", features.lash_motion), original);
        drop(discarded); // A sibling skin/hair candidate was rejected.
        assert!(features.prepare_lashes(f64::NAN, [0.; 3]).is_err());
        assert_eq!(format!("{:?}", features.lash_motion), original);
        for _ in 0..12 {
            features.advance_lashes(1. / 240., [0., 20., 0.]).unwrap();
        }
        let peak = features.lash_motion[0].offset()[1].abs();
        assert!(peak > 1e-5 && peak < 0.001);
        for _ in 0..240 {
            features.advance_lashes(1. / 240., [0.; 3]).unwrap();
        }
        assert!(features.lash_motion[0].offset()[1].abs() < peak * 0.001);
        assert_eq!(features.strands[0].roots, strand.roots);
        assert_eq!(features.strands[0].weights, strand.weights);
    }
    #[test]
    #[ignore = "actual full face feature cache parity across deformation and motion"]
    fn full_face_contact_refit_matches_fresh_build_across_poses() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let rest = asset.mesh.vertices();
        let mut cached = FaceFeatures::new(rest, asset.mesh.indices());
        let mut fresh = FaceFeatures::new(rest, asset.mesh.indices());
        let contour = crate::female_face::LidContour::new(rest, asset.mesh.indices());
        let authored: Vec<_> = asset
            .normals
            .iter()
            .map(|n| Vec3::from_array(n.unwrap_or([0., 1., 0.])))
            .collect();
        let mut cached_ms = 0.;
        let mut fresh_ms = 0.;
        for (sample, blink) in [0., 0.5, 1., 0.25, 0., 1., 0.].into_iter().enumerate() {
            let pose = crate::female_face::FacePose {
                blink,
                jaw: (sample % 3) as f32 * 0.25,
                smile: (sample % 2) as f32 * 0.5,
                brow: (sample % 3) as f32 * 0.2,
                ..Default::default()
            };
            let head = Mat4::from_rotation_translation(
                Quat::from_rotation_y(sample as f32 * 0.12),
                Vec3::new(sample as f32 * 0.02, -0.03 * (sample % 2) as f32, 0.),
            );
            let mut body = rest.to_vec();
            crate::female_face::deform_with_contour(&mut body, rest.len(), pose, Some(&contour));
            for v in &mut body {
                v.position = head.transform_point3(Vec3::from(v.position)).to_array();
            }
            let normals: Vec<_> = authored
                .iter()
                .map(|n| head.transform_vector3(*n).normalize_or_zero())
                .collect();
            let parameters = if sample % 2 == 0 {
                crate::face_parameters::FaceParameters::default()
            } else {
                crate::face_parameters::FaceParameters::default().patched(&serde_json::json!({"lashes_length":1.2,"lashes_density":0.5,"brow_hair_thickness":1.3})).unwrap()
            };
            cached.advance_lashes(1. / 120., [2., -12., 1.]).unwrap();
            fresh.advance_lashes(1. / 120., [2., -12., 1.]).unwrap();
            fresh.lash_contact_cache.borrow_mut().take();
            let mut a = Vec::new();
            let mut ai = Vec::new();
            let mut b = Vec::new();
            let mut bi = Vec::new();
            let start = std::time::Instant::now();
            cached.append_configured(&body, &normals, &mut a, &mut ai, head, pose, &parameters);
            cached_ms += start.elapsed().as_secs_f64() * 1000.;
            let start = std::time::Instant::now();
            fresh.append_configured(&body, &normals, &mut b, &mut bi, head, pose, &parameters);
            fresh_ms += start.elapsed().as_secs_f64() * 1000.;
            assert!(
                cached.lash_contact_cache.borrow().is_some(),
                "contact fixture must be admitted"
            );
            assert!(a.len() > 20_000, "full facial geometry is required");
            assert_eq!(ai, bi, "feature topology changed at sample {sample}");
            assert_eq!(
                a, b,
                "refitted contacts changed feature geometry/material at sample {sample}"
            );
            eprintln!(
                "FACE CONTACT REFIT PARITY sample={sample} blink={blink} vertices={} indices={} exact=true",
                a.len(),
                ai.len()
            );
        }
        eprintln!(
            "FACE CONTACT REFIT TIMING samples=7 cached_total_ms={cached_ms:.3} fresh_total_ms={fresh_ms:.3} scope=feature_append_only_uncontrolled_host"
        );
    }
}
