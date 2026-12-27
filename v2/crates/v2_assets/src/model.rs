//! What every model file is read into: meshes, materials and the tree they hang on.

use crate::ImageData;
use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use v2_math::{Mat4, Quat, Vec3};

pub const MAX_VERTICES: usize = 1_000_000;
pub const MAX_INDICES: usize = 3_000_000;

pub(crate) fn check_counts(vertices: usize, indices: usize) -> Result<(), String> {
    if vertices > MAX_VERTICES || indices > MAX_INDICES {
        return Err(format!(
            "more than {MAX_VERTICES} vertices or {MAX_INDICES} indices"
        ));
    }
    Ok(())
}

/// Triangles. Everything but the positions may be empty when the file does not tell it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    /// Zero, or none at all, where the triangles are flat.
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub uvs: Vec<[f32; 2]>,
    /// Linear, with alpha.
    pub colors: Vec<[f32; 4]>,
    /// Places in the joint list of the skin, with the share that each of them has.
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
}

impl MeshData {
    /// Normals weighted by area, in which vertices with the same link count as one.
    pub(crate) fn linked_normals(&self, links: &[u32]) -> Vec<[f32; 3]> {
        let mut sums = vec![[0.0f64; 3]; links.len()];
        for tri in self.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| self.positions[tri[i] as usize].map(f64::from));
            let (u, v) = (
                [0, 1, 2].map(|i| b[i] - a[i]),
                [0, 1, 2].map(|i| c[i] - a[i]),
            );
            let area = [0, 1, 2].map(|i| {
                let (j, k) = ((i + 1) % 3, (i + 2) % 3);
                u[j] * v[k] - u[k] * v[j]
            });
            for &i in tri {
                let sum = &mut sums[links[i as usize] as usize];
                *sum = [0, 1, 2].map(|i| sum[i] + area[i]);
            }
        }
        let normal = |&link: &u32| {
            let sum = sums[link as usize];
            let length = sum.iter().map(|v| v * v).sum::<f64>().sqrt();
            sum.map(|v| {
                if length > 0.0 {
                    (v / length) as f32
                } else {
                    0.0
                }
            })
        };
        links.iter().map(normal).collect()
    }

    /// The first vertex at the position of each.
    pub(crate) fn same_places(&self) -> Vec<u32> {
        let mut firsts = HashMap::new();
        let link = |(i, p): (usize, &[f32; 3])| {
            // Both zeros are the same place.
            *firsts
                .entry(p.map(|v| (v + 0.0).to_bits()))
                .or_insert(i as u32)
        };
        self.positions.iter().enumerate().map(link).collect()
    }

    /// Makes the surface smooth wherever vertices share a position.
    pub(crate) fn smooth(&mut self) {
        self.normals = self.linked_normals(&self.same_places());
    }

    fn append(&mut self, other: &MeshData, place: &Mat4, pose: Option<&[Mat4]>) {
        let base = self.positions.len();
        let count = other.positions.len();
        let normal = cofactor(place);
        for i in 0..count {
            let posed = pose.map(|joints| other.posed(i, joints));
            let (place, normal) = match &posed {
                Some(m) => (m, cofactor(m)),
                None => (place, normal),
            };
            self.positions
                .push(place.transform_point(other.positions[i].into()).to_array());
            if let Some(&n) = other.normals.get(i) {
                self.normals.resize(base + i, [0.0; 3]);
                let n = normal.transform_point(n.into()).normalize_or_zero();
                self.normals.push(n.to_array());
            }
        }
        extend(&mut self.uvs, &other.uvs, base, count, [0.0; 2]);
        extend(&mut self.colors, &other.colors, base, count, [1.0; 4]);
        if !self.normals.is_empty() {
            self.normals.resize(base + count, [0.0; 3]);
        }
        let base = base as u32;
        let first = pose.map(|joints| other.posed(0, joints));
        let is_mirrored = determinant(first.as_ref().unwrap_or(place)) < 0.0;
        for tri in other.indices.chunks_exact(3) {
            let [a, b, c] = [tri[0] + base, tri[1] + base, tri[2] + base];
            self.indices
                .extend(if is_mirrored { [a, c, b] } else { [a, b, c] });
        }
    }

    /// Where the joints take a vertex.
    fn posed(&self, i: usize, joints: &[Mat4]) -> Mat4 {
        let mut sum = Mat4 {
            cols: [[0.0; 4]; 4],
        };
        let shares = self.joints[i].iter().zip(self.weights[i]);
        for (&joint, weight) in shares.filter(|s| s.1 > 0.0) {
            let joint = &joints[joint as usize];
            for (sum, col) in sum.cols.iter_mut().zip(&joint.cols) {
                *sum = std::array::from_fn(|k| sum[k] + col[k] * weight);
            }
        }
        sum
    }
}

/// Adds values that one of the two meshes may not have.
fn extend<T: Copy>(all: &mut Vec<T>, more: &[T], base: usize, count: usize, missing: T) {
    if all.is_empty() && more.is_empty() {
        return;
    }
    all.resize(base, missing);
    all.extend_from_slice(more);
    all.resize(base + count, missing);
}

fn columns(m: &Mat4) -> [Vec3; 3] {
    [0, 1, 2].map(|i| Vec3::new(m.cols[i][0], m.cols[i][1], m.cols[i][2]))
}

fn determinant(m: &Mat4) -> f32 {
    let [x, y, z] = columns(m);
    x.cross(y).dot(z)
}

/// Turns normals the way `m` turns the surface, also when it squeezes or mirrors it.
fn cofactor(m: &Mat4) -> Mat4 {
    let axes = columns(m);
    // Products of small sizes would be nothing.
    let size = axes.iter().map(|a| a.length()).fold(0.0, f32::max);
    let [x, y, z] = axes.map(|a| if size > 0.0 { a / size } else { a });
    let sign = if x.cross(y).dot(z) < 0.0 { -1.0 } else { 1.0 };
    let col = |a: Vec3, b: Vec3| {
        let c = a.cross(b) * sign;
        [c.x, c.y, c.z, 0.0]
    };
    Mat4 {
        cols: [col(y, z), col(z, x), col(x, y), [0.0, 0.0, 0.0, 1.0]],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wrap {
    Clamp,
    Repeat,
    Mirror,
}

/// How a picture is read between and beyond its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sampler {
    pub wrap: [Wrap; 2],
    pub linear_mag: bool,
    pub linear_min: bool,
    pub linear_mip: bool,
    pub mips: bool,
    pub anisotropy: u16,
}

impl Default for Sampler {
    fn default() -> Self {
        Self {
            wrap: [Wrap::Repeat; 2],
            linear_mag: true,
            linear_min: true,
            linear_mip: true,
            mips: true,
            anisotropy: 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    /// What import settings call it.
    pub key: String,
    /// Linear, with alpha.
    pub color: [f32; 4],
    /// Metallic and roughness, or `None` when the file has no say in it.
    pub surface: Option<[f32; 2]>,
    pub emissive: [f32; 3],
    pub double_sided: bool,
    /// Alpha from which on a pixel is seen. With 0 every pixel with some alpha is.
    pub cutoff: Option<f32>,
    pub image: Option<usize>,
    pub sampler: Sampler,
}

impl Default for Material {
    /// For triangles without any, which may wind either way.
    fn default() -> Self {
        Self {
            key: "material#default".into(),
            color: [1.0; 4],
            surface: None,
            emissive: [0.0; 3],
            double_sided: true,
            cutoff: None,
            image: None,
            sampler: Sampler::default(),
        }
    }
}

/// Triangles of one material.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelPart {
    pub mesh: MeshData,
    pub material: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelNode {
    pub name: String,
    pub parent: Option<usize>,
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
    /// Of the parts of the model. Nodes with the same mesh share them.
    pub parts: Range<usize>,
    pub skin: Option<usize>,
}

impl ModelNode {
    pub fn local(&self) -> Mat4 {
        Mat4::from_trs(self.translation, self.rotation, self.scale)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    /// Nodes, in the order in which vertices count them.
    pub joints: Vec<usize>,
    /// From the space of the mesh to that of each joint.
    pub inverse_binds: Vec<Mat4>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Property {
    Translation,
    Rotation,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interpolation {
    Linear,
    Step,
    /// Three values for every key: the tangent before it, the value, the tangent after it.
    Cubic,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub node: usize,
    pub property: Property,
    pub interpolation: Interpolation,
    /// Seconds, growing.
    pub times: Vec<f32>,
    /// The last number is 0 except for rotations.
    pub values: Vec<[f32; 4]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Animation {
    pub name: String,
    /// Time of the last key.
    pub duration: f32,
    pub channels: Vec<Channel>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelData {
    /// Empty when the file has no tree. The parts are the whole model then.
    pub nodes: Vec<ModelNode>,
    pub parts: Vec<ModelPart>,
    pub materials: Vec<Material>,
    pub images: Vec<ImageData>,
    pub skins: Vec<Skin>,
    pub animations: Vec<Animation>,
    /// What the file has and nobody shows yet.
    pub notes: Vec<String>,
}

impl ModelData {
    pub fn from_mesh(mesh: MeshData) -> Self {
        Self {
            parts: vec![ModelPart { mesh, material: 0 }],
            materials: vec![Material::default()],
            ..Self::default()
        }
    }

    /// Makes the parts that `which` picks smooth. All parts of a mesh are one surface.
    pub(crate) fn smooth(&mut self, which: impl Fn(&MeshData) -> bool) {
        let mut meshes: Vec<_> = self.nodes.iter().map(|n| n.parts.clone()).collect();
        if meshes.is_empty() {
            meshes.push(0..self.parts.len());
        }
        meshes.sort_by_key(|m| m.start);
        meshes.dedup();
        for range in meshes {
            let parts = &mut self.parts[range];
            let picked: Vec<_> = parts.iter().map(|p| which(&p.mesh)).collect();
            if !picked.contains(&true) {
                continue;
            }
            if let [part] = parts {
                part.mesh.smooth();
                continue;
            }
            let mut whole = MeshData::default();
            for ModelPart { mesh, .. } in &*parts {
                let base = whole.positions.len() as u32;
                whole.positions.extend_from_slice(&mesh.positions);
                whole.indices.extend(mesh.indices.iter().map(|i| base + i));
            }
            whole.smooth();
            let mut rest = &whole.normals[..];
            for (part, is_picked) in parts.iter_mut().zip(picked) {
                let (own, others) = rest.split_at(part.mesh.positions.len());
                rest = others;
                if is_picked {
                    part.mesh.normals = own.to_vec();
                }
            }
        }
    }

    /// Place of every node in the model. The parents form no circle.
    pub fn world(&self) -> Vec<Mat4> {
        let mut world: Vec<Option<Mat4>> = vec![None; self.nodes.len()];
        for start in 0..self.nodes.len() {
            let mut path = Vec::new();
            let mut next = Some(start);
            while let Some(i) = next.filter(|&i| world[i].is_none()) {
                path.push(i);
                next = self.nodes[i].parent;
            }
            let mut above = next.and_then(|i| world[i]).unwrap_or(Mat4::IDENTITY);
            for i in path.into_iter().rev() {
                above = above * self.nodes[i].local();
                world[i] = Some(above);
            }
        }
        world.into_iter().flatten().collect()
    }

    /// The whole model with every node in its place, one part for each material in use. Skinned
    /// meshes are where the nodes put their joints.
    pub fn baked(&self) -> Vec<ModelPart> {
        if self.nodes.is_empty() {
            return self.parts.clone();
        }
        let world = self.world();
        let mut baked: Vec<ModelPart> = Vec::new();
        for (node, place) in self.nodes.iter().zip(&world) {
            let pose = node.skin.map(|skin| self.pose(&self.skins[skin], &world));
            for part in &self.parts[node.parts.clone()] {
                let same = baked.iter().position(|b| b.material == part.material);
                let at = same.unwrap_or_else(|| {
                    baked.push(ModelPart {
                        mesh: MeshData::default(),
                        material: part.material,
                    });
                    baked.len() - 1
                });
                let is_skinned = !part.mesh.joints.is_empty();
                let pose = pose.as_deref().filter(|_| is_skinned);
                baked[at].mesh.append(&part.mesh, place, pose);
            }
        }
        baked
    }

    /// What to show of the model: all of it, or the mesh of one node in its own space.
    pub fn shown(&self, node: Option<usize>) -> Result<Cow<'_, [ModelPart]>, String> {
        let Some(i) = node else {
            return Ok(Cow::Owned(self.baked()));
        };
        let node = self.nodes.get(i);
        let node = node.ok_or_else(|| format!("the model has no node {i}"))?;
        Ok(Cow::Borrowed(&self.parts[node.parts.clone()]))
    }

    /// Lowest and highest corner of the box around everything.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let parts = self.baked();
        let points = parts.iter().flat_map(|p| &p.mesh.positions);
        let points = points.map(|&p| (Vec3::from(p), Vec3::from(p)));
        points.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// Points and indices of everything that `shown` gives.
    #[allow(clippy::type_complexity)]
    pub fn triangles(&self, node: Option<usize>) -> Result<(Vec<[f32; 3]>, Vec<u32>), String> {
        let (mut points, mut indices) = (Vec::new(), Vec::new());
        for part in self.shown(node)?.iter() {
            let base = points.len() as u32;
            points.extend_from_slice(&part.mesh.positions);
            indices.extend(part.mesh.indices.iter().map(|i| base + i));
        }
        Ok((points, indices))
    }

    fn pose(&self, skin: &Skin, world: &[Mat4]) -> Vec<Mat4> {
        let joints = skin.joints.iter().zip(&skin.inverse_binds);
        joints.map(|(&joint, bind)| world[joint] * *bind).collect()
    }
}

/// Translation, rotation and scale that make up `m`, if there are such.
pub fn decompose(m: &Mat4) -> Option<(Vec3, Quat, Vec3)> {
    let mut axes = columns(m);
    let mut scale = axes.map(|a| a.length());
    if !m.cols.iter().flatten().all(|v| v.is_finite()) || scale.contains(&0.0) {
        return None;
    }
    if determinant(m) < 0.0 {
        scale[0] = -scale[0];
    }
    for (axis, scale) in axes.iter_mut().zip(scale) {
        *axis *= 1.0 / scale;
    }
    let [x, y, z] = axes;
    // The largest of the four numbers comes first, the others follow from it.
    let trace = x.x + y.y + z.z;
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [(y.z - z.y) / s, (z.x - x.z) / s, (x.y - y.x) / s, s / 4.0]
    } else if x.x > y.y && x.x > z.z {
        let s = (1.0 + x.x - y.y - z.z).sqrt() * 2.0;
        [s / 4.0, (x.y + y.x) / s, (z.x + x.z) / s, (y.z - z.y) / s]
    } else if y.y > z.z {
        let s = (1.0 + y.y - x.x - z.z).sqrt() * 2.0;
        [(x.y + y.x) / s, s / 4.0, (y.z + z.y) / s, (z.x - x.z) / s]
    } else {
        let s = (1.0 + z.z - x.x - y.y).sqrt() * 2.0;
        [(z.x + x.z) / s, (y.z + z.y) / s, s / 4.0, (x.y - y.x) / s]
    };
    let rotation = Quat::new(q[0], q[1], q[2], q[3]).normalize();
    let translation = Vec3::new(m.cols[3][0], m.cols[3][1], m.cols[3][2]);
    let scale = Vec3::from(scale);
    // Whatever is squeezed along a slope cannot be told this way.
    let again = Mat4::from_trs(translation, rotation, scale);
    let size = scale.x.abs().max(scale.y.abs()).max(scale.z.abs());
    let is_same =
        (0..3).all(|c| (0..3).all(|r| (again.cols[c][r] - m.cols[c][r]).abs() <= 1e-4 * size));
    let is_affine = [0, 1, 2, 3].map(|c| m.cols[c][3]) == [0.0, 0.0, 0.0, 1.0];
    (is_same && is_affine).then_some((translation, rotation, scale))
}

/// Whether a file of this name holds a model.
pub fn is_model_key(key: &str) -> bool {
    let end = key.rsplit_once('.').map_or("", |(_, end)| end);
    ["glb", "gltf", "obj"].contains(&&end.to_ascii_lowercase()[..])
}

/// Splits `models/a.glb#3` into the file and the number of the node.
pub fn split_node(mesh: &str) -> (&str, Option<usize>) {
    let split = mesh.rsplit_once('#');
    match split.and_then(|(file, node)| Some((file, node.parse().ok()?))) {
        Some((file, node)) => (file, Some(node)),
        None => (mesh, None),
    }
}
