//! Studio-light visibility of the generated eyes for hosts without hardware rays.
//!
//! The posed lids, lashes and brow around each eye are binned into a uniform grid.
//! Key, fill and ambient visibility are traced on a lattice over the exposed surface
//! and interpolated to the eye vertices. The key's 0.22 rad disc already spreads
//! every shadow on the eye wider than the lattice pitch.
use crate::female_generated_eyes::{EyeFrame, EyeSurface, SIDES};
use glam::Vec3;
use voxy_render::SceneMesh;

/// Studio sources shared with `female_material.wgsl`: axis and angular radius.
pub const KEY_LIGHT: ([f32; 3], f32) = ([-0.5, 0.7, 1.0], 0.22);
pub const FILL_LIGHT: ([f32; 3], f32) = ([0.8, 0.2, 0.5], 0.30);
/// Lids, lashes and the brow ridge close the eye in; farther geometry does not.
pub const AMBIENT_REACH_M: f32 = 0.03;

const OCCLUDER_REACH_M: f32 = 0.045;
const CELLS: usize = 40;
const HALF_ANGLE: f32 = 1.35;
const SURFACE_OFFSET_M: f32 = 0.00006;
const MINIMUM_HIT_M: f32 = 0.00003;
const GOLDEN_ANGLE: f32 = 2.399_963_1;

/// Lattice pitch and rays per lattice point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quality {
    pub lattice: usize,
    pub key: usize,
    pub fill: usize,
    pub ambient: usize,
}

impl Quality {
    /// Still frames: about a millimetre between lattice points.
    pub const OFFLINE: Self = Self {
        lattice: 40,
        key: 32,
        fill: 12,
        ambient: 48,
    };
    /// Interactive hosts that retrace while the face moves.
    pub const REALTIME: Self = Self {
        lattice: 20,
        key: 8,
        fill: 4,
        ambient: 12,
    };
}

/// Key, fill and ambient visibility about both eyes in head bind space, so it
/// stays valid while the head and the gaze move.
#[derive(Clone, Debug)]
pub struct Occlusion {
    lattices: [Lattice; 2],
}

impl Occlusion {
    /// Nothing around the eyes.
    #[must_use]
    pub fn open() -> Self {
        let lattice = Lattice {
            size: 2,
            values: vec![[1.; 3]; 4],
        };
        Self {
            lattices: [lattice.clone(), lattice],
        }
    }

    /// Traces the posed character around the eyes of `frame`. Hidden triangles, the
    /// legacy globes and the wet tissue resting on the eye do not occlude.
    #[must_use]
    pub fn trace(frame: &EyeFrame, face: &SceneMesh, quality: Quality) -> Self {
        let from_head = frame.head.inverse();
        let (scale, rotation, _) = frame.head.to_scale_rotation_translation();
        let to_bind = rotation.inverse();
        let reach = OCCLUDER_REACH_M * scale.max_element();
        let centers = SIDES.map(crate::female_eyes::center);
        let world_centers = [frame.center(0), frame.center(1)];
        let mut occluders = [Vec::new(), Vec::new()];
        let vertices = face.vertices();
        for ids in face.indices().chunks_exact(3) {
            let world =
                [ids[0], ids[1], ids[2]].map(|i| Vec3::from_array(vertices[i as usize].position));
            let centroid = (world[0] + world[1] + world[2]) / 3.;
            for side in 0..SIDES.len() {
                if centroid.distance_squared(world_centers[side]) > reach * reach
                    || ids.iter().any(|&i| {
                        let vertex = &vertices[i as usize];
                        vertex.color[3] <= 0.
                            || crate::female_eyes::is_eye_uv(vertex.uv)
                            || crate::female_eye_tissue::is_wet_uv(vertex.uv)
                    })
                {
                    continue;
                }
                occluders[side]
                    .push(world.map(|point| from_head.transform_point3(point) - centers[side]));
            }
        }
        let sources = [KEY_LIGHT, FILL_LIGHT]
            .map(|(axis, radius)| (to_bind * Vec3::from_array(axis).normalize(), radius));
        let [positive, negative] = occluders;
        let trace = |side: usize, triangles| {
            Lattice::trace(
                &Grid::new(triangles),
                EyeSurface::fitted(),
                frame.rotation[side] * Vec3::Z,
                sources,
                quality,
            )
        };
        Self {
            lattices: [trace(0, positive), trace(1, negative)],
        }
    }

    /// Visibility of every vertex of `eyes`, the posed meshes from
    /// `GeneratedEyes::meshes` for `frame`.
    #[must_use]
    pub fn light(&self, frame: &EyeFrame, eyes: &[SceneMesh]) -> Vec<Vec<[f32; 3]>> {
        let from_head = frame.head.inverse();
        eyes.iter()
            .enumerate()
            .map(|(index, mesh)| {
                let side = (index / 2).min(SIDES.len() - 1);
                let center = crate::female_eyes::center(SIDES[side]);
                mesh.vertices()
                    .iter()
                    .map(|vertex| {
                        let offset =
                            from_head.transform_point3(Vec3::from_array(vertex.position)) - center;
                        self.lattices[side].sample(offset.normalize_or_zero())
                    })
                    .collect()
            })
            .collect()
    }
}

/// Deterministic directions across a disc source of `radius` radians about `axis`.
fn area_light_directions(axis: Vec3, radius: f32, count: usize) -> Vec<Vec3> {
    let (tangent, bitangent) = axis.any_orthonormal_pair();
    (0..count)
        .map(|sample| {
            let spread = radius.tan() * ((sample as f32 + 0.5) / count as f32).sqrt();
            let (sin, cos) = (sample as f32 * GOLDEN_ANGLE).sin_cos();
            (axis + (tangent * cos + bitangent * sin) * spread).normalize()
        })
        .collect()
}

/// Deterministic cosine-weighted directions about `normal`.
pub fn cosine_hemisphere(normal: Vec3, count: usize) -> impl Iterator<Item = Vec3> {
    let (tangent, bitangent) = normal.any_orthonormal_pair();
    (0..count).map(move |sample| {
        let radius = ((sample as f32 + 0.5) / count as f32).sqrt();
        let (sin, cos) = (sample as f32 * GOLDEN_ANGLE).sin_cos();
        tangent * (radius * cos)
            + bitangent * (radius * sin)
            + normal * (1. - radius * radius).sqrt()
    })
}

/// Triangles about one eye centre, binned over `[-OCCLUDER_REACH_M, OCCLUDER_REACH_M]`.
struct Grid {
    starts: Vec<u32>,
    items: Vec<u32>,
    triangles: Vec<[Vec3; 3]>,
}

impl Grid {
    const CELL: f32 = 2. * OCCLUDER_REACH_M / CELLS as f32;

    fn new(triangles: Vec<[Vec3; 3]>) -> Self {
        let ranges: Vec<_> = triangles
            .iter()
            .map(|triangle| {
                (
                    Self::cell_of(triangle[0].min(triangle[1]).min(triangle[2])),
                    Self::cell_of(triangle[0].max(triangle[1]).max(triangle[2])),
                )
            })
            .collect();
        let visit = |range: &([usize; 3], [usize; 3]), action: &mut dyn FnMut(usize)| {
            for z in range.0[2]..=range.1[2] {
                for y in range.0[1]..=range.1[1] {
                    for x in range.0[0]..=range.1[0] {
                        action((z * CELLS + y) * CELLS + x);
                    }
                }
            }
        };
        let mut starts = vec![0_u32; CELLS * CELLS * CELLS + 1];
        for range in &ranges {
            visit(range, &mut |cell| starts[cell + 1] += 1);
        }
        for cell in 1..starts.len() {
            starts[cell] += starts[cell - 1];
        }
        let mut cursor = starts.clone();
        let mut items = vec![0_u32; starts[starts.len() - 1] as usize];
        for (triangle, range) in ranges.iter().enumerate() {
            visit(range, &mut |cell| {
                items[cursor[cell] as usize] = triangle as u32;
                cursor[cell] += 1;
            });
        }
        Self {
            starts,
            items,
            triangles,
        }
    }

    fn cell_of(point: Vec3) -> [usize; 3] {
        ((point + Vec3::splat(OCCLUDER_REACH_M)) / Self::CELL)
            .to_array()
            .map(|value| (value.floor().max(0.) as usize).min(CELLS - 1))
    }

    /// Whether any triangle crosses the ray within `reach`. Triangles past the grid
    /// are not seen.
    fn occluded(&self, origin: Vec3, direction: Vec3, reach: f32) -> bool {
        let mut cell = Self::cell_of(origin);
        let local = (origin + Vec3::splat(OCCLUDER_REACH_M)).to_array();
        let direction_axes = direction.to_array();
        let mut next = [f32::INFINITY; 3];
        let mut pitch = [f32::INFINITY; 3];
        for axis in 0..3 {
            if direction_axes[axis] != 0. {
                let boundary =
                    (cell[axis] + usize::from(direction_axes[axis] > 0.)) as f32 * Self::CELL;
                next[axis] = (boundary - local[axis]) / direction_axes[axis];
                pitch[axis] = Self::CELL / direction_axes[axis].abs();
            }
        }
        loop {
            let index = (cell[2] * CELLS + cell[1]) * CELLS + cell[0];
            let range = self.starts[index] as usize..self.starts[index + 1] as usize;
            if self.items[range]
                .iter()
                .any(|&item| crosses(&self.triangles[item as usize], origin, direction, reach))
            {
                return true;
            }
            let axis = if next[0] <= next[1] && next[0] <= next[2] {
                0
            } else if next[1] <= next[2] {
                1
            } else {
                2
            };
            if next[axis] > reach {
                return false;
            }
            if direction_axes[axis] > 0. {
                if cell[axis] + 1 == CELLS {
                    return false;
                }
                cell[axis] += 1;
            } else {
                if cell[axis] == 0 {
                    return false;
                }
                cell[axis] -= 1;
            }
            next[axis] += pitch[axis];
        }
    }
}

/// Two-sided ray and triangle test over `(MINIMUM_HIT_M, reach)`.
fn crosses(triangle: &[Vec3; 3], origin: Vec3, direction: Vec3, reach: f32) -> bool {
    let first = triangle[1] - triangle[0];
    let second = triangle[2] - triangle[0];
    let across = direction.cross(second);
    let determinant = first.dot(across);
    if determinant.abs() < 1e-16 {
        return false;
    }
    let inverse = 1. / determinant;
    let from = origin - triangle[0];
    let u = from.dot(across) * inverse;
    if !(0. ..=1.).contains(&u) {
        return false;
    }
    let around = from.cross(first);
    let v = direction.dot(around) * inverse;
    if v < 0. || u + v > 1. {
        return false;
    }
    let distance = second.dot(around) * inverse;
    distance > MINIMUM_HIT_M && distance < reach
}

/// Visibility over azimuth and elevation about the head's forward axis.
#[derive(Clone, Debug)]
struct Lattice {
    size: usize,
    values: Vec<[f32; 3]>,
}

impl Lattice {
    fn trace(
        grid: &Grid,
        surface: EyeSurface,
        gaze: Vec3,
        sources: [(Vec3, f32); 2],
        quality: Quality,
    ) -> Self {
        let size = quality.lattice.max(2);
        let angle = |index: usize| (index as f32 / (size - 1) as f32 * 2. - 1.) * HALF_ANGLE;
        let key = area_light_directions(sources[0].0, sources[0].1, quality.key.max(1));
        let fill = area_light_directions(sources[1].0, sources[1].1, quality.fill.max(1));
        let ambient = quality.ambient.max(1);
        let mut values = Vec::with_capacity(size * size);
        for row in 0..size {
            let (sin_elevation, cos_elevation) = angle(row).sin_cos();
            for column in 0..size {
                let (sin_azimuth, cos_azimuth) = angle(column).sin_cos();
                let direction = Vec3::new(
                    sin_azimuth * cos_elevation,
                    sin_elevation,
                    cos_azimuth * cos_elevation,
                );
                let (offset, normal) = surface.point(direction, gaze);
                let origin = offset + normal * SURFACE_OFFSET_M;
                let open = |ray: Vec3, reach: f32| {
                    f32::from(
                        ray.dot(normal) > 0.
                            && !surface.blocks(origin, ray, gaze)
                            && !grid.occluded(origin, ray, reach),
                    )
                };
                let mean = |rays: &[Vec3]| {
                    rays.iter()
                        .map(|&ray| open(ray, f32::INFINITY))
                        .sum::<f32>()
                        / rays.len() as f32
                };
                values.push([
                    mean(&key),
                    mean(&fill),
                    cosine_hemisphere(normal, ambient)
                        .map(|ray| open(ray, AMBIENT_REACH_M))
                        .sum::<f32>()
                        / ambient as f32,
                ]);
            }
        }
        Self { size, values }
    }

    /// Bilinear visibility along a unit direction from the globe centre.
    fn sample(&self, direction: Vec3) -> [f32; 3] {
        let last = (self.size - 1) as f32;
        let coordinate = |angle: f32| ((angle / HALF_ANGLE * 0.5 + 0.5) * last).clamp(0., last);
        let column = coordinate(direction.x.atan2(direction.z));
        let row = coordinate(direction.y.clamp(-1., 1.).asin());
        let (column0, row0) = (
            (column as usize).min(self.size - 2),
            (row as usize).min(self.size - 2),
        );
        let (across, up) = (column - column0 as f32, row - row0 as f32);
        let at = |row: usize, column: usize| self.values[row * self.size + column];
        std::array::from_fn(|channel| {
            let low = at(row0, column0)[channel] * (1. - across)
                + at(row0, column0 + 1)[channel] * across;
            let high = at(row0 + 1, column0)[channel] * (1. - across)
                + at(row0 + 1, column0 + 1)[channel] * across;
            low * (1. - up) + high * up
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::female_generated_eyes::GeneratedEyes;
    use glam::{Mat4, Quat};
    use voxy_render::SceneVertex;

    #[test]
    fn grid_reports_a_crossed_triangle_only_within_reach() {
        let grid = Grid::new(vec![[
            Vec3::new(-0.01, -0.01, 0.02),
            Vec3::new(0.01, -0.01, 0.02),
            Vec3::new(0., 0.02, 0.02),
        ]]);
        assert!(grid.occluded(Vec3::ZERO, Vec3::Z, f32::INFINITY));
        assert!(!grid.occluded(Vec3::ZERO, Vec3::Z, 0.015));
        assert!(!grid.occluded(Vec3::ZERO, Vec3::NEG_Z, f32::INFINITY));
        assert!(!grid.occluded(Vec3::new(0.03, 0., 0.), Vec3::Z, f32::INFINITY));
        let oblique = Vec3::new(0.2, 0.1, 1.).normalize();
        assert!(grid.occluded(Vec3::new(-0.004, -0.002, 0.), oblique, f32::INFINITY));
    }

    #[test]
    fn sources_stay_inside_their_disc_and_hemisphere() {
        let axis = Vec3::from_array(KEY_LIGHT.0).normalize();
        for direction in area_light_directions(axis, KEY_LIGHT.1, 32) {
            assert!((direction.length() - 1.).abs() < 1e-5);
            assert!(direction.angle_between(axis) <= KEY_LIGHT.1 + 1e-4);
        }
        let mean = cosine_hemisphere(Vec3::Y, 256).sum::<Vec3>() / 256.;
        assert!(mean.x.abs() < 0.02 && mean.z.abs() < 0.02);
        assert!((mean.y - 2. / 3.).abs() < 0.02);
    }

    #[test]
    fn a_surface_in_front_of_one_eye_shades_only_that_eye() {
        let frame = EyeFrame {
            head: Mat4::IDENTITY,
            rotation: [Quat::IDENTITY; 2],
            pupil_radius_m: 0.002,
            blink: [0.; 2],
        };
        let eyes = GeneratedEyes::new(64)
            .unwrap()
            .meshes(&frame, None)
            .unwrap();
        let center = frame.center(0);
        let corner = |x: f32, y: f32| SceneVertex {
            position: (center + Vec3::new(x, y, 0.0125)).to_array(),
            uv: [0.; 2],
            color: [1.; 4],
        };
        let cover = SceneMesh::new(
            vec![
                corner(-0.02, -0.02),
                corner(0.02, -0.02),
                corner(0.02, 0.02),
                corner(-0.02, 0.02),
            ],
            vec![0, 1, 2, 0, 2, 3],
        )
        .unwrap();
        let occlusion = Occlusion::trace(&frame, &cover, Quality::OFFLINE);
        let light = occlusion.light(&frame, &eyes);
        assert_eq!(light.len(), eyes.len());
        let apex = |mesh: usize| {
            let side = mesh / 2;
            eyes[mesh]
                .vertices()
                .iter()
                .zip(&light[mesh])
                .max_by(|a, b| {
                    let depth = |v: &SceneVertex| v.position[2] - frame.center(side).z;
                    depth(a.0).total_cmp(&depth(b.0))
                })
                .map(|(_, light)| *light)
                .unwrap()
        };
        assert_eq!(apex(1), [0.; 3], "covered cornea");
        let open = apex(3);
        assert!(
            open[0] > 0.99 && open[1] > 0.99 && open[2] > 0.95,
            "{open:?}"
        );
        for (mesh, values) in eyes.iter().zip(&light) {
            assert_eq!(mesh.vertices().len(), values.len());
            assert!(values.iter().flatten().all(|v| (0. ..=1.).contains(v)));
        }
        let coarse = Occlusion::trace(&frame, &cover, Quality::REALTIME).light(&frame, &eyes);
        assert_eq!(coarse[1].len(), light[1].len());
        let film = cover
            .vertices()
            .iter()
            .map(|vertex| SceneVertex {
                uv: [-1., 0.2],
                ..*vertex
            })
            .collect();
        let film = SceneMesh::new(film, cover.indices().to_vec()).unwrap();
        let wet = Occlusion::trace(&frame, &film, Quality::REALTIME).light(&frame, &eyes);
        assert_ne!(wet[1], coarse[1]);
        assert!(
            wet.iter().flatten().all(|value| value[2] > 0.5),
            "the tear film shades the eye"
        );
        assert!(
            Occlusion::open()
                .light(&frame, &eyes)
                .iter()
                .flatten()
                .all(|value| *value == [1.; 3])
        );
    }
}
