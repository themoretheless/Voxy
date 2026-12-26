//! Moist tissue between the eyelids and the globe: the wet lid margins with their
//! tear menisci, and the caruncle with the plica semilunaris at the inner canthus.
//! Everything uses the opaque wet-tissue material, whose UV is `[-1, roughness]`.
use crate::female_face::{FacePose, LidContour};
use crate::female_generated_eyes::{EyeSurface, LID_CLEARANCE_M, SIDES};
use glam::{Mat4, Vec3};
use voxy_render::SceneVertex;

/// Sections along each lid margin.
const SECTIONS: usize = 65;
/// Lateral extent of the wet margin, as the distance from the face's midline.
const MARGIN_SPAN: [f32; 2] = [0.0244, 0.0438];
/// Points of the concave tear surface from the lid margin up onto the globe.
const MENISCUS_POINTS: usize = 6;
/// Outer and middle margin points, then the meniscus.
const COLUMNS: usize = MENISCUS_POINTS + 2;
/// Height of the tear meniscus on the globe above the lower and below the upper lid.
const MENISCUS_HEIGHT_M: [f32; 2] = [0.00018, 0.00012];
/// Steps from the inner lid edge over the margin towards the lashes, and how far each
/// point stands off the skin. The outer edge is buried, so no rim shows there.
const MARGIN_STEPS_M: [f32; 3] = [0., 0.0005, 0.0010];
const MARGIN_LIFT_M: [f32; 3] = [0.00005, 0.00004, -0.00004];

/// Caruncle patch resolution: from the canthus outwards and from the lower lid up.
const CANTHUS_COLUMNS: usize = 36;
const CANTHUS_ROWS: usize = 36;
/// Centre of the caruncle: distance from the midline, height, depth of its base.
const CARUNCLE_CENTER: Vec3 = Vec3::new(0.0233, 0.7111, 0.1266);
const CARUNCLE_RADIUS: [f32; 2] = [0.0024, 0.0026];
const CARUNCLE_HEIGHT_M: f32 = 0.0015;
/// Both canthi sink behind the closing lids by this much.
const CANTHUS_RECESS_M: f32 = 0.0011;
/// Crest of the plica semilunaris over the globe.
const PLICA_HEIGHT_M: f32 = 0.0002;
/// Half height of the patch; its upper and lower ends stay behind the lids.
const CANTHUS_HALF_HEIGHT_M: f32 = 0.0040;
/// Outer canthus: distances from the midline, then its height and the depth it starts
/// from. It slopes back under the skin where the lids join.
const OUTER_CANTHUS_SPAN: [f32; 2] = [0.0425, 0.0462];
const OUTER_CANTHUS: [f32; 2] = [0.7114, 0.1247];
const OUTER_CANTHUS_DROP_M: f32 = 0.0028;

const SKIN: Vec3 = Vec3::new(0.66, 0.41, 0.32);
const MUCOSA: Vec3 = Vec3::new(0.60, 0.30, 0.26);
const CARUNCLE: Vec3 = Vec3::new(0.68, 0.33, 0.28);
const PLICA: Vec3 = Vec3::new(0.68, 0.43, 0.38);
const SCLERA: Vec3 = Vec3::new(0.60, 0.56, 0.51);
const IRIS: Vec3 = Vec3::new(0.045, 0.052, 0.034);

/// A body triangle and the barycentric weights of a point on it.
type Anchor = ([usize; 3], Vec3);

#[derive(Debug)]
struct Margin {
    side: usize,
    upper: bool,
    /// Inner, middle and outer margin points of every section.
    sections: Vec<[Anchor; 3]>,
}

/// Lid margins bound to the body surface. The caruncle needs no binding.
#[derive(Debug, Default)]
pub struct EyeTissue {
    margins: Vec<Margin>,
}

fn smooth(a: f32, b: f32, value: f32) -> f32 {
    let t = ((value - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl EyeTissue {
    /// `closest` gives the weights of the point of a triangle nearest to a point.
    #[must_use]
    pub fn new(
        body: &[SceneVertex],
        triangles: &[[usize; 3]],
        contour: &LidContour,
        closest: impl Fn(Vec3, [Vec3; 3]) -> Vec3,
    ) -> Self {
        let surface = EyeSurface::fitted();
        // Keep a section in its own plane while it looks for the nearest lid skin.
        let metric = Vec3::new(3., 1., 1.);
        let mut margins = Vec::new();
        for (side, sign) in SIDES.into_iter().enumerate() {
            let center = crate::female_eyes::center(sign);
            let nearby: Vec<_> = triangles
                .iter()
                .map(|&ids| (ids, ids.map(|i| Vec3::from_array(body[i].position))))
                .filter(|(_, t)| t.iter().any(|p| p.distance(center) < 0.02))
                .collect();
            for upper in [false, true] {
                let sections = (0..SECTIONS)
                    .map(|i| {
                        let along = i as f32 / (SECTIONS - 1) as f32;
                        let x = sign * (MARGIN_SPAN[0] + (MARGIN_SPAN[1] - MARGIN_SPAN[0]) * along);
                        let y = [-0.0006, 0., 0.0006]
                            .map(|offset| contour.aperture_at(x + offset)[usize::from(upper)])
                            .iter()
                            .sum::<f32>()
                            / 3.;
                        let front = center.z + surface.front(x - center.x, y - center.y);
                        MARGIN_STEPS_M.map(|step| {
                            let target = Vec3::new(x, y, front + LID_CLEARANCE_M + step) * metric;
                            nearby
                                .iter()
                                .map(|&(ids, triangle)| {
                                    let triangle = triangle.map(|p| p * metric);
                                    let weights = closest(target, triangle);
                                    let point = triangle[0] * weights.x
                                        + triangle[1] * weights.y
                                        + triangle[2] * weights.z;
                                    ((ids, weights), point.distance_squared(target))
                                })
                                .min_by(|a, b| a.1.total_cmp(&b.1))
                                .expect("lid surface near the eye")
                                .0
                        })
                    })
                    .collect();
                margins.push(Margin {
                    side,
                    upper,
                    sections,
                });
            }
        }
        Self { margins }
    }

    /// Appends all tissue for the posed `body`. Vertex and index counts never change.
    pub fn append(
        &self,
        body: &[SceneVertex],
        normals: &[Vec3],
        vertices: &mut Vec<SceneVertex>,
        indices: &mut Vec<u32>,
        head: Mat4,
        pose: FacePose,
    ) {
        let from_head = head.inverse();
        for margin in &self.margins {
            let mut lines = margin
                .sections
                .iter()
                .map(|section| {
                    std::array::from_fn::<_, 3, _>(|step| {
                        let (ids, weights) = section[step];
                        let mut point = Vec3::ZERO;
                        let mut normal = Vec3::ZERO;
                        for i in 0..3 {
                            point += Vec3::from_array(body[ids[i]].position) * weights[i];
                            normal += normals[ids[i]] * weights[i];
                        }
                        let lifted =
                            point + normal.try_normalize().unwrap_or(Vec3::Z) * MARGIN_LIFT_M[step];
                        from_head.transform_point3(lifted)
                    })
                })
                .collect::<Vec<_>>();
            // Triangle edges of the coarse lid leave small steps between sections.
            for _ in 0..3 {
                let source = lines.clone();
                for i in 1..SECTIONS - 1 {
                    for k in 0..3 {
                        lines[i][k] =
                            source[i][k] * 0.5 + (source[i - 1][k] + source[i + 1][k]) * 0.25;
                    }
                }
            }
            let sign = SIDES[margin.side];
            let eye = Eye::new(sign, pose);
            let closed = smooth(0.5, 1., pose.blink_for_side(sign));
            let mut grid = Vec::with_capacity(SECTIONS * COLUMNS);
            for (i, line) in lines.into_iter().enumerate() {
                let along = i as f32 / (SECTIONS - 1) as f32;
                let taper = smooth(0., 0.12, along) * (1. - smooth(0.90, 1., along));
                let height = MENISCUS_HEIGHT_M[usize::from(margin.upper)] * (0.35 + 0.65 * taper);
                // Both ends sink into the lid instead of stopping in the open.
                // Closed margins meet in a pit at the inner canthus; there the strip
                // withdraws further, so only skin folds show.
                let depth =
                    0.0005 * (1. - taper) + 0.0009 * closed * (1. - smooth(0., 0.18, along));
                let sink = if margin.upper { Vec3::Y } else { Vec3::NEG_Y } * depth;
                let line = line.map(|point| point + sink);
                grid.extend(eye.margin_section(line, margin.upper, height));
            }
            let flip = (sign < 0.) != margin.upper;
            push_grid(vertices, indices, &grid, COLUMNS, head, flip);
        }
        for sign in SIDES {
            let eye = Eye::new(sign, pose);
            let blink = pose.blink_for_side(sign);
            for grid in [eye.canthus(blink), eye.outer_canthus(blink)] {
                push_grid(vertices, indices, &grid, CANTHUS_COLUMNS, head, sign > 0.);
            }
        }
    }
}

/// Opaque wet tissue. The tear film is part of it and clear in life, and the caruncle
/// merges into the globe, so neither shades the eye. Hosts may move the fill light's
/// visibility into the first coordinate, which then spans `-1..=-0.75`.
#[must_use]
pub fn is_wet_uv(uv: [f32; 2]) -> bool {
    (-1. ..=-0.75).contains(&uv[0])
}

/// Head-space position, linear albedo and roughness.
#[derive(Clone, Copy, Debug)]
struct Wet {
    point: Vec3,
    color: Vec3,
    roughness: f32,
}

/// Rows run along the lid, or up the canthus; columns run across.
fn push_grid(
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    grid: &[Wet],
    columns: usize,
    head: Mat4,
    flip: bool,
) {
    let base = u32::try_from(vertices.len()).expect("eye tissue vertex count");
    vertices.extend(grid.iter().map(|wet| SceneVertex {
        position: head.transform_point3(wet.point).to_array(),
        uv: [-1., wet.roughness],
        color: wet.color.extend(1.).to_array(),
    }));
    let stride = columns as u32;
    for row in 0..(grid.len() / columns) as u32 - 1 {
        for column in 0..stride - 1 {
            let a = base + row * stride + column;
            let [b, c, d] = [a + stride, a + 1, a + stride + 1];
            if flip {
                indices.extend([a, c, b, b, c, d]);
            } else {
                indices.extend([a, b, c, b, d, c]);
            }
        }
    }
}

/// One posed globe in head space.
#[derive(Clone, Copy, Debug)]
struct Eye {
    surface: EyeSurface,
    center: Vec3,
    gaze: Vec3,
    sign: f32,
}

impl Eye {
    fn new(sign: f32, pose: FacePose) -> Self {
        Self {
            surface: EyeSurface::fitted(),
            center: crate::female_eyes::center(sign),
            gaze: pose.eye_rotation(sign) * Vec3::Z,
            sign,
        }
    }

    /// Colour of the eye under the thin edge of the tear film, so the edge vanishes.
    fn under_film(self, offset: Vec3) -> Vec3 {
        let across = (offset - self.gaze * offset.dot(self.gaze)).length();
        let limbus = crate::female_generated_eyes::anatomy().iris_radius_mm * 0.001;
        IRIS.lerp(SCLERA, smooth(limbus - 0.0005, limbus + 0.0004, across))
    }

    /// Cross-section of a wet lid margin and its tear meniscus, from the lashes to
    /// the globe. `line` holds the inner, middle and outer points of the lid margin.
    fn margin_section(self, line: [Vec3; 3], upper: bool, height: f32) -> [Wet; COLUMNS] {
        let [inner, middle, outer] = line;
        let (contact, normal) = self
            .surface
            .point((inner - self.center).normalize(), self.gaze);
        let open = if upper { Vec3::NEG_Y } else { Vec3::Y };
        let climb = (open - normal * open.dot(normal)).normalize_or_zero();
        let (top, top_normal) = self
            .surface
            .point((contact + climb * height).normalize(), self.gaze);
        // The film faces up into the key light, the globe beside it does not.
        let top_color = self.under_film(top) * 0.62;
        let top = self.center + top + top_normal * 0.000_015;
        let reach = (height / middle.distance(inner).max(1e-6)).min(0.8);
        let start = inner.lerp(middle, reach);
        // The film hangs in the wedge between lid and globe, concave towards the air.
        let wedge = (self.center + contact + normal * 0.000_01).lerp(inner, 0.5);
        std::array::from_fn(|column| match column {
            0 => Wet {
                point: outer,
                color: SKIN,
                roughness: 0.5,
            },
            1 => Wet {
                point: middle,
                color: MUCOSA,
                roughness: 0.34,
            },
            _ => {
                let t = (column - 2) as f32 / (MENISCUS_POINTS - 1) as f32;
                let point =
                    start * (1. - t) * (1. - t) + wedge * (2. * t * (1. - t)) + top * (t * t);
                Wet {
                    point,
                    color: MUCOSA.lerp(top_color, smooth(0.4, 1., t)),
                    roughness: 0.16 + 0.1 * (1. - t),
                }
            }
        })
    }

    /// Caruncle and plica semilunaris as one height field over the inner canthus.
    fn canthus(self, blink: f32) -> Vec<Wet> {
        let recess = CANTHUS_RECESS_M * smooth(0.25, 0.95, blink);
        // The fold flattens and withdraws when the eye turns towards the nose.
        let adduction = (-self.gaze.x * self.sign).max(0.);
        self.patch(|across, up| {
            let y = CARUNCLE_CENTER.y + 0.0004 + up * CANTHUS_HALF_HEIGHT_M;
            // The free edge is a crescent. It swings out below and tucks in above, where
            // the upper lid shades the globe.
            let bow = if up < 0. { 0.0016 } else { -0.0030 };
            let edge = 0.0250 + bow * up * up - 0.004 * adduction;
            let x = 0.0208 + (edge - 0.0208) * across;
            let q = [
                (x - CARUNCLE_CENTER.x) / CARUNCLE_RADIUS[0],
                (y - CARUNCLE_CENTER.y) / CARUNCLE_RADIUS[1],
            ];
            let lobes = (x * 3900.).sin() * (y * 3300. + x * 1700.).sin();
            let mound = CARUNCLE_CENTER.z - recess
                + CARUNCLE_HEIGHT_M * (1. - q[0] * q[0] - q[1] * q[1]).max(-1.2)
                + 0.000_015 * lobes;
            let offset = self.sign * x - self.center.x;
            let crest = smooth(0.40, 0.84, across) * (1. - smooth(0.84, 1., across));
            let fold = self.center.z
                + self.surface.front(offset, y - self.center.y)
                + 0.000_02
                + PLICA_HEIGHT_M * (1. - 0.5 * blink) * crest;
            // Polynomial smooth maximum joins the two without a crease.
            let blend = (0.5 + 0.5 * (mound - fold) / 0.0006).clamp(0., 1.);
            let z = fold + (mound - fold) * blend + 0.0006 * blend * (1. - blend);
            let flesh = CARUNCLE * (1. + 0.06 * lobes);
            let rim = PLICA.lerp(SCLERA, smooth(0.62, 1., across));
            Wet {
                point: Vec3::new(self.sign * x, y, z),
                color: rim.lerp(flesh, blend) * pocket(up),
                // Material coordinates must not depend on the pose.
                roughness: 0.30 - 0.08 * smooth(0.45, 0.75, across),
            }
        })
    }

    /// Conjunctiva that closes the outer canthus between the globe and the lids.
    fn outer_canthus(self, blink: f32) -> Vec<Wet> {
        let recess = CANTHUS_RECESS_M * smooth(0.25, 0.95, blink);
        self.patch(|across, up| {
            let x =
                OUTER_CANTHUS_SPAN[0] + (OUTER_CANTHUS_SPAN[1] - OUTER_CANTHUS_SPAN[0]) * across;
            Wet {
                point: Vec3::new(
                    self.sign * x,
                    OUTER_CANTHUS[0] + up * CANTHUS_HALF_HEIGHT_M,
                    OUTER_CANTHUS[1] - recess - OUTER_CANTHUS_DROP_M * across,
                ),
                color: PLICA.lerp(MUCOSA, 0.6 * smooth(0.3, 0.8, across)) * pocket(up),
                roughness: 0.28,
            }
        })
    }

    /// Samples a canthus patch; both arguments of `at` run away from the midline and up.
    fn patch(self, at: impl Fn(f32, f32) -> Wet) -> Vec<Wet> {
        (0..CANTHUS_ROWS * CANTHUS_COLUMNS)
            .map(|i| {
                at(
                    (i % CANTHUS_COLUMNS) as f32 / (CANTHUS_COLUMNS - 1) as f32,
                    2. * (i / CANTHUS_COLUMNS) as f32 / (CANTHUS_ROWS - 1) as f32 - 1.,
                )
            })
            .collect()
    }
}

/// Less light reaches the ends of a canthus patch, which lie behind the lids.
fn pocket(up: f32) -> f32 {
    1. - 0.2 * smooth(0.4, 0.8, up.abs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caruncle_is_mirrored_stays_on_the_globe_and_sinks_when_the_eye_closes() {
        let pose = FacePose::default();
        let [right, left] = SIDES.map(|sign| Eye::new(sign, pose).canthus(0.));
        assert_eq!(right.len(), CANTHUS_ROWS * CANTHUS_COLUMNS);
        for (a, b) in right.iter().zip(&left) {
            assert!((a.point.x + b.point.x).abs() < 1e-7);
            assert_eq!(a.point.y, b.point.y);
        }
        let eye = Eye::new(1., pose);
        let peak = |grid: &[Wet]| {
            grid.iter()
                .filter(|w| (0.0220..0.0230).contains(&w.point.x))
                .map(|w| w.point.z)
                .fold(f32::MIN, f32::max)
        };
        for wet in &right {
            let (distance, _) = eye.surface.distance(wet.point - eye.center, eye.gaze);
            assert!(distance > 0., "tissue inside the globe at {}", wet.point);
        }
        let closed = eye.canthus(1.);
        assert_eq!(closed.len(), right.len());
        assert!(peak(&closed) < peak(&right) - 0.0007);
    }

    #[test]
    fn meniscus_joins_the_lid_to_the_globe_with_a_concave_surface() {
        let eye = Eye::new(1., FacePose::default());
        let z = eye.center.z + eye.surface.front(0., -0.0049);
        let inner = Vec3::new(eye.center.x, eye.center.y - 0.0049, z + LID_CLEARANCE_M);
        let line = [0., 0.0005, 0.0010].map(|step| inner + Vec3::Z * step);
        let section = eye.margin_section(line, false, MENISCUS_HEIGHT_M[0]);
        let last = section[COLUMNS - 1].point;
        let (distance, _) = eye.surface.distance(last - eye.center, eye.gaze);
        assert!((0. ..0.00003).contains(&distance));
        assert!(last.y > inner.y + 0.5 * MENISCUS_HEIGHT_M[0]);
        let start = section[2].point;
        let middle = section[2 + MENISCUS_POINTS / 2].point;
        let chord = start.lerp(last, 0.6);
        assert!(middle.y < chord.y, "film bulges out of the wedge");
    }

    /// Front-view points where the tissue lies before the posed skin.
    fn exposed(skin: &[[Vec3; 3]], tissue: &[[Vec3; 3]]) -> Vec<glam::Vec2> {
        let front = |x: f32, y: f32, triangles: &[[Vec3; 3]]| {
            let point = glam::Vec2::new(x, y);
            triangles
                .iter()
                .filter_map(|&[a, b, c]| {
                    let (ab, ac) = ((b - a).truncate(), (c - a).truncate());
                    let area = ab.perp_dot(ac);
                    let from = point - a.truncate();
                    let u = from.perp_dot(ac) / area;
                    let v = ab.perp_dot(from) / area;
                    (area.abs() > 1e-14 && u >= 0. && v >= 0. && u + v <= 1.)
                        .then_some(a.z + u * (b.z - a.z) + v * (c.z - a.z))
                })
                .reduce(f32::max)
        };
        let mut seen = Vec::new();
        for side in SIDES {
            for column in 0..70 {
                for row in 0..36 {
                    let x = side * (0.0205 + column as f32 * 0.000_37);
                    let y = 0.7055 + row as f32 * 0.000_37;
                    let Some(wet) = front(x, y, tissue) else {
                        continue;
                    };
                    if front(x, y, skin).is_none_or(|z| z < wet) {
                        seen.push(glam::Vec2::new(x, y));
                    }
                }
            }
        }
        seen
    }

    #[test]
    #[cfg_attr(not(feature = "slow-tests"), ignore = "slow: --features slow-tests")]
    fn actual_lids_show_the_tissue_when_open_and_only_its_seam_when_closed() {
        let body = voxy_render::ObjAsset::parse(
            include_str!("../../../assets/characters/blender-female/body.obj"),
            voxy_render::ObjLimits::default(),
        )
        .unwrap();
        let rest = body.mesh.vertices();
        let contour = LidContour::new(rest, body.mesh.indices());
        let features = crate::female_features::FaceFeatures::new(rest, body.mesh.indices());
        let mut counts = None;
        let mut visible = Vec::new();
        for blink in [0., 0.5, 1.] {
            let pose = FacePose {
                blink,
                ..Default::default()
            };
            let mut skin = rest.to_vec();
            crate::female_face::deform_with_contour(&mut skin, rest.len(), pose, Some(&contour));
            let mut normals = vec![Vec3::ZERO; skin.len()];
            let mut lids = Vec::new();
            for ids in body.mesh.indices().chunks_exact(3) {
                let t: [Vec3; 3] =
                    std::array::from_fn(|k| Vec3::from_array(skin[ids[k] as usize].position));
                for &id in ids {
                    normals[id as usize] += (t[1] - t[0]).cross(t[2] - t[0]);
                }
                if t.iter()
                    .all(|p| (0.695..0.735).contains(&p.y) && p.z > 0.115 && p.x.abs() < 0.055)
                {
                    lids.push(t);
                }
            }
            for normal in &mut normals {
                *normal = normal.normalize_or(Vec3::Z);
            }
            let (mut vertices, mut indices) = (Vec::new(), Vec::new());
            features.append(
                &skin,
                &normals,
                &mut vertices,
                &mut indices,
                Mat4::IDENTITY,
                pose,
            );
            let wet = |v: &SceneVertex| {
                v.uv[0] == -1. && (0.70..0.725).contains(&v.position[1]) && v.position[2] > 0.1
            };
            let tissue: Vec<[Vec3; 3]> = indices
                .chunks_exact(3)
                .map(|ids| std::array::from_fn(|k| vertices[ids[k] as usize]))
                .filter(|t: &[SceneVertex; 3]| t.iter().all(wet))
                .map(|t| t.map(|v| Vec3::from_array(v.position)))
                .collect();
            let count = (vertices.len(), indices.len(), tissue.len());
            assert_eq!(*counts.get_or_insert(count), count);
            for &[a, b, c] in &tissue {
                assert!(a.is_finite() && b.is_finite() && c.is_finite());
            }
            visible.push(exposed(&lids, &tissue));
        }
        let [open, half, closed] = &visible[..] else {
            unreachable!()
        };
        assert!(open.len() > 200, "the open eye hides its wet tissue");
        assert!(half.len() < open.len());
        for point in closed {
            // Closed margins still show a moist line where they touch. At the corners
            // the skin folds into a small pit beside the line, which the tissue fills.
            let reach = if !(0.0230..0.0440).contains(&point.x.abs()) {
                0.0006
            } else {
                0.0002
            };
            let line = crate::female_face::lid_closure_line(point.x);
            assert!(
                (point.y - line).abs() < reach,
                "tissue shows through the closed lid at {point}"
            );
        }
    }
}
