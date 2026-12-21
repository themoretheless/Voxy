//! Cosserat guide rods with contacts against the animated anatomical surface.
use crate::hair_generator;
use crate::hair_parameters::FOLLOWERS_PER_GUIDE as FOLLOWERS;
use crate::hair_parameters::{
    HairParameters, hair_fibre_base_color, hair_fibre_encoding, hair_fibre_exposure,
    render_fibre_radius,
};
use glam::{Mat4, Quat, Vec3};
use physics::hair::{HairMaterial, HairRod, HairSystem, RootPose, TriangleMesh};
use std::collections::BTreeMap;
use voxy_render::SceneVertex;

#[derive(Debug)]
pub struct FemaleHair {
    system: HairSystem,
    #[cfg(test)]
    skip_mesh_contacts: bool,
    #[cfg(test)]
    roots: Vec<Vec3>,
    root_bindings: Vec<(usize, Vec3)>,
    targets: Vec<Vec3>,
    collider: TriangleMesh,
    render_offsets: Vec<Vec<Vec3>>,
    // Rebuilding a physical rod for a gait changes its stress-free positions
    // and the reference axis of parallel transport. The hairstyle is still
    // authored in the original scalp frame.
    groom_bind: Option<GaitBind>,
    groom_cache: ribbons::GroomCache,
    /// Round-36 scalp/follicle stubble sampled from the rest body mesh.
    scalp_stubble: ribbons::ScalpStubble,
    render_indices: Vec<u32>,
    /// Per-guide wrap/tie-band flag (empty for the canonical groom).
    wrap_guides: Vec<bool>,
    parameters: HairParameters,
}
#[derive(Debug)]
struct GaitBind {
    curves: Vec<Vec<[f64; 3]>>,
    head: Quat,
}

fn relative_root_rotation(head: Mat4, gait: Option<&GaitBind>) -> Quat {
    let orientation = Quat::from_mat4(&head).normalize();
    // RootPose is relative to the rod's stress-free frame. A rebased
    // rod already includes the initial gait rotation.
    gait.map_or(orientation, |bind| {
        (orientation * bind.head.conjugate()).normalize()
    })
}

// Only mutable simulation state travels through preparation. Groom/render data
// remains owned by FemaleHair and is never copied for a coupled transaction.
#[derive(Debug)]
pub struct PreparedHairStep {
    system: HairSystem,
    collider: TriangleMesh,
    targets: Vec<Vec3>,
}
#[cfg(test)]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FemaleHairCheckpoint {
    system: physics::hair::HairSystemCheckpoint,
    collider: physics::hair::TriangleMeshCheckpoint,
    targets: Vec<[f32; 3]>,
}

// A bare local offset is not invariant to reinitializing a director
// from the tangent. Express the rotated old offset in the new frame once,
// including the last ring (which shares its predecessor's frame).
fn rebase_followers(old: &HairRod, new: &HairRod, delta: Quat, offsets: &mut [Vec3]) {
    let rotation = |q: [f64; 4]| Quat::from_array(q.map(|x| x as f32));
    for (j, ring) in offsets.chunks_exact_mut(FOLLOWERS).enumerate() {
        let k = j.min(old.orientations().len() - 1);
        let basis =
            (rotation(new.orientations()[k]).conjugate() * delta * rotation(old.orientations()[k]))
                .normalize();
        for v in ring {
            *v = basis * *v;
        }
    }
}

// Leave capacity for scene preparation and the graphics driver on
// larger machines. Strand pairs are still resolved in guide order.
fn guide_workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(12))
}

fn install_tie(
    system: &mut HairSystem,
    params: &HairParameters,
    wraps: &[bool],
) -> Result<(), &'static str> {
    use crate::hair_parameters::{Hairstyle, TieStyle};
    let braid = params.style == Hairstyle::Braid && params.resolved_tie() == TieStyle::Braid;
    let tail = matches!(
        params.style,
        Hairstyle::HighPonytail | Hairstyle::LowPonytail
    ) && matches!(
        params.resolved_tie(),
        TieStyle::LowPonytail | TieStyle::HighPonytail | TieStyle::Ponytail
    );
    if !(braid || tail) || params.tie_hold <= 0. {
        return Ok(());
    }
    // A stiff strand still has no connection to a band. Hold the scalp
    // section in the moving head frame, then let it leave the tie freely.
    // The shorter bend into a high band needs a faster external response
    // than the gradual turn at the nape. The rates are in radians/second.
    let rate = (if braid { 400. } else { 760. }) * f64::from(params.tie_hold);
    let tie = hair_generator::tie_origin(params).as_dvec3();
    let rates = system
        .rods()
        .iter()
        .zip(wraps)
        .map(|(rod, &wrap)| {
            let stations = rod.rest_positions();
            if !wrap && rod.rest_lengths().iter().sum::<f64>() < 0.1 {
                return Vec::new();
            }
            // Use arc distance past the nearest knot. Height alone would also
            // bind low follicles and the returning turn of a high ponytail.
            let closest = stations
                .iter()
                .enumerate()
                .map(|(i, &p)| (i, (glam::DVec3::from_array(p) - tie).length_squared()))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap()
                .0;
            let mut row = vec![0.; stations.len()];
            let mut d = 0f64;
            for i in 1..stations.len() {
                if !wrap && i > closest {
                    d += rod.rest_lengths()[i - 1];
                }
                let k = ((d - 0.025) / 0.070).clamp(0., 1.);
                row[i] = rate * (1. - k * k * (3. - 2. * k));
            }
            row
        })
        .collect();
    system.set_root_frame_springs(rates)
}

impl FemaleHair {
    pub fn new(body: &[SceneVertex], indices: &[u32]) -> Result<Self, &'static str> {
        Self::new_parameterized(body, indices, Default::default())
    }
    pub fn new_parameterized(
        body: &[SceneVertex],
        indices: &[u32],
        parameters: crate::body_parameters::BodyParameters,
    ) -> Result<Self, &'static str> {
        Self::new_parameterized_with_groom(body, indices, parameters, false)
    }
    /// Candidate authoring retains both follicle coordinates. Native contact
    /// qualification is required before selecting it in the normal demo.
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub fn new_parameterized_with_groom(
        body: &[SceneVertex],
        indices: &[u32],
        parameters: crate::body_parameters::BodyParameters,
        preserve_follicle_coordinates: bool,
    ) -> Result<Self, &'static str> {
        parameters.validate()?;
        let morph = |p: [f64; 3]| {
            if parameters == Default::default() {
                p
            } else {
                parameters.transform(p.map(|x| x as f32)).map(f64::from)
            }
        };

        let mut normals = vec![Vec3::ZERO; body.len()];
        for t in indices.chunks_exact(3) {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let normal = (Vec3::from_array(body[b].position) - Vec3::from_array(body[a].position))
                .cross(Vec3::from_array(body[c].position) - Vec3::from_array(body[a].position));
            for i in [a, b, c] {
                normals[i] += normal;
            }
        }
        let mut scalp = BTreeMap::new();
        for (i, v) in body.iter().enumerate() {
            let p = Vec3::from_array(v.position);
            if p.y > 0.735
                && (p.z < 0.095 || p.y > 0.775 || p.x.abs() > 0.075)
                && normals[i]
                    .normalize_or_zero()
                    .dot((p - Vec3::new(0.0, 0.72, 0.055)).normalize_or_zero())
                    > 0.5
            {
                let cell = p.to_array().map(|x| (x / 0.010).floor() as i32);
                scalp.entry(cell).or_insert((
                    p + normals[i].normalize_or_zero() * 0.001,
                    (i, normals[i].normalize_or_zero() * 0.001),
                ));
            }
        }
        let (mut roots, mut root_bindings): (Vec<_>, Vec<_>) = scalp.into_values().unzip();
        let positions: Vec<_> = body
            .iter()
            .map(|v| morph(v.position.map(f64::from)))
            .collect();
        let triangles: Vec<_> = indices
            .chunks_exact(3)
            .map(|t| [t[0] as usize, t[1] as usize, t[2] as usize])
            .collect();
        let mut collider = TriangleMesh::new(&positions, &triangles)?;
        // Guide fitting requires a closed oriented collider; retain its actual
        // topology error instead of failing later with missing feature normals.
        collider.enable_closed_feature_normals()?;
        let mut rods = Vec::with_capacity(roots.len());
        for (i, root) in roots.iter().enumerate() {
            // A short front fringe stays above the eyes after gravitational
            // relaxation; long crown guides cannot hold a swept authoring curve
            // without product, braiding or additional styling constraints.
            let front_fringe = root.z > 0.03 && root.x.abs() < 0.08;
            let length = if front_fringe {
                0.035 + (root.y - 0.755).max(0.0) * 0.4
            } else {
                // Stable, nonperiodic layering avoids eleven repeating blunt
                // tip heights without changing guide density or solver order.
                let seed = (i as u32)
                    .wrapping_mul(747_796_405)
                    .wrapping_add(2_891_336_453);
                let word = ((seed >> ((seed >> 28) + 4)) ^ seed).wrapping_mul(277_803_737);
                let variation = ((word >> 22) ^ word) as f32 / u32::MAX as f32;
                0.24 + 0.085 * variation
            };
            // Author a scalp-following groom; actual mesh/strand contacts qualify its geometry.
            // The ellipsoid is used only for authoring the initial curve, never as a collider.
            let center = Vec3::new(0.0, 0.71, 0.06);
            let radii = Vec3::new(0.112, 0.12, 0.125);
            let local = (*root - center) / radii;
            let polar = (local.y / local.length()).clamp(-1.0, 1.0).acos();
            let azimuth = if local.x.abs() + local.z.abs() < 0.05 {
                -std::f32::consts::FRAC_PI_2
            } else {
                local.z.atan2(local.x)
            };
            let curve: Vec<_> = (0..=120)
                .map(|j| {
                    let distance = length * j as f32 / 120.0;
                    let angle = (polar + distance / 0.12).min(1.65);
                    let hanging = (distance - (1.65 - polar) * 0.12).max(0.0);
                    // Sweep front roots toward the sides and back, keeping the face clear.
                    let comb = (distance / 0.075).clamp(0.0, 1.0);
                    let comb = comb * comb * (3.0 - 2.0 * comb);
                    // A constant target collapses entire scalp meridians into
                    // coincident hanging curves. Route each hemisphere with a
                    // monotone angular map, including its posterior roots.
                    let target = if !preserve_follicle_coordinates {
                        if local.x >= 0.0 {
                            -0.6
                        } else {
                            -std::f32::consts::PI + 0.6
                        }
                    } else if local.x >= 0.0 {
                        -0.85 + 0.42 * azimuth
                    } else {
                        let angle = if azimuth < 0.0 {
                            azimuth + std::f32::consts::TAU
                        } else {
                            azimuth
                        };
                        std::f32::consts::PI + 0.85 + 0.42 * (angle - std::f32::consts::PI)
                    };
                    let turn = (target - azimuth + std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU)
                        - std::f32::consts::PI;
                    let azimuth = azimuth
                        + if preserve_follicle_coordinates || local.z > 0.0 {
                            turn * comb
                        } else {
                            0.0
                        };
                    // The second follicle coordinate remains a radial layer:
                    // crown fibres lie outside fibres rooted further down the scalp.
                    // Equal terminal polar angle must not erase this coordinate.
                    let layer = if preserve_follicle_coordinates {
                        0.012 * ((1.65 - polar) / 1.65).clamp(0.0, 1.0) * comb
                    } else {
                        0.0
                    };
                    let envelope = center
                        + Vec3::new(
                            (radii.x + layer) * angle.sin() * azimuth.cos(),
                            radii.y * angle.cos() - hanging,
                            (radii.z + layer) * angle.sin() * azimuth.sin(),
                        );
                    let transition = (distance / 0.012).min(1.0);
                    root.lerp(envelope, transition)
                })
                .collect();
            let mut arc = vec![0.0f32];
            for pair in curve.windows(2) {
                arc.push(arc.last().unwrap() + pair[0].distance(pair[1]));
            }
            // The scalp-to-envelope transition can add arc length. Truncate
            // the authored path to the requested length before resampling it.
            let total = arc.last().copied().unwrap().min(length);
            let mut points: Vec<[f64; 3]> = (0..=20)
                .map(|j| {
                    let distance = total * j as f32 / 20.0;
                    let k = arc
                        .partition_point(|a| *a < distance)
                        .clamp(1, arc.len() - 1);
                    let t = (distance - arc[k - 1]) / (arc[k] - arc[k - 1]);
                    curve[k - 1].lerp(curve[k], t).to_array().map(f64::from)
                })
                .collect();
            for point in &mut points {
                *point = morph(*point);
            }
            // Keep the authored rest curve outside the exact anatomical collider.
            // Otherwise contact corrections fight the groom's own rest energy.
            for point in points.iter_mut().skip(1) {
                let (surface, normal) = collider.closest_surface(*point)?;
                let delta: [f64; 3] = std::array::from_fn(|a| point[a] - surface[a]);
                let signed: f64 = (0..3).map(|a| delta[a] * normal[a]).sum();
                let clearance = 0.001;
                if signed < clearance {
                    for axis in 0..3 {
                        point[axis] += normal[axis] * (clearance - signed);
                    }
                }
            }
            points = collider.fit_authored_guide(&points, 0.001)?;
            rods.push(HairRod::new(points, HairMaterial::default())?);
        }
        for (root, (vertex, offset)) in roots.iter_mut().zip(&mut root_bindings) {
            let source = Vec3::from_array(body[*vertex].position);
            let mapped_source =
                Vec3::from_array(morph(source.to_array().map(f64::from)).map(|x| x as f32));
            *root = Vec3::from_array(morph(root.to_array().map(f64::from)).map(|x| x as f32));
            *offset = *root - mapped_source;
        }
        let mut system = HairSystem::new(rods)?;
        system.profiling = std::env::var_os("VOXY_HAIR_PROFILE").is_some();
        system.iterations = 6;
        system.substeps = 2;
        system.workers = guide_workers();
        let rest_roots: Vec<_> = roots
            .iter()
            .map(|p| RootPose {
                position: p.to_array().map(f64::from),
                rotation: [0.0, 0.0, 0.0, 1.0],
            })
            .collect();
        for _ in 0..2 {
            system.step(
                1.0 / 120.0,
                &rest_roots,
                [0.0; 3],
                [0.0; 3],
                std::slice::from_ref(&collider),
            )?;
        }
        // Roots and the animated body must advance over the same interval.
        // Testing every root substep against the body's final pose can crush
        // nearby segments even when the render/physics timestep is refined.
        system.sample_collider_motion = true;
        // Render fibres transported by each guide frame. These add visual density,
        // not independent physical degrees of freedom. Author offsets against the
        // full anatomical surface so the initial fibres stay outside the skin.
        let surface = &collider;
        let render_offsets = system
            .rods()
            .iter()
            .map(|rod| {
                rod.positions()
                    .iter()
                    .enumerate()
                    .flat_map(|(j, p)| {
                        let q = rod.orientations()[j.min(rod.orientations().len() - 1)];
                        let frame = Quat::from_array(q.map(|x| x as f32));
                        let center = Vec3::from_array(p.map(|x| x as f32));
                        let t = j as f32 / (rod.positions().len() - 1) as f32;
                        let spread = 0.005 * (1.0 - 0.3 * t);
                        (0..FOLLOWERS).map(move |fibre| {
                            let angle = fibre as f32 * 2.399963;
                            let radius = spread * ((fibre as f32 + 0.5) / FOLLOWERS as f32).sqrt();
                            let mut point = center
                                + frame * Vec3::new(angle.cos() * radius, angle.sin() * radius, 0.);
                            let (nearest, normal) = surface
                                .closest_surface(point.to_array().map(f64::from))
                                .expect("finite rest groom");
                            let normal = Vec3::from_array(normal.map(|x| x as f32));
                            let gap =
                                (point - Vec3::from_array(nearest.map(|x| x as f32))).dot(normal);
                            if gap < 0.0002 {
                                point += normal * (0.0002 - gap);
                            }
                            frame.conjugate() * (point - center)
                        })
                    })
                    .collect()
            })
            .collect();
        println!(
            "HAIR: {} Cosserat guides, 20 segments each; E=4 GPa, fiber diameter=80 um; animated triangle contacts + guide self-contact",
            roots.len()
        );
        let mut render_indices = Vec::new();
        let mut base = 0;
        let stride = FOLLOWERS as u32 * 4;
        for strand in system.rods() {
            for fibre in 0..FOLLOWERS as u32 {
                for j in 0..strand.positions().len() as u32 - 1 {
                    for side in 0..4 {
                        let a = base + j * stride + fibre * 4 + side;
                        let b = base + j * stride + fibre * 4 + (side + 1) % 4;
                        render_indices.extend([a, b, b + stride, a, b + stride, a + stride]);
                    }
                }
            }
            base += strand.positions().len() as u32 * stride;
        }
        let stubble_roots: Vec<Vec3> = system
            .rods()
            .iter()
            .map(|rod| Vec3::from_array(rod.rest_positions()[0].map(|v| v as f32)))
            .collect();
        let rest_guides: Vec<&[[f64; 3]]> =
            system.rods().iter().map(HairRod::rest_positions).collect();
        let scalp_stubble = ribbons::ScalpStubble::sample(
            body,
            indices,
            &stubble_roots,
            &rest_guides,
            &HairParameters::default(),
        );
        Ok(Self {
            #[cfg(test)]
            skip_mesh_contacts: false,
            render_indices,
            system,
            targets: roots.clone(),
            #[cfg(test)]
            roots,
            root_bindings,
            collider,
            render_offsets,
            groom_bind: None,
            groom_cache: ribbons::GroomCache::default(),
            scalp_stubble,
            wrap_guides: Vec::new(),
            parameters: HairParameters::default(),
        })
    }
    /// Canonical groom plus parameterized hairstyle generation.
    ///
    /// All-default [`HairParameters`] (including pigment-only or follower-only
    /// patches) keep the canonical guide curves, roots, bindings and solver state
    /// bit-for-bit; follower-only patches replace the render offsets and pigment
    /// patches only change the appended vertex colour. Any style/geometry control
    /// regenerates the guides through [`crate::hair_generator`].
    ///
    /// `preserve_follicle_coordinates` is a canonical-groom authoring diagnostic
    /// and is ignored for generated styles.
    ///
    /// # Errors
    /// Rejects invalid body or hair parameters, invalid collider geometry,
    /// non-convergent authoring fit, initial contact/admission failures and
    /// malformed generated curves.
    #[expect(
        clippy::too_many_lines,
        reason = "parameterized entry point keeps the geometry-default fast path and generated path together"
    )]
    pub fn new_parameterized_with_groom_and_hair_parameters(
        body: &[SceneVertex],
        indices: &[u32],
        parameters: crate::body_parameters::BodyParameters,
        preserve_follicle_coordinates: bool,
        hair_parameters: HairParameters,
    ) -> Result<Self, &'static str> {
        parameters.validate()?;
        hair_parameters.validate()?;
        if hair_parameters.geometry_is_default() {
            let mut hair = Self::new_parameterized_with_groom(
                body,
                indices,
                parameters,
                preserve_follicle_coordinates,
            )?;
            hair.parameters = hair_parameters;
            let thickness_changed = hair.parameters.strand_thickness_mm
                != crate::hair_parameters::DEFAULT_STRAND_THICKNESS_MM;
            if thickness_changed {
                // Material-only change: keep the canonical rest curves exactly
                // but rebuild the physical rods/solver with the scaled radius,
                // mass and contact radius (and re-project followers).
                let active = hair.parameters.clone();
                Self::rebuild_canonical_physics(&mut hair, &active)?;
            } else if !hair.parameters.followers_are_default() {
                hair.system.contact_radius =
                    crate::hair_parameters::physical_strand_radius(&hair.parameters);
                hair.render_offsets = hair_generator::render_follower_offsets(
                    hair.system.rods(),
                    &hair.collider,
                    &hair.parameters,
                )?;
            }
            // Stubble pigment/seam weights follow the active hair parameters.
            let stubble_roots: Vec<Vec3> = hair
                .system
                .rods()
                .iter()
                .map(|rod| Vec3::from_array(rod.rest_positions()[0].map(|v| v as f32)))
                .collect();
            let rest_guides: Vec<&[[f64; 3]]> = hair
                .system
                .rods()
                .iter()
                .map(HairRod::rest_positions)
                .collect();
            hair.scalp_stubble = ribbons::ScalpStubble::sample(
                body,
                indices,
                &stubble_roots,
                &rest_guides,
                &hair.parameters,
            );
            return Ok(hair);
        }
        let morph = |p: [f64; 3]| {
            if parameters == Default::default() {
                p
            } else {
                parameters.transform(p.map(|x| x as f32)).map(f64::from)
            }
        };
        let positions: Vec<_> = body
            .iter()
            .map(|v| morph(v.position.map(f64::from)))
            .collect();
        let triangles: Vec<_> = indices
            .chunks_exact(3)
            .map(|t| [t[0] as usize, t[1] as usize, t[2] as usize])
            .collect();
        let mut collider = TriangleMesh::new(&positions, &triangles)?;
        collider.enable_closed_feature_normals()?;
        let generated = hair_generator::generate_guides(
            body,
            indices,
            parameters,
            &hair_parameters,
            &collider,
        )?;
        let roots = generated.roots;
        let root_bindings = generated.root_bindings;
        let rods = generated.rods;
        let wrap_guides = generated.wrap_guides;
        let mut system = HairSystem::new(rods)?;
        system.profiling = std::env::var_os("VOXY_HAIR_PROFILE").is_some();
        system.iterations = 6;
        // Scalp-hugging French/Dutch braids carry long gather paths and contact
        // chains; start them at 4 substeps (still refined dynamically if needed).
        system.substeps = if matches!(
            hair_parameters.style,
            crate::hair_parameters::Hairstyle::FrenchBraid
                | crate::hair_parameters::Hairstyle::DutchBraid
        ) {
            4
        } else {
            2
        };
        // The four authoring/admission steps run serially so every generated
        // groom is bit-reproducible across runs; runtime stepping resumes the
        // parallel worker count below. The canonical groom keeps its historical
        // two steps and configuration.
        system.workers = 1;
        system.contact_radius = crate::hair_parameters::physical_strand_radius(&hair_parameters);
        let rest_roots: Vec<_> = roots
            .iter()
            .map(|p| RootPose {
                position: p.to_array().map(f64::from),
                rotation: [0.0, 0.0, 0.0, 1.0],
            })
            .collect();
        let settle = |system: &mut HairSystem| {
            system.step(
                1.0 / 120.0,
                &rest_roots,
                [0.0; 3],
                [0.0; 3],
                std::slice::from_ref(&collider),
            )
        };
        for _ in 0..4 {
            settle(&mut system)?;
        }
        // A tight high ponytail can still be relaxing against the band.
        // Continue the same zero-load solve only while it exceeds the
        // runtime strain bound. Keep the best complete state on oscillation.
        if hair_parameters.style == crate::hair_parameters::Hairstyle::HighPonytail {
            let strain = |s: &HairSystem| {
                s.rods()
                    .iter()
                    .map(HairRod::max_relative_stretch)
                    .fold(0., f64::max)
            };
            let mut best = strain(&system);
            if best >= 0.05 {
                let mut trial = system.clone();
                for _ in 0..8 {
                    settle(&mut trial)?;
                    let next = strain(&trial);
                    if next < best {
                        system.clone_from(&trial);
                        best = next;
                        if best < 0.05 {
                            break;
                        }
                    }
                }
            }
        }
        install_tie(&mut system, &hair_parameters, &wrap_guides)?;
        system.sample_collider_motion = true;
        system.workers = guide_workers();
        let render_offsets =
            hair_generator::render_follower_offsets(system.rods(), &collider, &hair_parameters)?;
        println!(
            "HAIR: {} Cosserat guides (style {}), 20 segments each; {} followers/guide; authored held={}",
            roots.len(),
            hair_parameters.style.as_str(),
            FOLLOWERS,
            hair_parameters.uses_hold()
        );
        let mut render_indices = Vec::new();
        let mut base = 0;
        let stride = FOLLOWERS as u32 * 4;
        for strand in system.rods() {
            for fibre in 0..FOLLOWERS as u32 {
                for j in 0..strand.positions().len() as u32 - 1 {
                    for side in 0..4 {
                        let a = base + j * stride + fibre * 4 + side;
                        let b = base + j * stride + fibre * 4 + (side + 1) % 4;
                        render_indices.extend([a, b, b + stride, a, b + stride, a + stride]);
                    }
                }
            }
            base += strand.positions().len() as u32 * stride;
        }
        let stubble_roots: Vec<Vec3> = system
            .rods()
            .iter()
            .map(|rod| Vec3::from_array(rod.rest_positions()[0].map(|v| v as f32)))
            .collect();
        let rest_guides: Vec<&[[f64; 3]]> =
            system.rods().iter().map(HairRod::rest_positions).collect();
        let scalp_stubble = ribbons::ScalpStubble::sample(
            body,
            indices,
            &stubble_roots,
            &rest_guides,
            &hair_parameters,
        );
        Ok(Self {
            #[cfg(test)]
            skip_mesh_contacts: false,
            render_indices,
            system,
            targets: roots.clone(),
            #[cfg(test)]
            roots,
            root_bindings,
            collider,
            render_offsets,
            groom_bind: None,
            groom_cache: ribbons::GroomCache::default(),
            scalp_stubble,
            wrap_guides,
            parameters: hair_parameters,
        })
    }
    /// Active hairstyle parameters used for generation, followers and vertex colour.
    pub fn hair_parameters(&self) -> &HairParameters {
        &self.parameters
    }
    /// Rebuilds a canonical-geometry groom with the material implied by
    /// `parameters` (used when only `strand_thickness_mm` differs). Rest curves,
    /// roots, bindings and topology stay identical; physical radius, mass,
    /// contact radius and follower projection follow the new strand thickness.
    /// The four initial steps run serially for bit-reproducible output.
    fn rebuild_canonical_physics(
        hair: &mut Self,
        parameters: &HairParameters,
    ) -> Result<(), &'static str> {
        let material = hair_generator::guide_material(parameters);
        let curves: Vec<Vec<[f64; 3]>> = hair
            .system
            .rods()
            .iter()
            .map(|rod| rod.rest_positions().to_vec())
            .collect();
        let rods = curves
            .into_iter()
            .map(|curve| HairRod::new(curve, material))
            .collect::<Result<Vec<_>, _>>()?;
        let mut system = HairSystem::new(rods)?;
        system.profiling = std::env::var_os("VOXY_HAIR_PROFILE").is_some();
        system.iterations = 6;
        system.substeps = 2;
        system.workers = 1;
        system.contact_radius = crate::hair_parameters::physical_strand_radius(parameters);
        let rest_roots: Vec<_> = hair
            .targets
            .iter()
            .map(|p| RootPose {
                position: p.to_array().map(f64::from),
                rotation: [0.0, 0.0, 0.0, 1.0],
            })
            .collect();
        for _ in 0..4 {
            system.step(
                1.0 / 120.0,
                &rest_roots,
                [0.0; 3],
                [0.0; 3],
                std::slice::from_ref(&hair.collider),
            )?;
        }
        system.sample_collider_motion = true;
        system.workers = guide_workers();
        hair.render_offsets =
            hair_generator::render_follower_offsets(system.rods(), &hair.collider, parameters)?;
        hair.system = system;
        Ok(())
    }
    /// Shader-facing material profile derived from the active parameters.
    pub fn hair_surface_material(&self) -> crate::hair_parameters::HairSurfaceMaterial {
        self.parameters.surface_material()
    }
    #[cfg(test)]
    pub(crate) fn state_debug(&self) -> String {
        format!("{:?}", self.system)
    }
    #[cfg(test)]
    pub fn qualification_systems(
        &self,
        dt: f64,
    ) -> Result<Vec<physics::hair::HairLinearSystem>, &'static str> {
        self.system
            .rods()
            .iter()
            .map(|rod| rod.linear_system(dt))
            .collect()
    }
    pub fn advance(
        &mut self,
        dt: f64,
        time: f64,
        head: Mat4,
        body: &[SceneVertex],
    ) -> Result<(), &'static str> {
        self.advance_impl(dt, time, head, body, None)
    }
    pub fn advance_with_solver(
        &mut self,
        dt: f64,
        time: f64,
        head: Mat4,
        body: &[SceneVertex],
        solver: &mut dyn physics::hair::HairLinearSolver,
    ) -> Result<(), &'static str> {
        self.advance_impl(dt, time, head, body, Some(solver))
    }
    fn advance_impl(
        &mut self,
        dt: f64,
        time: f64,
        head: Mat4,
        body: &[SceneVertex],
        solver: Option<&mut dyn physics::hair::HairLinearSolver>,
    ) -> Result<(), &'static str> {
        let staged = self.prepare_impl(dt, time, head, body, solver)?;
        self.publish_prepared(staged);
        Ok(())
    }
    pub fn prepare_advance(
        &self,
        dt: f64,
        time: f64,
        head: Mat4,
        body: &[SceneVertex],
    ) -> Result<PreparedHairStep, &'static str> {
        self.prepare_impl(dt, time, head, body, None)
    }
    pub fn prepare_advance_with_solver(
        &self,
        dt: f64,
        time: f64,
        head: Mat4,
        body: &[SceneVertex],
        solver: &mut dyn physics::hair::HairLinearSolver,
    ) -> Result<PreparedHairStep, &'static str> {
        self.prepare_impl(dt, time, head, body, Some(solver))
    }
    fn prepare_impl(
        &self,
        dt: f64,
        time: f64,
        head: Mat4,
        body: &[SceneVertex],
        solver: Option<&mut dyn physics::hair::HairLinearSolver>,
    ) -> Result<PreparedHairStep, &'static str> {
        let rotation = relative_root_rotation(head, self.groom_bind.as_ref())
            .to_array()
            .map(f64::from);
        if self.root_bindings.iter().any(|(i, _)| *i >= body.len()) {
            return Err("missing scalp binding vertex");
        }
        let targets: Vec<_> = self
            .root_bindings
            .iter()
            .map(|(i, offset)| {
                Vec3::from_array(body[*i].position) + head.transform_vector3(*offset)
            })
            .collect();
        let roots: Vec<_> = targets
            .iter()
            .map(|target| RootPose {
                position: target.to_array().map(f64::from),
                rotation,
            })
            .collect();
        let positions: Vec<_> = body.iter().map(|v| v.position.map(f64::from)).collect();
        let mut collider = self.collider.clone();
        collider.refit_with_timestep(&positions, dt)?;
        // Keep the physical substep unchanged when the render cadence varies.
        let gravity = [0., -9.81, 0.];
        let air = [0.05 * (time * 1.7).sin(), 0., 0.02 * (time * 2.3).sin()];
        let meshes = std::slice::from_ref(&collider);
        #[cfg(test)]
        let meshes = if self.skip_mesh_contacts { &[] } else { meshes };
        // HairSystem already enforces at least 240 Hz internally. Its single
        // staged solve owns publication; no second clone of guide state is needed.
        let mut solver = solver;
        let mut refined = None;
        let system = loop {
            let source = refined.as_ref().unwrap_or(&self.system);
            let backend = solver
                .as_mut()
                .map(|backend| &mut **backend as &mut dyn physics::hair::HairLinearSolver);
            let result =
                source.prepare_validated(dt, &roots, gravity, air, meshes, backend, |system| {
                    let substeps = system.last_step_substeps();
                    Self::verify_system_at_timestep(system, &targets, Some(dt / substeps as f64))
                });
            match result {
                Ok(mut system) => {
                    if refined.is_some() {
                        eprintln!(
                            "HAIR TEMPORAL REFINEMENT admitted substeps={} dt={dt}",
                            system.last_step_substeps()
                        );
                    }
                    system.substeps = self.system.substeps;
                    break system;
                }
                Err(
                    error @ ("hair axial strain exceeds admission limit"
                    | "swept contact refinement budget exhausted"
                    | "joint hair contact position linearization did not converge"
                    | "joint hair contact direction has no descending geometry step"),
                ) if source.substeps < 32 => {
                    // Retry from the original admitted state, never from the
                    // rejected endpoint. The same roots/collider interval and
                    // material/gates apply at the finer physical timestep.
                    let effective = source.substeps.max((dt * 240.).ceil() as usize);
                    if effective >= 32 {
                        return Err(error);
                    }
                    let substeps = (effective * 2).min(32);
                    eprintln!(
                        "HAIR TEMPORAL REFINEMENT retry from={effective} to={substeps} dt={dt} reason={error}"
                    );
                    let next = refined.get_or_insert_with(|| self.system.clone());
                    next.substeps = substeps;
                }
                Err(error) => return Err(error),
            }
        };
        Ok(PreparedHairStep {
            system,
            collider,
            targets,
        })
    }
    pub fn publish_prepared(&mut self, staged: PreparedHairStep) {
        self.system = staged.system;
        self.targets = staged.targets;
        self.collider = staged.collider;
        if self.system.profiling {
            let profile = self.system.last_profile;
            eprintln!(
                "HAIR PHASES structural_worker_ms={:.3} mesh_contact_worker_ms={:.3} self_contact_wall_ms={:.3}",
                profile.structural_ms, profile.mesh_contacts_ms, profile.self_contacts_ms
            );
        }
    }
    #[cfg(test)]
    pub fn qualify_continuous_contacts(&mut self) {
        // Use the existing coupled swept operator and its initial feasibility
        // admission. Never combine it with terminal endpoint-only corrections.
        self.system.self_collision = true;
        self.system.joint_contact_positions = true;
        self.system.joint_contact_velocities = true;
        self.system.swept_strand_positions = true;
        self.system.continuous_mesh_admission = true;
        self.system.sample_collider_motion = true;
        self.system.terminal_contact_iterations = 0;
    }
    #[cfg(test)]
    fn diagnostic_checkpoint(&self) -> PreparedHairStep {
        PreparedHairStep {
            system: self.system.clone(),
            collider: self.collider.clone(),
            targets: self.targets.clone(),
        }
    }
    #[cfg(test)]
    pub(crate) fn checkpoint(&self) -> FemaleHairCheckpoint {
        FemaleHairCheckpoint {
            system: self.system.kinematic_checkpoint(),
            collider: self.collider.checkpoint(),
            targets: self.targets.iter().map(glam::Vec3::to_array).collect(),
        }
    }

    #[cfg(test)]
    pub(crate) fn prepare_checkpoint(
        &self,
        checkpoint: FemaleHairCheckpoint,
    ) -> Result<PreparedHairStep, &'static str> {
        if checkpoint.targets.len() != self.root_bindings.len()
            || !checkpoint
                .targets
                .iter()
                .flatten()
                .all(|value| value.is_finite())
        {
            return Err("invalid hair root targets in checkpoint");
        }
        let mut staged = self.diagnostic_checkpoint();
        staged
            .system
            .restore_kinematic_checkpoint(checkpoint.system)?;
        staged.collider.restore_checkpoint(checkpoint.collider)?;
        staged.targets = checkpoint
            .targets
            .into_iter()
            .map(Vec3::from_array)
            .collect();
        Ok(staged)
    }

    /// Root targets for the current head matrix and posed body, using the same
    /// binding formula as `prepare_impl`.
    fn root_targets(&self, head: Mat4, body: &[SceneVertex]) -> Result<Vec<Vec3>, &'static str> {
        if self.root_bindings.iter().any(|(i, _)| *i >= body.len()) {
            return Err("missing scalp binding vertex");
        }
        Ok(self
            .root_bindings
            .iter()
            .map(|(i, offset)| {
                Vec3::from_array(body[*i].position) + head.transform_vector3(*offset)
            })
            .collect())
    }

    /// Moves every initial guide rigidly so its root lands exactly on the
    /// current pose's scalp target (used by gait hair physics to start at the
    /// authored gait t=0 pose: scalp vertices can deform non-rigidly with the
    /// neck/spine, so a single global transform leaves root mismatches that
    /// fail first-step admission). Guide lengths/shapes are preserved and the
    /// solver starts at rest (zero velocity).
    pub fn align_initial_roots_to_pose(
        &mut self,
        head: Mat4,
        canonical_head: Mat4,
        body: &[SceneVertex],
    ) -> Result<(), &'static str> {
        let targets = self.root_targets(head, body)?;
        if targets.len() != self.system.rods().len() {
            return Err("hair root target count differs from guides");
        }
        // Rotate each guide by the head-pose delta before landing its root on
        // the gait target: the first step's root rotation target is the gait
        // head orientation, so a canonical-orientation guide would be twisted
        // abruptly at the root (large axial strain) if left unrotated.
        let rotation_delta = Quat::from_mat4(&head) * Quat::from_mat4(&canonical_head).inverse();
        let curves: Vec<Vec<[f64; 3]>> = self
            .system
            .rods()
            .iter()
            .zip(&targets)
            .map(|(rod, target)| {
                let points = rod.positions();
                let root = Vec3::new(
                    points[0][0] as f32,
                    points[0][1] as f32,
                    points[0][2] as f32,
                );
                points
                    .iter()
                    .map(|point| {
                        let relative =
                            Vec3::new(point[0] as f32, point[1] as f32, point[2] as f32) - root;
                        let moved = *target + rotation_delta * relative;
                        [f64::from(moved.x), f64::from(moved.y), f64::from(moved.z)]
                    })
                    .collect()
            })
            .collect();
        let system = self.system.rebased(curves)?;
        // Stage the collider too. A rejected body must leave the physical
        // roots, the rest frame and the displayed offsets in the same pose.
        let mut collider = self.collider.clone();
        // Rebase the animated body collider at the gait t=0 pose with zero
        // surface velocity (two refits: the first moves p->posed, the second
        // makes previous=p=posed). Otherwise the first gait tick computes
        // surface velocity from the canonical bind collider to the posed body
        // (tens of m/s), which kicks hair contacts and fails axial admission.
        let positions: Vec<[f64; 3]> = body
            .iter()
            .map(|vertex| vertex.position.map(f64::from))
            .collect();
        let step = 1.0 / 120.0;
        collider.refit_with_timestep(&positions, step)?;
        collider.refit_with_timestep(&positions, step)?;
        let orientation = Quat::from_mat4(&head).normalize();
        self.groom_cache.reset();
        let bind = self.groom_bind.get_or_insert_with(|| GaitBind {
            curves: self
                .system
                .rods()
                .iter()
                .map(|r| r.rest_positions().to_vec())
                .collect(),
            head: orientation,
        });
        bind.head = orientation;
        for ((old, new), offsets) in self
            .system
            .rods()
            .iter()
            .zip(system.rods())
            .zip(&mut self.render_offsets)
        {
            rebase_followers(old, new, rotation_delta, offsets);
        }
        self.system = system;
        self.targets = targets;
        self.collider = collider;
        Ok(())
    }

    pub fn exchange_prepared(&mut self, staged: &mut PreparedHairStep) {
        std::mem::swap(&mut self.system, &mut staged.system);
        std::mem::swap(&mut self.collider, &mut staged.collider);
        std::mem::swap(&mut self.targets, &mut staged.targets);
    }
    /// Static render LOD: retain every guide/follower and simplify only its
    /// polygonal sampling. Bounds both centre/section position and prelit colour.
    pub fn append_lod(
        &self,
        vertices: &mut Vec<SceneVertex>,
        indices: &mut Vec<u32>,
        tolerance: f32,
    ) {
        let mut full = Vec::new();
        let mut discarded_indices = Vec::new();
        self.append(&mut full, &mut discarded_indices);
        let stride = FOLLOWERS * 4;
        fn select(
            full: &[SceneVertex],
            stride: usize,
            a: usize,
            b: usize,
            tolerance: f32,
            out: &mut Vec<usize>,
        ) {
            let mut worst = 1_f32;
            let mut split = None;
            for j in a + 1..b {
                let t = (j - a) as f32 / (b - a) as f32;
                for k in 0..stride {
                    let left = &full[a * stride + k];
                    let right = &full[b * stride + k];
                    let sample = &full[j * stride + k];
                    let interpolated =
                        Vec3::from_array(left.position).lerp(Vec3::from_array(right.position), t);
                    let geometry =
                        (Vec3::from_array(sample.position) - interpolated).length() / tolerance;
                    let colour = (0..3)
                        .map(|c| {
                            (sample.color[c]
                                - (left.color[c] + t * (right.color[c] - left.color[c])))
                                .abs()
                                * 255.
                        })
                        .fold(0_f32, f32::max);
                    let error = geometry.max(colour);
                    if error > worst {
                        worst = error;
                        split = Some(j);
                    }
                }
            }
            if let Some(j) = split {
                select(full, stride, a, j, tolerance, out);
                select(full, stride, j, b, tolerance, out);
            } else {
                out.push(b);
            }
        }
        let mut source = 0;
        let original = full.len();
        let start = vertices.len();
        for strand in self.system.rods() {
            let count = strand.positions().len();
            let data = &full[source..source + count * stride];
            let mut selected = vec![0];
            select(data, stride, 0, count - 1, tolerance, &mut selected);
            let base = vertices.len() as u32;
            for &j in &selected {
                vertices.extend_from_slice(&data[j * stride..(j + 1) * stride]);
            }
            let stride = stride as u32;
            for j in 0..selected.len() as u32 - 1 {
                for fibre in 0..FOLLOWERS as u32 {
                    for side in 0..4 {
                        let a = base + j * stride + fibre * 4 + side;
                        let b = base + j * stride + fibre * 4 + (side + 1) % 4;
                        indices.extend([a, b, b + stride, a, b + stride, a + stride]);
                    }
                }
            }
            source += count * stride as usize;
        }
        eprintln!(
            "HAIR RENDER LOD vertices_before={original} vertices_after={} tolerance_m={tolerance} max_colour_error=1/255 guides_and_followers_preserved=true",
            vertices.len() - start
        );
    }
    /// Per-guide wrap/tie-band colour multiplier (`1.0` for regular guides).
    fn wrap_color_mul(&self, guide: usize) -> f32 {
        if self.wrap_guides.get(guide).copied().unwrap_or(false) {
            1.0 - 0.35 * self.parameters.wrap_band_darkness.clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
    /// Full-density GPU scatter frames. The tangent-basis `w` components carry
    /// the per-node guide base linear colour (`hair_fibre_base_color` × wrap
    /// darkening), covering root→tip gradients and guide-level highlight/
    /// lowlight ribbons; the per-fibre shade multiplier travels in `offsets.w`.
    pub fn gpu_surface_frames(&self) -> Vec<voxy_render::FiberSurfaceFrame> {
        let mut frames = Vec::new();
        for (i, rod) in self.system.rods().iter().enumerate() {
            let wrap_mul = self.wrap_color_mul(i);
            for (j, point) in rod.positions().iter().enumerate() {
                let q = Quat::from_array(
                    rod.orientations()[j.min(rod.orientations().len() - 1)].map(|v| v as f32),
                );
                let u = q * Vec3::X;
                let v = q * Vec3::Y;
                let w = q * Vec3::Z;
                let arc = j as f32 / (rod.positions().len() - 1) as f32;
                let base = hair_fibre_base_color(&self.parameters, i, arc);
                frames.push(voxy_render::FiberSurfaceFrame {
                    position_arc: [point[0] as f32, point[1] as f32, point[2] as f32, arc],
                    u_red: [u.x, u.y, u.z, base[0] * wrap_mul],
                    v_green: [v.x, v.y, v.z, base[1] * wrap_mul],
                    w_blue: [w.x, w.y, w.z, base[2] * wrap_mul],
                });
            }
        }
        frames
    }
    /// Current-pose per-follower exposure/AO stream (`color.a`): the same
    /// `hair_fibre_exposure` values the CPU `append` stream emits, including
    /// task-191 directional self-shadow (pose/root dependent). Resident hosts
    /// must refresh the GPU exposure buffer with this each tick — exposure is
    /// not static under animation.
    pub fn gpu_surface_exposure(&self) -> Vec<f32> {
        let count = self.render_offsets.iter().map(Vec::len).sum::<usize>();
        let mut exposure = vec![0.; count];
        let rods = self.system.rods();
        // Only the guide-local root and immutable follower offsets are
        // read. Use disjoint ranges in scatter order, even for mixed lengths.
        let fill = |first: usize, guides: &[HairRod], output: &mut [f32]| {
            let mut slots = output.iter_mut();
            for (h, rod) in guides.iter().enumerate() {
                let i = first + h;
                let root = rod.positions()[0].map(|x| x as f32);
                let nodes = rod.positions().len();
                for (j, ring) in self.render_offsets[i].chunks_exact(FOLLOWERS).enumerate() {
                    let t = j as f32 / (nodes - 1) as f32;
                    for (fibre, o) in ring.iter().enumerate() {
                        *slots.next().expect("pre-sized follower output") =
                            hair_fibre_exposure(&self.parameters, i, fibre, t, o.length(), root);
                    }
                }
            }
            debug_assert_eq!(slots.len(), 0);
        };
        let workers = guide_workers().min(8).min(count / 32_768);
        if workers < 2 {
            fill(0, rods, &mut exposure);
        } else {
            std::thread::scope(|scope| {
                let mut rest = exposure.as_mut_slice();
                let batch = rods.len().div_ceil(workers);
                for (index, group) in rods.chunks(batch).enumerate() {
                    let first = index * batch;
                    let size = self.render_offsets[first..first + group.len()]
                        .iter()
                        .map(Vec::len)
                        .sum();
                    let (part, tail) = rest.split_at_mut(size);
                    rest = tail;
                    if rest.is_empty() {
                        fill(first, group, part);
                    } else {
                        let fill = &fill;
                        scope.spawn(move || fill(first, group, part));
                    }
                }
            });
        }
        exposure
    }
    /// Full-density GPU scatter input: `offsets.w` is the canonical per-fibre
    /// guide shade; the exposure buffer carries per-fibre AO (`color.a`),
    /// computed with the same `hair_fibre_exposure` as the CPU stream.
    pub fn gpu_surface_input(
        &self,
    ) -> Result<voxy_render::FiberSurfaceInput, voxy_render::SceneError> {
        let frames = self.gpu_surface_frames();
        let mut offsets = Vec::new();
        for (i, rod) in self.system.rods().iter().enumerate() {
            let nodes = rod.positions().len();
            for j in 0..nodes {
                for fibre in 0..FOLLOWERS {
                    let o = self.render_offsets[i][j * FOLLOWERS + fibre];
                    offsets.push([o.x, o.y, o.z, 0.8 + ((i + fibre) % 7) as f32 * 0.04]);
                }
            }
        }
        let exposure = self.gpu_surface_exposure();
        voxy_render::FiberSurfaceInput::new_with_exposure(
            &frames,
            FOLLOWERS as u32,
            &offsets,
            0.00030,
            0.6,
            &exposure,
        )
    }
    pub fn append(&self, vertices: &mut Vec<SceneVertex>, indices: &mut Vec<u32>) {
        self.append_surface(vertices, indices, None);
    }
    pub fn append_with_normals(
        &self,
        vertices: &mut Vec<SceneVertex>,
        indices: &mut Vec<u32>,
        normals: &mut Vec<[f32; 3]>,
    ) {
        self.append_surface(vertices, indices, Some(normals));
    }
    fn append_surface(
        &self,
        vertices: &mut Vec<SceneVertex>,
        indices: &mut Vec<u32>,
        mut normals: Option<&mut Vec<[f32; 3]>>,
    ) {
        let point_count: usize = self
            .system
            .rods()
            .iter()
            .map(|rod| rod.positions().len())
            .sum();
        let mesh_base = vertices.len() as u32;
        vertices.reserve(point_count * FOLLOWERS * 4);
        if let Some(normals) = &mut normals {
            normals.reserve(point_count * FOLLOWERS * 4);
        }
        indices.reserve(self.render_indices.len());
        for (i, strand) in self.system.rods().iter().enumerate() {
            let points = strand.positions();
            let root = points[0].map(|x| x as f32);
            let wrap_mul = self.wrap_color_mul(i);
            for (j, p) in points.iter().enumerate() {
                let p = Vec3::from_array(p.map(|x| x as f32));
                let frame = strand.orientations()[j.min(strand.orientations().len() - 1)];
                let frame = Quat::from_xyzw(
                    frame[0] as f32,
                    frame[1] as f32,
                    frame[2] as f32,
                    frame[3] as f32,
                );
                let u = frame * Vec3::X;
                let v = frame * Vec3::Y;
                let basis = glam::Mat3::from_cols(u, v, frame * Vec3::Z);
                let t = j as f32 / (points.len() - 1) as f32;
                // Render fibres represent small bundles, so distant views retain
                // continuous coverage instead of isolated subpixel fragments.
                let radius = render_fibre_radius(&self.parameters) * (1.0 - 0.6 * t);
                let radial_normals = [u, v, -u, -v];
                let section = radial_normals.map(|normal| normal * radius);
                for fibre in 0..FOLLOWERS {
                    let offset = self.render_offsets[i][j * FOLLOWERS + fibre];
                    let center = p + basis * offset;
                    let mut color =
                        hair_fibre_encoding(&self.parameters, i, fibre, t, offset.length(), root);
                    if wrap_mul != 1.0 {
                        for channel in &mut color[..3] {
                            *channel *= wrap_mul;
                        }
                    }
                    for (offset, normal) in section.into_iter().zip(radial_normals) {
                        if let Some(normals) = &mut normals {
                            normals.push(normal.to_array());
                        }
                        vertices.push(SceneVertex {
                            position: (center + offset).to_array(),
                            uv: [-7.0, t],
                            color,
                        });
                    }
                }
            }
        }
        // Topology is immutable: only transport the cached local indices into
        // the caller's mesh. No guide or follower is removed.
        indices.extend(self.render_indices.iter().map(|index| mesh_base + index));
    }
    #[cfg(test)]
    pub(crate) fn last_step_substeps(&self) -> usize {
        self.system.last_step_substeps()
    }

    pub fn verify(&self, _head: Mat4) -> Result<(), &'static str> {
        Self::verify_system(&self.system, &self.targets)
    }
    fn verify_system(system: &HairSystem, targets: &[Vec3]) -> Result<(), &'static str> {
        Self::verify_system_at_timestep(system, targets, None)
    }
    fn verify_system_at_timestep(
        system: &HairSystem,
        targets: &[Vec3],
        step_dt: Option<f64>,
    ) -> Result<(), &'static str> {
        if system.rods().len() != targets.len() {
            return Err("hair target count differs from guides");
        }
        for (guide, (rod, target)) in system.rods().iter().zip(targets).enumerate() {
            if !target.is_finite() || rod.positions().iter().flatten().any(|x| !x.is_finite()) {
                return Err("hair admission has nonfinite coordinates");
            }
            let actual = Vec3::from_array(rod.positions()[0].map(|x| x as f32));
            if !actual.is_finite() || target.distance(actual) > 1e-5 {
                return Err("hair root differs from scalp target");
            }
            if rod.max_relative_stretch() > 0.05 {
                if let Some(path) = std::env::var_os("VOXY_HAIR_REJECTED_GUIDE_EXPORT") {
                    let strains: Vec<_> = rod
                        .positions()
                        .windows(2)
                        .zip(rod.rest_lengths())
                        .map(|(p, l)| {
                            ((0..3).map(|k| (p[1][k] - p[0][k]).powi(2)).sum::<f64>()).sqrt() / l
                                - 1.
                        })
                        .collect();
                    let linear=step_dt.map(|h|rod.linear_system(h).map(|s| {
                        let correction=s.solve_native();
                        serde_json::json!({"dt":h,"active_start":s.active.start,"active_end":s.active.end,"band_width":s.band_width,"rhs":s.rhs,"matrix":s.matrix,"native_correction":correction.as_ref().ok(),"native_correction_error":correction.err()})
                    })).transpose();
                    let data = serde_json::json!({"guide":guide,"signed_strains":strains,"positions":rod.positions(),"rest_positions":rod.rest_positions(),"rest_lengths":rod.rest_lengths(),"orientations":rod.orientations(),"contacts":format!("{:?}",rod.contact_diagnostics()),"strain_limit":0.05,"candidate_linear_system":linear.as_ref().ok().and_then(|v|v.as_ref()),"candidate_linear_error":linear.err()});
                    if let Err(error) = std::fs::write(
                        path,
                        serde_json::to_vec_pretty(&data).expect("finite rejected guide"),
                    ) {
                        eprintln!("HAIR REJECTED GUIDE EXPORT ERROR {error}");
                    }
                }
                return Err("hair axial strain exceeds admission limit");
            }
        }
        Ok(())
    }
}
#[cfg(test)]
#[path = "hair_generator_tests.rs"]
mod generator_tests;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contact_refinement_retry_restarts_original_groom_and_keeps_configuration() {
        use physics::hair::{HairLinearSolver, HairLinearSystem};
        struct Backend {
            calls: usize,
            fail_at: Option<usize>,
            reason: &'static str,
        }
        impl HairLinearSolver for Backend {
            fn solve(
                &mut self,
                systems: &[HairLinearSystem],
            ) -> Result<Vec<Vec<f64>>, &'static str> {
                self.calls += 1;
                if self.fail_at == Some(self.calls) {
                    return Err(self.reason);
                }
                systems.iter().map(HairLinearSystem::solve_native).collect()
            }
        }
        let body = voxy_render::ObjAsset::parse(
            include_str!(
                "../../../assets/characters/blender-female/prepared/body-forehead-refined.obj"
            ),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let mut hair = FemaleHair::new(body.mesh.vertices(), body.mesh.indices()).unwrap();
        // Isolate orchestration from geometric convergence: inject the known
        // contact rejection after one real structural substep has completed.
        hair.skip_mesh_contacts = true;
        hair.system.self_collision = false;
        hair.system.substeps = 1;
        hair.system.iterations = 1;
        hair.system.substeps = 4;
        let expected = hair
            .prepare_impl(
                1. / 120.,
                0.,
                Mat4::IDENTITY,
                body.mesh.vertices(),
                Some(&mut Backend {
                    calls: 0,
                    fail_at: None,
                    reason: "unused",
                }),
            )
            .unwrap();
        hair.system.substeps = 1;
        let original = format!("{:?}", hair.system);
        for reason in [
            "swept contact refinement budget exhausted",
            "joint hair contact position linearization did not converge",
            "joint hair contact direction has no descending geometry step",
        ] {
            let actual = hair
                .prepare_impl(
                    1. / 120.,
                    0.,
                    Mat4::IDENTITY,
                    body.mesh.vertices(),
                    Some(&mut Backend {
                        calls: 0,
                        fail_at: Some(2),
                        reason,
                    }),
                )
                .unwrap();
            assert_eq!(format!("{:?}", hair.system), original);
            assert_eq!(actual.system.substeps, 1);
            assert_eq!(actual.system.last_step_substeps(), 4);
            assert_eq!(actual.targets, expected.targets);
            assert_eq!(
                format!("{:?}", actual.system.rods()),
                format!("{:?}", expected.system.rods()),
                "retry accumulated rejected state: {reason}"
            );
        }
    }
    #[test]
    fn fitted_prepared_groom_has_valid_initial_state() {
        let body = voxy_render::ObjAsset::parse(
            include_str!(
                "../../../assets/characters/blender-female/prepared/body-forehead-refined.obj"
            ),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(body.mesh.vertices(), body.mesh.indices()).unwrap();
        assert_eq!(hair.system.rods().len(), 469, "guide density changed");
        hair.verify(Mat4::IDENTITY).unwrap();
        for rod in hair.system.rods() {
            assert_eq!(rod.positions().len(), 21, "guide resolution changed");
            for (i, p) in rod.rest_positions().windows(2).enumerate() {
                let start = if i == 0 {
                    std::array::from_fn(|k| 0.85 * p[0][k] + 0.15 * p[1][k])
                } else {
                    p[0]
                };
                assert!(
                    hair.collider
                        .first_segment_hit(start, p[1])
                        .unwrap()
                        .is_none(),
                    "authored rest segment traverses body"
                );
            }
        }
    }
    #[test]
    fn accelerator_failure_preserves_targets_collider_and_guides() {
        struct Reject {
            calls: usize,
            reason: &'static str,
        }
        impl physics::hair::HairLinearSolver for Reject {
            fn solve(
                &mut self,
                _: &[physics::hair::HairLinearSystem],
            ) -> Result<Vec<Vec<f64>>, &'static str> {
                self.calls += 1;
                Err(self.reason)
            }
        }
        let asset = voxy_render::ObjAsset::parse(
            include_str!(
                "../../../assets/characters/blender-female/prepared/body-forehead-refined.obj"
            ),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let mut hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let targets = hair.targets.clone();
        let probe = targets[0].to_array().map(f64::from);
        let surface = hair.collider.closest_surface(probe).unwrap();
        let system = format!("{:?}", hair.system);
        let mut moved = asset.mesh.vertices().to_vec();
        for vertex in &mut moved {
            vertex.position[1] += 0.01;
        }
        for (reason, expected_calls) in [
            ("injected accelerator failure", 1),
            ("swept contact refinement budget exhausted", 5),
            ("hair axial strain exceeds admission limit", 5),
            (
                "joint hair contact position linearization did not converge",
                5,
            ),
            (
                "joint hair contact direction has no descending geometry step",
                5,
            ),
        ] {
            let mut backend = Reject { calls: 0, reason };
            let result = hair.advance_with_solver(
                1. / 120.,
                0.1,
                Mat4::from_translation(Vec3::Y * 0.01),
                &moved,
                &mut backend,
            );
            assert_eq!(result, Err(reason));
            assert_eq!(
                backend.calls, expected_calls,
                "wrong retry count for {reason}"
            );
            assert_eq!(hair.targets, targets);
            assert_eq!(hair.collider.closest_surface(probe).unwrap(), surface);
            assert_eq!(format!("{:?}", hair.system), system);
        }
    }
    #[test]
    fn diagnostic_checkpoint_restores_caches_and_repeats_next_step_exactly() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!(
                "../../../assets/characters/blender-female/prepared/body-forehead-refined.obj"
            ),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let mut hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        hair.system = HairSystem::new(hair.system.rods()[..4].to_vec()).unwrap();
        hair.system.self_collision = false;
        hair.skip_mesh_contacts = true;
        hair.root_bindings.truncate(4);
        hair.targets.truncate(4);
        hair.roots.truncate(4);
        let moved = |offset: f32| {
            let mut v = asset.mesh.vertices().to_vec();
            for p in &mut v {
                p.position[1] += offset;
            }
            v
        };
        let fingerprint = |hair: &FemaleHair| {
            format!("{:?}\n{:?}\n{:?}", hair.system, hair.collider, hair.targets)
        };
        hair.advance(
            1. / 240.,
            1. / 240.,
            Mat4::from_translation(Vec3::Y * 0.0001),
            &moved(0.0001),
        )
        .unwrap();
        let before = fingerprint(&hair);
        let mut checkpoint = hair.diagnostic_checkpoint();
        let encoded = serde_json::to_vec(&hair.checkpoint()).unwrap();
        let body = moved(0.0002);
        let head = Mat4::from_translation(Vec3::Y * 0.0002);
        hair.advance(1. / 240., 2. / 240., head, &body).unwrap();
        let after = fingerprint(&hair);
        let expected = serde_json::to_vec(&hair.checkpoint()).unwrap();
        assert_ne!(before, after);
        hair.exchange_prepared(&mut checkpoint);
        assert_eq!(
            fingerprint(&hair),
            before,
            "mutable physical state or collider cache lost"
        );
        hair.advance(1. / 240., 2. / 240., head, &body).unwrap();
        assert_eq!(
            fingerprint(&hair),
            after,
            "replayed step changed complete mutable state"
        );
        let mut restored = hair
            .prepare_checkpoint(serde_json::from_slice(&encoded).unwrap())
            .unwrap();
        hair.exchange_prepared(&mut restored);
        hair.advance(1. / 240., 2. / 240., head, &body).unwrap();
        assert_eq!(serde_json::to_vec(&hair.checkpoint()).unwrap(), expected);
    }
    #[test]
    fn full_resolution_basis_transport_matches_quaternion_reference() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        hair.append(&mut vertices, &mut indices);
        let mut cursor = 0;
        for (i, strand) in hair.system.rods().iter().enumerate() {
            for (j, p) in strand.positions().iter().enumerate() {
                let p = Vec3::from_array(p.map(|x| x as f32));
                let q = strand.orientations()[j.min(strand.orientations().len() - 1)];
                let frame = Quat::from_array(q.map(|x| x as f32));
                let u = frame * Vec3::X;
                let v = frame * Vec3::Y;
                let t = j as f32 / (strand.positions().len() - 1) as f32;
                for fibre in 0..FOLLOWERS {
                    let offset = frame * hair.render_offsets[i][j * FOLLOWERS + fibre];
                    for normal in [u, v, -u, -v] {
                        let reference = p + offset + normal * (0.00030 * (1. - 0.6 * t));
                        assert!(
                            Vec3::from_array(vertices[cursor].position).distance(reference) < 2e-7
                        );
                        assert_eq!(vertices[cursor].uv, [-7., t]);
                        cursor += 1;
                    }
                }
            }
        }
        assert_eq!(cursor, vertices.len());
    }
    #[test]
    fn guide_surface_normals_preserve_full_geometry_and_frame_orientation() {
        let asset = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(asset.mesh.vertices(), asset.mesh.indices()).unwrap();
        let (mut vertices, mut indices, mut normals) = (Vec::new(), Vec::new(), Vec::new());
        hair.append_with_normals(&mut vertices, &mut indices, &mut normals);
        assert_eq!(vertices.len(), normals.len());
        let mut cursor = 0;
        for rod in hair.system.rods() {
            for j in 0..rod.positions().len() {
                let frame = Quat::from_array(
                    rod.orientations()[j.min(rod.orientations().len() - 1)].map(|v| v as f32),
                );
                for _ in 0..FOLLOWERS {
                    for expected in [
                        frame * Vec3::X,
                        frame * Vec3::Y,
                        frame * (-Vec3::X),
                        frame * (-Vec3::Y),
                    ] {
                        let n = Vec3::from_array(normals[cursor]);
                        assert!(n.distance(expected) < 1e-6);
                        assert!((n.length() - 1.).abs() < 1e-6);
                        assert!(n.dot(frame * Vec3::Z).abs() < 1e-6);
                        cursor += 1;
                    }
                }
            }
        }
        let (mut reference, mut reference_indices) = (Vec::new(), Vec::new());
        hair.append(&mut reference, &mut reference_indices);
        assert_eq!(indices, reference_indices);
        assert!(
            vertices
                .iter()
                .zip(reference)
                .all(|(a, b)| a.position == b.position && a.uv == b.uv && a.color == b.color)
        );
    }
    #[test]
    fn cache_order_retains_every_full_resolution_triangle() {
        let body = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(body.mesh.vertices(), body.mesh.indices()).unwrap();
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        hair.append(&mut vertices, &mut indices);
        let mut original = Vec::<[u32; 3]>::new();
        let mut base = 0;
        let stride = FOLLOWERS as u32 * 4;
        for rod in hair.system.rods() {
            for ring in 0..rod.positions().len() as u32 - 1 {
                for fibre in 0..FOLLOWERS as u32 {
                    for side in 0..4 {
                        let a = base + ring * stride + fibre * 4 + side;
                        let b = base + ring * stride + fibre * 4 + (side + 1) % 4;
                        original.extend([[a, b, b + stride], [a, b + stride, a + stride]]);
                    }
                }
            }
            base += rod.positions().len() as u32 * stride;
        }
        assert_eq!(indices, hair.render_indices);
        let mut shifted_vertices = vec![vertices[0]; 7];
        let mut shifted_indices = vec![0, 1, 2];
        hair.append(&mut shifted_vertices, &mut shifted_indices);
        assert_eq!(&shifted_indices[..3], &[0, 1, 2]);
        assert!(
            shifted_indices[3..]
                .iter()
                .zip(&indices)
                .all(|(shifted, local)| *shifted == *local + 7)
        );
        assert_eq!(vertices.len(), base as usize);
        let mut reordered: Vec<[u32; 3]> = indices
            .chunks_exact(3)
            .map(|t| t.try_into().unwrap())
            .collect();
        original.sort_unstable();
        reordered.sort_unstable();
        assert_eq!(original, reordered);
    }
    #[test]
    fn authored_fringe_respects_requested_arc_length() {
        let body = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(body.mesh.vertices(), body.mesh.indices()).unwrap();
        let mut checked = 0;
        for (root, rod) in hair.roots.iter().zip(hair.system.rods()) {
            if root.z > 0.03 && root.x.abs() < 0.08 {
                let requested = 0.035 + (root.y - 0.755).max(0.0) * 0.4;
                let arc: f64 = rod
                    .positions()
                    .windows(2)
                    .map(|p| {
                        (0..3)
                            .map(|a| (p[1][a] - p[0][a]).powi(2))
                            .sum::<f64>()
                            .sqrt()
                    })
                    .sum();
                assert!(
                    arc <= f64::from(requested) + 0.002,
                    "fringe arc {arc:.4} m exceeds requested {requested:.4} m at {root:?}"
                );
                checked += 1;
            }
        }
        assert!(checked > 10);
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn complete_rig_loop_preserves_hair_and_scalp_bindings() {
        let body = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let rig = crate::female_rig::FemaleRig::new(body.mesh.vertices()).unwrap();
        let mut hair = FemaleHair::new(body.mesh.vertices(), body.mesh.indices()).unwrap();
        let mut maximum = 0f64;
        let started = std::time::Instant::now();
        for frame in 1..=360 {
            let time = frame as f32 / 60.;
            let head = rig.head_matrix(time);
            let mut posed = body.mesh.vertices().to_vec();
            rig.deform(&mut posed, time);
            hair.advance(1. / 60., f64::from(time), head, &posed)
                .unwrap();
            hair.verify(head).unwrap();
            maximum = maximum.max(
                hair.system
                    .rods()
                    .iter()
                    .map(HairRod::max_relative_stretch)
                    .fold(0., f64::max),
            );
            assert!(
                maximum < 0.05,
                "hair stretch {maximum} at full-loop frame {frame}"
            );
        }
        println!(
            "FULL RIG HAIR LOOP: 360 steps, max strain {maximum:.6}, {:.2} ms/step",
            started.elapsed().as_secs_f64() * 1000. / 360.
        );
    }
    #[test]
    fn resting_groom_contacts_preserve_lengths() {
        let body = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let original = FemaleHair::new(body.mesh.vertices(), body.mesh.indices()).unwrap();
        let roots: Vec<_> = original
            .roots
            .iter()
            .map(|p| RootPose {
                position: p.to_array().map(f64::from),
                rotation: [0., 0., 0., 1.],
            })
            .collect();
        for (mesh_contact, self_contact) in [(false, false), (true, false), (true, true)] {
            let mut system = original.system.clone();
            system.self_collision = self_contact;
            let started = std::time::Instant::now();
            system
                .step(
                    1. / 120.,
                    &roots,
                    [0., -9.81, 0.],
                    [0.; 3],
                    if mesh_contact {
                        std::slice::from_ref(&original.collider)
                    } else {
                        &[]
                    },
                )
                .unwrap();
            let stretch = system
                .rods()
                .iter()
                .map(HairRod::max_relative_stretch)
                .fold(0., f64::max);
            println!(
                "GROOM DIAG mesh={mesh_contact} self={self_contact}: stretch={stretch:.6}, {:.1} ms",
                started.elapsed().as_secs_f64() * 1000.
            );
            assert!(
                stretch < 0.01,
                "rest groom stretch mesh={mesh_contact}, self={self_contact}: {stretch}"
            );
        }
    }
    #[test]
    #[ignore = "export stress-free guide metadata for captured contact replay"]
    fn export_hair_contact_replay_rest_curve() {
        let body = voxy_render::ObjAsset::parse(
            include_str!(
                "../../../assets/characters/blender-female/prepared/body-forehead-refined.obj"
            ),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let preserve = std::env::var_os("VOXY_HAIR_PRESERVE_FOLLICLE_COORDINATES").is_some();
        let hair = FemaleHair::new_parameterized_with_groom(
            body.mesh.vertices(),
            body.mesh.indices(),
            Default::default(),
            preserve,
        )
        .unwrap();
        let index = std::env::var("VOXY_HAIR_REPLAY_ROD")
            .ok()
            .map_or(121, |value| value.parse::<usize>().unwrap());
        let path = std::env::var("VOXY_HAIR_REPLAY_REST_FILE")
            .expect("absolute replay metadata output path");
        assert!(std::path::Path::new(&path).is_absolute());
        let rod = hair
            .system
            .rods()
            .get(index)
            .expect("guide index outside groom");
        let crossings = |initialized: bool| {
            hair.system.rods().iter().enumerate().flat_map(|(guide,rod)| {
            let points=if initialized {rod.positions()} else {rod.rest_positions()};
            points.windows(2).enumerate().filter_map(|(segment,p)| {
                let start=if segment==0 {std::array::from_fn(|k| 0.85*p[0][k]+0.15*p[1][k])} else {p[0]};
                hair.collider.first_segment_hit(start,p[1]).unwrap()
                    .map(|(fraction,position,normal)|serde_json::json!({"guide":guide,"segment":segment,"fraction":if segment==0 {0.15+0.85*fraction} else {fraction},"position":position,"normal":normal}))
            }).collect::<Vec<_>>()
        }).collect::<Vec<_>>()
        };
        let output = serde_json::json!({"rod":index,"preserve_follicles":preserve,"rest_positions":rod.rest_positions(),"rest_curves":hair.system.rods().iter().map(physics::hair::HairRod::rest_positions).collect::<Vec<_>>(),"initialized_positions":rod.positions(),"initialized_max_relative_strain":rod.max_relative_stretch(),"all_initialized_max_relative_strains":hair.system.rods().iter().map(HairRod::max_relative_stretch).collect::<Vec<_>>(),"rest_body_intersections":crossings(false),"initialized_body_intersections":crossings(true),"material":"HairMaterial::default()"});
        std::fs::write(path, serde_json::to_vec_pretty(&output).unwrap()).unwrap();
        if let Ok(path) = std::env::var("VOXY_HAIR_CONTACT_REPLAY_COLLIDER") {
            assert!(std::path::Path::new(&path).is_absolute());
            let rig = crate::female_rig::FemaleRig::new(body.mesh.vertices()).unwrap();
            let mut buffer = Vec::from(*b"VHC1");
            buffer.extend_from_slice(&(body.mesh.vertices().len() as u32).to_le_bytes());
            buffer.extend_from_slice(&((body.mesh.indices().len() / 3) as u32).to_le_bytes());
            buffer.extend_from_slice(&(1f64 / 120.).to_le_bytes());
            for frame in [0, 110, 111] {
                let mut posed = body.mesh.vertices().to_vec();
                if frame > 0 {
                    let time = frame as f64 / 120.;
                    let bob = 0.08 * (std::f64::consts::TAU * time).sin().powi(2) as f32;
                    rig.deform(&mut posed, time as f32);
                    for vertex in &mut posed {
                        vertex.position[1] += bob;
                    }
                }
                for vertex in &posed {
                    for coordinate in vertex.position {
                        buffer.extend_from_slice(&f64::from(coordinate).to_le_bytes());
                    }
                }
            }
            for index in body.mesh.indices() {
                buffer.extend_from_slice(&index.to_le_bytes());
            }
            std::fs::write(path, buffer).unwrap();
        }
    }
    #[test]
    #[ignore = "native GPU full-model dynamics qualification"]
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn gpu_linear_solver_tracks_full_model_jump_with_contacts() {
        let body = voxy_render::ObjAsset::parse(
            include_str!(
                "../../../assets/characters/blender-female/prepared/body-forehead-refined.obj"
            ),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let preserve_follicles =
            std::env::var_os("VOXY_HAIR_PRESERVE_FOLLICLE_COORDINATES").is_some();
        eprintln!("HYBRID FOLLICLE PRESERVING GROOM {preserve_follicles}");
        let mut native = FemaleHair::new_parameterized_with_groom(
            body.mesh.vertices(),
            body.mesh.indices(),
            Default::default(),
            preserve_follicles,
        )
        .unwrap();
        let mut gpu = FemaleHair::new_parameterized_with_groom(
            body.mesh.vertices(),
            body.mesh.indices(),
            Default::default(),
            preserve_follicles,
        )
        .unwrap();
        if let Ok(value) = std::env::var("VOXY_HAIR_QUALIFICATION_ITERATIONS") {
            let iterations = value.parse::<usize>().unwrap();
            assert!(
                (6..=128).contains(&iterations),
                "qualification iterations must be in 6..128"
            );
            native.system.iterations = iterations;
            gpu.system.iterations = iterations;
        }
        eprintln!("HYBRID STRUCTURAL ITERATIONS {}", native.system.iterations);
        // Qualification-only temporal refinement: keep density, force/strain
        // gates and the same sampled collider trajectory unchanged.
        if let Ok(value) = std::env::var("VOXY_HAIR_QUALIFICATION_SUBSTEPS") {
            let substeps = value.parse::<usize>().unwrap();
            assert!(
                (2..=32).contains(&substeps),
                "qualification substeps must be in 2..32"
            );
            native.system.substeps = substeps;
            gpu.system.substeps = substeps;
        }
        eprintln!("HYBRID TEMPORAL SUBSTEPS {}", native.system.substeps);
        let joint_velocities = std::env::var_os("VOXY_HAIR_JOINT_CONTACT_VELOCITIES").is_some();
        native.system.joint_contact_velocities = joint_velocities;
        gpu.system.joint_contact_velocities = joint_velocities;
        eprintln!("HYBRID JOINT CONTACT VELOCITIES {joint_velocities}");
        let joint_positions = std::env::var_os("VOXY_HAIR_JOINT_CONTACT_POSITIONS").is_some();
        native.system.joint_contact_positions = joint_positions;
        gpu.system.joint_contact_positions = joint_positions;
        eprintln!("HYBRID JOINT CONTACT POSITIONS {joint_positions}");
        let swept = std::env::var_os("VOXY_HAIR_SWEPT_STRAND_POSITIONS").is_some();
        native.system.swept_strand_positions = swept;
        gpu.system.swept_strand_positions = swept;
        eprintln!("HYBRID SWEPT STRAND POSITIONS {swept}");
        let pressure = std::env::var_os("VOXY_HAIR_RECOVER_FRICTION_PRESSURE").is_some();
        native.system.recover_friction_pressure = pressure;
        gpu.system.recover_friction_pressure = pressure;
        eprintln!("HYBRID FORCE BALANCED FRICTION PRESSURE {pressure}");
        let sampled_motion = std::env::var_os("VOXY_HAIR_SAMPLE_COLLIDER_MOTION").is_some();
        native.system.sample_collider_motion = sampled_motion;
        gpu.system.sample_collider_motion = sampled_motion;
        eprintln!("HYBRID SAMPLED COLLIDER MOTION {sampled_motion}");
        let continuous_mesh = std::env::var_os("VOXY_HAIR_CONTINUOUS_MESH_ADMISSION").is_some();
        native.system.continuous_mesh_admission = continuous_mesh;
        gpu.system.continuous_mesh_admission = continuous_mesh;
        eprintln!("HYBRID CONTINUOUS MESH ADMISSION {continuous_mesh}");
        if let Ok(value) = std::env::var("VOXY_HAIR_TERMINAL_CONTACT_ITERATIONS") {
            let iterations = value.parse::<usize>().unwrap();
            assert!(iterations <= 32);
            native.system.terminal_contact_iterations = iterations;
            gpu.system.terminal_contact_iterations = iterations;
        }
        eprintln!(
            "HYBRID TERMINAL CONTACT ITERATIONS {}",
            native.system.terminal_contact_iterations
        );
        let rig = crate::female_rig::FemaleRig::new(body.mesh.vertices()).unwrap();
        let articulated_jump = std::env::var_os("VOXY_HAIR_ARTICULATED_JUMP").is_some();
        eprintln!("HYBRID ARTICULATED JUMP {articulated_jump}");
        let instance = voxy_render::GraphicsOptions::default().create_instance();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        eprintln!("HYBRID HAIR ADAPTER {:?}", adapter.get_info());
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let extra_refinement = std::env::var_os("VOXY_HAIR_EXTRA_DIVISION_REFINEMENT").is_some();
        eprintln!("HYBRID EXTRA DIVISION REFINEMENT {extra_refinement}");
        let extra_root = std::env::var_os("VOXY_HAIR_EXTRA_ROOT_REFINEMENT").is_some();
        eprintln!("HYBRID EXTRA ROOT REFINEMENT {extra_root}");
        let mut solver = pollster::block_on(
            crate::gpu_hair_solver::GpuHairLinearSolver::new_with_refinements(
                &device,
                &queue,
                extra_refinement,
                extra_root,
            ),
        )
        .unwrap();
        solver.residual_refinements = std::env::var("VOXY_HAIR_RESIDUAL_REFINEMENTS")
            .ok()
            .map_or(0, |v| v.parse::<usize>().unwrap());
        assert!(solver.residual_refinements <= 3);
        solver.contact_residual_refinements =
            std::env::var("VOXY_HAIR_CONTACT_RESIDUAL_REFINEMENTS")
                .ok()
                .map(|value| {
                    value
                        .parse::<usize>()
                        .expect("invalid contact refinement count")
                });
        assert!(
            solver
                .contact_residual_refinements
                .is_none_or(|value| value <= 3)
        );
        solver.reuse_refinement_factors =
            std::env::var_os("VOXY_HAIR_REUSE_REFINEMENT_FACTORS").is_some();
        solver.contact_response_batches =
            std::env::var_os("VOXY_HAIR_CONTACT_RESPONSE_BATCHES").is_some();
        solver.joint_contact_qr = std::env::var_os("VOXY_HAIR_JOINT_QR").is_some();
        solver.joint_coordinate_batches =
            std::env::var_os("VOXY_HAIR_JOINT_COORDINATE_BATCHES").is_some();
        eprintln!(
            "HYBRID JOINT COORDINATE BATCHES {}",
            solver.joint_coordinate_batches
        );
        assert!(
            !solver.joint_coordinate_batches || solver.joint_contact_qr,
            "coordinate batching qualification requires the GPU joint backend"
        );
        solver.joint_result_reuse = std::env::var_os("VOXY_HAIR_JOINT_RESULT_REUSE").is_some();
        solver.joint_dual_hints = std::env::var_os("VOXY_HAIR_JOINT_DUAL_HINTS").is_some();
        solver.joint_qr_prefix_reuse =
            std::env::var_os("VOXY_HAIR_JOINT_QR_PREFIX_REUSE").is_some();
        solver.joint_release_directions =
            std::env::var_os("VOXY_HAIR_JOINT_RELEASE_DIRECTIONS").is_some();
        solver.joint_early_release_directions =
            std::env::var_os("VOXY_HAIR_JOINT_EARLY_RELEASE_DIRECTIONS").is_some();
        eprintln!(
            "HYBRID JOINT RELEASE DIRECTIONS {} early={}",
            solver.joint_release_directions, solver.joint_early_release_directions
        );
        eprintln!(
            "HYBRID JOINT QR PREFIX REUSE {}",
            solver.joint_qr_prefix_reuse
        );
        eprintln!(
            "HYBRID JOINT PHYSICS OWNED DUAL HINTS {}",
            solver.joint_dual_hints
        );
        eprintln!(
            "HYBRID JOINT EXACT RESULT REUSE {}",
            solver.joint_result_reuse
        );
        eprintln!("HYBRID JOINT QR {}", solver.joint_contact_qr);
        solver.batch_response_waves = std::env::var_os("VOXY_HAIR_BATCH_RESPONSE_WAVES").is_some();
        solver.compact_response_readback =
            std::env::var_os("VOXY_HAIR_COMPACT_RESPONSE_READBACK").is_some();
        solver.gpu_response_transport =
            std::env::var_os("VOXY_HAIR_GPU_RESPONSE_TRANSPORT").is_some();
        eprintln!(
            "HYBRID RESIDUAL REFINEMENTS {} CONTACT OVERRIDE {:?}",
            solver.residual_refinements, solver.contact_residual_refinements
        );
        eprintln!(
            "HYBRID REUSE REFINEMENT FACTORS {}",
            solver.reuse_refinement_factors
        );
        eprintln!(
            "HYBRID CONTACT RESPONSE BATCHES {}",
            solver.contact_response_batches
        );
        eprintln!(
            "HYBRID BATCH RESPONSE WAVES {} COMPACT READBACK {}",
            solver.batch_response_waves, solver.compact_response_readback
        );
        struct NativeControl {
            calls: usize,
            perturbation: f64,
        }
        impl physics::hair::HairLinearSolver for NativeControl {
            fn solve(
                &mut self,
                systems: &[physics::hair::HairLinearSystem],
            ) -> Result<Vec<Vec<f64>>, &'static str> {
                self.calls += 1;
                systems
                    .iter()
                    .map(|system| {
                        let mut correction = system.solve_native()?;
                        for i in system.active.clone() {
                            correction[i] *= 1. + self.perturbation;
                        }
                        Ok(correction)
                    })
                    .collect()
            }
        }
        let contact_case =
            std::env::var("VOXY_HAIR_CONTACT_CASE").unwrap_or_else(|_| "full".into());
        assert!(["full", "mesh", "self", "none"].contains(&contact_case.as_str()));
        for hair in [&mut native, &mut gpu] {
            hair.system.self_collision = matches!(contact_case.as_str(), "full" | "self");
            hair.skip_mesh_contacts = matches!(contact_case.as_str(), "none" | "self");
        }
        eprintln!("HYBRID CONTACT CASE {contact_case}");
        let cpu_control = std::env::var_os("VOXY_HAIR_CPU_CONTROL").is_some();
        let native_only = std::env::var_os("VOXY_HAIR_NATIVE_ONLY").is_some();
        assert!(
            !solver.joint_contact_qr || (!native_only && !cpu_control),
            "joint GPU qualification requires the actual GPU backend"
        );
        assert!(
            !native_only || cpu_control,
            "native-only qualification requires explicit CPU control"
        );
        let perturbation = std::env::var("VOXY_HAIR_CPU_SCALE_PERTURBATION")
            .ok()
            .map_or(0., |v| v.parse::<f64>().unwrap());
        assert!(perturbation.is_finite() && perturbation.abs() <= 1e-9);
        let mut control = NativeControl {
            calls: 0,
            perturbation,
        };
        eprintln!(
            "HYBRID TEST BACKEND cpu_control={cpu_control} native_only={native_only} perturbation={perturbation}"
        );
        solver.reference_audit = std::env::var_os("VOXY_HAIR_REFERENCE_AUDIT").is_some();
        let (mut position_error, mut rotation_error) = (0f64, 0f64);
        let mut native_ms = 0.;
        let mut gpu_ms = 0.;
        let mut first_divergence_reported = false;
        let frames = std::env::var("VOXY_HAIR_QUALIFICATION_FRAMES")
            .ok()
            .map_or(30, |value| value.parse::<usize>().unwrap());
        assert!(
            (30..=720).contains(&frames),
            "qualification frames must be in 30..720"
        );
        let expected_calls = if native_only || swept {
            0
        } else {
            frames
                * native.system.substeps.max(2)
                * (native.system.iterations + native.system.terminal_contact_iterations)
        };
        let phase_trace_rod = std::env::var("VOXY_HAIR_PHASE_TRACE_ROD")
            .ok()
            .map(|value| value.parse::<usize>().expect("invalid phase trace rod"));
        let phase_trace_frame = std::env::var("VOXY_HAIR_PHASE_TRACE_FRAME")
            .ok()
            .map_or(57, |value| {
                value.parse::<usize>().expect("invalid phase trace frame")
            });
        let phase_trace_end = std::env::var("VOXY_HAIR_PHASE_TRACE_END_FRAME")
            .ok()
            .map_or(phase_trace_frame, |value| {
                value
                    .parse::<usize>()
                    .expect("invalid phase trace end frame")
            });
        if phase_trace_rod.is_some() {
            assert!(
                phase_trace_frame >= 1
                    && phase_trace_end >= phase_trace_frame
                    && phase_trace_end <= frames,
                "phase trace range outside qualification"
            );
        }
        for frame in 1..=frames {
            let trace =
                phase_trace_rod.filter(|_| (phase_trace_frame..=phase_trace_end).contains(&frame));
            native.system.set_trace_rod(trace).unwrap();
            gpu.system.set_trace_rod(trace).unwrap();
            let replay_directory = std::env::var_os("VOXY_HAIR_DIVERGENCE_REPLAY_DIRECTORY");
            let checkpoints = replay_directory
                .as_ref()
                .map(|_| (native.diagnostic_checkpoint(), gpu.diagnostic_checkpoint()));
            let time = frame as f64 / 120.;
            let bob = if articulated_jump {
                crate::jump_motion::sample(time).height as f32
            } else {
                0.08 * (std::f64::consts::TAU * time).sin().powi(2) as f32
            };
            let head = Mat4::from_translation(Vec3::Y * bob)
                * if articulated_jump {
                    rig.jump_head_matrix(time)
                } else {
                    rig.head_matrix(time as f32)
                };
            let mut posed = body.mesh.vertices().to_vec();
            if articulated_jump {
                rig.deform_jump(&mut posed, time);
            } else {
                rig.deform(&mut posed, time as f32);
            }
            for vertex in &mut posed {
                vertex.position[1] += bob;
            }
            if std::env::var_os("VOXY_HAIR_SWEPT_INCREMENT_TRACE_ROD").is_some() {
                eprintln!("HAIR SWEPT INCREMENT OWNER frame={frame} backend=native");
            }
            let started = std::time::Instant::now();
            physics::hair::observe_contact_frame(frame, || {
                native.advance(1. / 120., time, head, &posed)
            })
            .unwrap_or_else(|error| panic!("native frame {frame}: {error}"));
            let native_frame_ms = started.elapsed().as_secs_f64() * 1000.;
            native_ms += native_frame_ms;
            let started = std::time::Instant::now();
            if std::env::var_os("VOXY_HAIR_SWEPT_INCREMENT_TRACE_ROD").is_some() {
                eprintln!("HAIR SWEPT INCREMENT OWNER frame={frame} backend=external");
            }
            physics::hair::observe_contact_frame(frame, || {
                if native_only {
                    gpu.advance(1. / 120., time, head, &posed)
                        .unwrap_or_else(|error| {
                            panic!("native-only paired frame {frame}: {error}")
                        });
                } else if cpu_control {
                    gpu.advance_with_solver(1. / 120., time, head, &posed, &mut control)
                        .unwrap();
                } else {
                    gpu.advance_with_solver(1. / 120., time, head, &posed, &mut solver)
                        .unwrap_or_else(|error| {
                            panic!("frame {frame}: {error}, {:?}", solver.last_error)
                        });
                }
            });
            let external_frame_ms = started.elapsed().as_secs_f64() * 1000.;
            gpu_ms += external_frame_ms;
            // Solver wall time only: this excludes rendering and verification.
            // Log individual frames so a slow solve cannot hide in the total.
            eprintln!(
                "HYBRID HAIR FRAME TIMING frame={frame} native_ms={native_frame_ms} external_ms={external_frame_ms} native_only={native_only} cpu_control={cpu_control}"
            );
            if solver.joint_contact_qr {
                // Emit before trajectory assertions: a failed first frame must
                // still expose actual GPU admission versus native recovery.
                eprintln!(
                    "HYBRID JOINT FRAME COUNTERS frame={frame} coordinate_calls={} equality_dispatches={} cache_hits={} admitted={} native_fallbacks={}",
                    solver.joint_coordinate_calls,
                    solver.joint_equality_dispatches,
                    solver.joint_result_cache_hits,
                    solver.joint_admitted,
                    solver.joint_native_fallbacks
                );
                eprintln!(
                    "HYBRID JOINT SUBMISSION FRAME COUNTERS frame={frame} submissions={} equality_dispatches={}",
                    solver.joint_equality_submissions, solver.joint_equality_dispatches
                );
                eprintln!(
                    "HYBRID JOINT HINT FRAME COUNTERS frame={frame} attempts={}",
                    solver.joint_dual_hint_attempts
                );
                eprintln!(
                    "HYBRID JOINT QR PREFIX FRAME COUNTERS frame={frame} reused_columns={}",
                    solver.joint_qr_columns_reused
                );
                eprintln!(
                    "HYBRID JOINT RELEASE FRAME COUNTERS frame={frame} directions={} early={}",
                    solver.joint_release_direction_calls,
                    solver.joint_early_release_direction_calls
                );
            }
            if trace.is_some() {
                let a = native.system.step_trace();
                let b = gpu.system.step_trace();
                for (index, (a, b)) in a.iter().zip(b).enumerate() {
                    // A phase mismatch must not be mistaken for numerical drift.
                    if (a.phase, a.substep, a.iteration, a.rod)
                        != (b.phase, b.substep, b.iteration, b.rod)
                    {
                        eprintln!(
                            "HAIR PHASE ALIGNMENT FAILURE frame={frame} index={index} native=({}, {}, {}, {}) external=({}, {}, {}, {})",
                            a.phase,
                            a.substep,
                            a.iteration,
                            a.rod,
                            b.phase,
                            b.substep,
                            b.iteration,
                            b.rod
                        );
                        break;
                    }
                    let error = a
                        .positions
                        .iter()
                        .zip(&b.positions)
                        .flat_map(|(a, b)| (0..3).map(move |axis| (a[axis] - b[axis]).abs()))
                        .fold(0f64, f64::max);
                    eprintln!(
                        "HAIR PHASE COMPARISON frame={frame} index={index} phase={} substep={} iteration={} position_error_m={error} native_contacts={} external_contacts={}",
                        a.phase,
                        a.substep,
                        a.iteration,
                        a.contacts.len(),
                        b.contacts.len()
                    );
                    let maximum = |a: &[[f64; 3]], b: &[[f64; 3]]| {
                        a.iter()
                            .zip(b)
                            .flat_map(|(a, b)| (0..3).map(move |axis| (a[axis] - b[axis]).abs()))
                            .fold(0f64, f64::max)
                    };
                    eprintln!(
                        "HAIR PHASE INERTIAL COMPARISON frame={frame} index={index} phase={} substep={} iteration={} predicted_position_error_m={} velocity_error_m_s={} angular_velocity_error_rad_s={}",
                        a.phase,
                        a.substep,
                        a.iteration,
                        maximum(&a.predicted_positions, &b.predicted_positions),
                        maximum(&a.velocities, &b.velocities),
                        maximum(&a.angular_velocities, &b.angular_velocities)
                    );
                }
                if a.len() != b.len() {
                    eprintln!(
                        "HAIR PHASE COUNT MISMATCH frame={frame} native={} external={}",
                        a.len(),
                        b.len()
                    );
                }
                for (label, hair) in [("native", &native), ("external", &gpu)] {
                    for entry in hair.system.contact_projection_trace() {
                        eprintln!("HAIR PROJECTION TRACE frame={frame} {label} {entry:?}");
                    }
                    for entry in hair.system.step_trace() {
                        eprintln!("HAIR PHASE TRACE frame={frame} {label} {entry:?}");
                    }
                    for entry in hair.system.friction_trace() {
                        eprintln!("HAIR FRICTION TRACE frame={frame} {label} {entry:?}");
                    }
                }
            }

            for (label, hair) in [("external", &gpu), ("native", &native)] {
                hair.verify(head).unwrap_or_else(|error| {
                    let (rod,strain)=hair.system.rods().iter().enumerate().map(|(i,rod)|(i,rod.max_relative_stretch())).max_by(|a,b|a.1.total_cmp(&b.1)).unwrap();
                    let strand=&hair.system.rods()[rod];
                    let (segment,strain)=strand.positions().windows(2).zip(strand.rest_lengths()).enumerate().map(|(i,(points,length))| {
                        let distance=(0..3).map(|axis|(points[1][axis]-points[0][axis]).powi(2)).sum::<f64>().sqrt();
                        (i,distance/length-1.)
                    }).max_by(|a,b|a.1.abs().total_cmp(&b.1.abs())).unwrap_or((0,strain));
                    panic!("frame {frame} {label}: {error}; rod={rod} segment={segment} signed_strain={strain} endpoints={:?}",&strand.positions()[segment..=segment+1]);
                });
            }
            let mut worst = (0f64, 0usize, 0usize);
            let mut worst_rotation = (0f64, 0usize);
            for (rod, (a, b)) in native
                .system
                .rods()
                .iter()
                .zip(gpu.system.rods())
                .enumerate()
            {
                for (point, (a, b)) in a.positions().iter().zip(b.positions()).enumerate() {
                    let error = (0..3)
                        .map(|axis| (a[axis] - b[axis]).abs())
                        .fold(0., f64::max);
                    position_error = position_error.max(error);
                    if error > worst.0 {
                        worst = (error, rod, point);
                    }
                }
                for (a, b) in a.orientations().iter().zip(b.orientations()) {
                    for axis in 0..4 {
                        let error = (a[axis] - b[axis]).abs();
                        rotation_error = rotation_error.max(error);
                        if error > worst_rotation.0 {
                            worst_rotation = (error, rod);
                        }
                    }
                }
            }
            if worst.0 > 1e-6 && !first_divergence_reported {
                first_divergence_reported = true;
                eprintln!(
                    "HAIR FIRST DIVERGENCE frame={frame} rod={} point={} error_m={}",
                    worst.1, worst.2, worst.0
                );
                for (label, hair) in [("native", &native), ("external", &gpu)] {
                    let rod = &hair.system.rods()[worst.1];
                    eprintln!(
                        "HAIR DIVERGENCE CONTACTS {label} rod={} {:?}",
                        worst.1,
                        rod.contact_diagnostics()
                    );
                    for point in
                        worst.2.saturating_sub(1)..=(worst.2 + 1).min(rod.positions().len() - 1)
                    {
                        let position = rod.positions()[point];
                        let (distance, normal) =
                            hair.collider.signed_distance_closed(position).unwrap();
                        eprintln!(
                            "HAIR DIVERGENCE NEIGHBOR {label} point={point} position={position:?} body_distance_m={distance} body_normal={normal:?}"
                        );
                    }
                }
            }
            if let Ok(value) = std::env::var("VOXY_HAIR_CONTACT_TRACE_ROD") {
                let index = value
                    .parse::<usize>()
                    .expect("invalid contact trace rod index");
                for (label, hair) in [("native", &native), ("external", &gpu)] {
                    let rod = hair
                        .system
                        .rods()
                        .get(index)
                        .expect("contact trace rod index out of range");
                    let contacts = rod.contact_diagnostics();
                    eprintln!("HAIR CONTACT TRACE frame={frame} {label} rod={index} {contacts:?}");
                    for contact in &contacts {
                        if let physics::hair::ContactSource::Strand {
                            other_rod,
                            other_segment,
                        } = contact.source
                        {
                            let other = &hair.system.rods()[other_rod];
                            eprintln!(
                                "HAIR SEGMENT PAIR frame={frame} {label} rod={index} segment={} other_rod={other_rod} other_segment={other_segment} a={:?} b={:?} c={:?} d={:?}",
                                contact.segment,
                                rod.positions()[contact.segment],
                                rod.positions()[contact.segment + 1],
                                other.positions()[other_segment],
                                other.positions()[other_segment + 1]
                            );
                        }
                    }
                }
            }
            eprintln!(
                "HYBRID HAIR FRAME frame={frame} max_position_error_m={position_error} max_quaternion_component_error={rotation_error}"
            );
            // These maxima are cumulative: a later frame cannot repair a
            // failed trajectory comparison. Preserve the diagnostics above
            // and reject immediately using the same final acceptance gates.
            if (position_error >= 1e-6 || rotation_error >= 5e-5)
                && let (Some(directory), Some((mut native_start, mut gpu_start))) =
                    (replay_directory, checkpoints)
            {
                let directory = std::path::PathBuf::from(directory);
                assert!(
                    directory.is_absolute(),
                    "diagnostic replay directory must be absolute"
                );
                std::fs::create_dir_all(&directory).unwrap();
                // The exchange retains the original failed end states.
                // GPU workspaces are deliberately not represented as physical state.
                native.exchange_prepared(&mut native_start);
                gpu.exchange_prepared(&mut gpu_start);
                let replay_rod = if worst.0 >= 1e-6 {
                    worst.1
                } else {
                    worst_rotation.1
                };
                native.system.set_trace_rod(Some(replay_rod)).unwrap();
                gpu.system.set_trace_rod(Some(replay_rod)).unwrap();
                let a = physics::hair::observe_contact_frame(frame, || {
                    native.advance(1. / 120., time, head, &posed)
                });
                let b = physics::hair::observe_contact_frame(frame, || {
                    if native_only {
                        gpu.advance(1. / 120., time, head, &posed)
                    } else if cpu_control {
                        gpu.advance_with_solver(1. / 120., time, head, &posed, &mut control)
                    } else {
                        gpu.advance_with_solver(1. / 120., time, head, &posed, &mut solver)
                    }
                });
                let mut log = String::new();
                for (label, hair) in [("native", &native), ("external", &gpu)] {
                    for entry in hair.system.step_trace() {
                        let _ = std::fmt::Write::write_fmt(
                            &mut log,
                            format_args!("HAIR PHASE TRACE frame={frame} {label} {entry:?}\n"),
                        );
                    }
                    for entry in hair.system.contact_projection_trace() {
                        let _ = std::fmt::Write::write_fmt(
                            &mut log,
                            format_args!("HAIR PROJECTION TRACE frame={frame} {label} {entry:?}\n"),
                        );
                    }
                }
                std::fs::write(directory.join(format!("frame-{frame}-phases.log")), log).unwrap();
                let same_poses = |hair: &FemaleHair, end: &PreparedHairStep| {
                    hair.system.rods().len() == end.system.rods().len()
                        && hair
                            .system
                            .rods()
                            .iter()
                            .zip(end.system.rods())
                            .all(|(a, b)| {
                                a.positions().len() == b.positions().len()
                                    && a.orientations().len() == b.orientations().len()
                                    && a.positions()
                                        .iter()
                                        .flatten()
                                        .zip(b.positions().iter().flatten())
                                        .all(|(x, y)| x.to_bits() == y.to_bits())
                                    && a.orientations()
                                        .iter()
                                        .flatten()
                                        .zip(b.orientations().iter().flatten())
                                        .all(|(x, y)| x.to_bits() == y.to_bits())
                            })
                };
                let report = serde_json::json!({"frame":frame,"rod":replay_rod,"native_result":a,"external_result":b,
                        "native_end_poses_bitwise_equal":same_poses(&native,&native_start),"external_end_poses_bitwise_equal":same_poses(&gpu,&gpu_start),
                        "scope":"opt-in in-process failing-frame diagnostic; all guides and original physical settings retained; GPU workspace reused, not checkpointed; end comparison covers poses only; not trajectory or FPS qualification"});
                std::fs::write(
                    directory.join(format!("frame-{frame}-replay.json")),
                    serde_json::to_vec_pretty(&report).unwrap(),
                )
                .unwrap();
                native.exchange_prepared(&mut native_start);
                gpu.exchange_prepared(&mut gpu_start);
            }
            assert!(
                position_error < 1e-6,
                "frame {frame}: GPU position drift {position_error}; worst rod={} point={}",
                worst.1,
                worst.2
            );
            assert!(
                rotation_error < 5e-5,
                "frame {frame}: GPU rotation drift {rotation_error}"
            );
        }
        eprintln!(
            "HYBRID FULL HAIR guides={} frames={} calls={} position_error_m={} quaternion_component_error={} native_ms={} hybrid_ms={} solver_bridge_ms={}",
            gpu.system.rods().len(),
            frames,
            solver.calls,
            position_error,
            rotation_error,
            native_ms,
            gpu_ms,
            solver.elapsed_ms
        );
        eprintln!(
            "HYBRID LINEAR AUDIT max_errors={:?} packing_errors={:?} stage_errors={:?} enabled={}",
            solver.max_linear_error,
            solver.max_packing_error,
            solver.max_stage_error,
            solver.reference_audit
        );
        eprintln!(
            "HYBRID RESIDUAL REFINEMENT DISPATCHES {}",
            solver.refinement_dispatches
        );
        eprintln!(
            "HYBRID REUSED FACTOR DISPATCHES {}",
            solver.reused_factor_dispatches
        );
        eprintln!(
            "HYBRID CONTACT RESPONSE CALLS {} DISPATCHES {} SUBMISSIONS {}",
            solver.response_calls, solver.response_dispatches, solver.response_submissions
        );
        eprintln!(
            "HYBRID JOINT CONTACT CALLS {} EQUALITY DISPATCHES {} CACHE HITS {} ADMITTED {} NATIVE FALLBACKS {}",
            solver.joint_coordinate_calls,
            solver.joint_equality_dispatches,
            solver.joint_result_cache_hits,
            solver.joint_admitted,
            solver.joint_native_fallbacks
        );
        eprintln!(
            "HYBRID JOINT HINT ATTEMPTS {}",
            solver.joint_dual_hint_attempts
        );
        eprintln!(
            "HYBRID JOINT QR COLUMNS REUSED {}",
            solver.joint_qr_columns_reused
        );
        eprintln!(
            "HYBRID JOINT RELEASE DIRECTION CALLS {} early={}",
            solver.joint_release_direction_calls, solver.joint_early_release_direction_calls
        );
        if solver.joint_contact_qr {
            assert!(
                solver.joint_coordinate_calls > 0 && solver.joint_admitted > 0,
                "joint qualification did not admit GPU contact output"
            );
        }
        if solver.joint_coordinate_batches {
            assert!(
                solver.joint_equality_submissions < solver.joint_equality_dispatches,
                "coordinate batching qualification never combined independent GPU jobs"
            );
        }
        assert_eq!(gpu.system.rods().len(), 469);
        assert_eq!(
            if cpu_control {
                control.calls
            } else {
                solver.calls
            },
            expected_calls
        );
        if swept && !cpu_control {
            assert!(
                solver.response_calls > 0,
                "swept structural motion must exercise the response backend"
            );
        }
        assert!(position_error < 1e-6, "GPU position drift {position_error}");
        assert!(rotation_error < 5e-5, "GPU rotation drift {rotation_error}");
    }
    #[test]
    fn collider_preserves_lower_body_surface() {
        let body = voxy_render::ObjAsset::parse(
            include_str!(
                "../../../assets/characters/blender-female/prepared/body-forehead-refined.obj"
            ),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let hair = FemaleHair::new(body.mesh.vertices(), body.mesh.indices()).unwrap();
        let lowest = body
            .mesh
            .vertices()
            .iter()
            .min_by(|a, b| a.position[1].total_cmp(&b.position[1]))
            .unwrap();
        let query = lowest.position.map(f64::from);
        let (closest, _) = hair.collider.closest_surface(query).unwrap();
        let distance = query
            .iter()
            .zip(closest)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(
            distance < 1e-12,
            "lower-body collider surface missing: {distance} m"
        );
    }
    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn real_surface_contacts_and_moving_root_keep_mesh_capacity() {
        let body = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let mut hair = FemaleHair::new(body.mesh.vertices(), body.mesh.indices()).unwrap();
        assert!(hair.roots.len() > 50);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        hair.append(&mut vertices, &mut indices);
        let sizes = (vertices.len(), indices.len());
        let start = std::time::Instant::now();
        let rig = crate::female_rig::FemaleRig::new(body.mesh.vertices()).unwrap();
        for frame in 1..=120 {
            let time = frame as f64 / 120.0;
            let head = rig.head_matrix(time as f32);
            let mut posed = body.mesh.vertices().to_vec();
            rig.deform(&mut posed, time as f32);
            hair.advance(1.0 / 120.0, time, head, &posed).unwrap();
            hair.verify(head).unwrap();
            let stretch = hair
                .system
                .rods()
                .iter()
                .map(HairRod::max_relative_stretch)
                .fold(0.0, f64::max);
            assert!(stretch < 0.05, "guide stretch at frame {frame}: {stretch}");
        }
        println!(
            "HAIR BENCH: {} guides, {:.2} ms/frame including animated BVH and contacts",
            hair.roots.len(),
            start.elapsed().as_secs_f64() * 1000.0 / 120.0
        );
        vertices.clear();
        indices.clear();
        hair.append(&mut vertices, &mut indices);
        assert_eq!((vertices.len(), indices.len()), sizes);
        voxy_render::SceneMesh::new(vertices, indices).unwrap();
        let lobes = marschner_longitudinal_lobes(0.1, -0.05, 0.12);
        assert!(lobes[0] > 0.0 && lobes[1] > 0.0 && lobes[2] > 0.0);
        let glint = elliptical_fiber_eccentricity_glint(0.0, 0.85);
        let round = elliptical_fiber_eccentricity_glint(0.0, 1.0);
        assert!(glint > round && round >= 1.0);
    }
}

/// Evaluates the azimuthal caustic glint amplification factor for an elliptical hair fiber
/// with minor-to-major axis ratio `aspect_ratio` ($b/a \in (0.5, 1.0]$) at azimuthal angle `phi_rad`.
#[must_use]
pub fn elliptical_fiber_eccentricity_glint(phi_rad: f32, aspect_ratio: f32) -> f32 {
    if !phi_rad.is_finite() || !aspect_ratio.is_finite() {
        return 1.0;
    }
    let ratio = aspect_ratio.clamp(0.55, 1.0);
    let eccentricity = (1.0 - ratio * ratio).max(0.0).sqrt();
    let modulation = (2.0 * phi_rad).cos().max(0.0);
    1.0 + 1.8 * eccentricity * modulation * modulation
}

/// Evaluates the 3 Marschner longitudinal hair scattering Gaussian lobes `[M_R, M_TT, M_TRT]`
/// as a function of half-angle $\theta_h$ (radians), cuticle tilt $\alpha$ (radians, e.g. `-0.05`),
/// and longitudinal roughness $\beta \in [0.02, 0.5]$.
#[must_use]
pub fn marschner_longitudinal_lobes(
    theta_h_rad: f32,
    cuticle_tilt_rad: f32,
    beta_rad: f32,
) -> [f32; 3] {
    if !theta_h_rad.is_finite() || !cuticle_tilt_rad.is_finite() || !beta_rad.is_finite() {
        return [0.0; 3];
    }
    let b = beta_rad.clamp(0.02, 0.5);
    let gauss = |center: f32, width: f32| -> f32 {
        let d = (theta_h_rad - center) / width;
        (-0.5 * d * d).exp() / (width * (2.0 * std::f32::consts::PI).sqrt())
    };
    [
        gauss(2.0 * cuticle_tilt_rad, b),
        gauss(-cuticle_tilt_rad, 0.5 * b),
        gauss(-3.0 * cuticle_tilt_rad, 2.0 * b),
    ]
}

#[path = "hair_ribbons.rs"]
mod ribbons;
pub(crate) use ribbons::{Density as RibbonDensity, RibbonBounds, RibbonDetail, ribbon_bounds};

/// Camera-facing ribbon pipeline paired with FemaleDemo::hair_ribbon_mesh.
pub fn ribbon_shader(material: &crate::HairMaterial) -> String {
    format!(
        "{}\n{}",
        crate::hair_bsdf_shader_with_params(material),
        include_str!("hair_ribbons.wgsl")
    )
}
