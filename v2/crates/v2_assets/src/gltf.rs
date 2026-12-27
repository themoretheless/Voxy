//! Self-written glTF 2.0 reader: `.glb` and `.gltf`, meshes, base colours, skins and animations.

use crate::ImageData;
use crate::image::{MAX_IMAGE_BYTES, decode_within};
use crate::model::*;
use std::collections::HashMap;
use std::ops::Range;
use v2_ecs::{JsonValue, parse_json};
use v2_math::{Mat4, Quat, Vec3};

const MAX_NODES: usize = 1024;
const MAX_BUFFERS: usize = 64;
const MAX_IMAGES: usize = 64;
const MAX_SIDE: usize = 4096;
const MAX_JOINTS: usize = 256;
const MAX_JSON: usize = 32 << 20;
/// Of all animations of a file together.
const MAX_KEYS: usize = 4_000_000;

type Read<'a> = dyn FnMut(&str) -> Result<Vec<u8>, String> + 'a;

/// Reads a model. `read` gets the URI of every other file that belongs to it.
pub fn parse_gltf(bytes: &[u8], read: &mut Read) -> Result<ModelData, String> {
    let (json, chunk) = match bytes.strip_prefix(b"glTF") {
        Some(rest) => split_glb(bytes.len(), rest)?,
        None => (bytes, None),
    };
    if json.len() > MAX_JSON {
        return Err(format!("glTF text of more than {} MiB", MAX_JSON >> 20));
    }
    let text = std::str::from_utf8(json).map_err(|e| format!("glTF UTF-8 error: {e}"))?;
    let root = parse_json(text).map_err(|e| format!("glTF: {e}"))?;
    let version = root.get("asset").and_then(|a| a.get("version")?.as_str());
    if !version.is_some_and(|v| v.starts_with("2.")) {
        return Err("only glTF 2.0 is supported".into());
    }
    let required = list(&root, "extensionsRequired")?;
    if let Some(name) = required.first() {
        let name = name.as_str().unwrap_or("?");
        return Err(format!("glTF extension `{name}` is not supported"));
    }
    let mut gltf = Gltf {
        buffers: Vec::new(),
        root,
    };
    gltf.read_buffers(chunk, read)?;
    let mut model = ModelData::default();
    let meshes = gltf.read_meshes(&mut model)?;
    gltf.read_materials(&mut model, read)?;
    gltf.read_nodes(&mut model, &meshes)?;
    gltf.read_skins(&mut model)?;
    gltf.read_animations(&mut model)?;
    check_whole(&model)?;
    Ok(model)
}

/// Text and binary part of a `.glb` whose first four bytes are gone.
fn split_glb(size: usize, rest: &[u8]) -> Result<(&[u8], Option<&[u8]>), String> {
    let number = |data: &[u8], at: usize| {
        let bytes = data.get(at..at + 4)?;
        Some(u32::from_le_bytes([0, 1, 2, 3].map(|i| bytes[i])) as usize)
    };
    let truncated = "truncated GLB";
    if number(rest, 0) != Some(2) {
        return Err("only GLB 2 is supported".into());
    }
    let total = number(rest, 4).filter(|&n| (12..=size).contains(&n));
    let mut rest = &rest[8..total.ok_or(truncated)? - 4];
    let (mut json, mut binary) = (None, None);
    while !rest.is_empty() {
        let len = number(rest, 0).ok_or(truncated)?;
        let kind = rest.get(4..8).ok_or(truncated)?;
        let end = len.checked_add(8).filter(|&end| end <= rest.len());
        let end = end.ok_or(truncated)?;
        let data = &rest[8..end];
        match kind {
            b"JSON" if json.is_none() => json = Some(data),
            b"BIN\0" if json.is_some() && binary.is_none() => binary = Some(data),
            _ if json.is_none() => return Err("GLB does not start with its text".into()),
            _ => {}
        }
        rest = &rest[end..];
    }
    Ok((json.ok_or("GLB without text")?, binary))
}

fn list<'a>(value: &'a JsonValue, key: &str) -> Result<&'a [JsonValue], String> {
    match value.get(key) {
        None => Ok(&[]),
        Some(v) => v.as_array().ok_or_else(|| format!("`{key}` is no list")),
    }
}

/// A whole number that is not negative.
fn whole(value: &JsonValue) -> Option<usize> {
    let n = value.as_f64()?;
    (n >= 0.0 && n <= u32::MAX as f64 && n.fract() == 0.0).then_some(n as usize)
}

fn index(value: &JsonValue, key: &str) -> Result<Option<usize>, String> {
    let number = value.get(key).map(|v| whole(v).ok_or(v));
    let number = number.transpose();
    number.map_err(|_| format!("`{key}` is no whole number"))
}

/// Like `index`, for something that has to be there.
fn required(value: &JsonValue, key: &str) -> Result<usize, String> {
    index(value, key)?.ok_or_else(|| format!("`{key}` is missing"))
}

fn numbers<const N: usize>(value: &JsonValue, key: &str) -> Result<Option<[f32; N]>, String> {
    let Some(value) = value.get(key) else {
        return Ok(None);
    };
    let wrong = || format!("`{key}` has to be {N} numbers");
    let items = value
        .as_array()
        .filter(|a| a.len() == N)
        .ok_or_else(wrong)?;
    let mut out = [0.0; N];
    for (out, item) in out.iter_mut().zip(items) {
        *out = item.as_f64().ok_or_else(wrong)? as f32;
    }
    if !out.iter().all(|v| v.is_finite()) {
        return Err(wrong());
    }
    Ok(Some(out))
}

/// A number between 0 and 1.
fn share(value: &JsonValue, key: &str, missing: f32) -> Result<f32, String> {
    let Some(value) = value.get(key) else {
        return Ok(missing);
    };
    let share = value.as_f64().filter(|v| (0.0..=1.0).contains(v));
    let share = share.ok_or_else(|| format!("`{key}` has to be from 0 to 1"))?;
    Ok(share as f32)
}

fn name(value: &JsonValue) -> String {
    let name = value.get("name").and_then(JsonValue::as_str);
    name.unwrap_or_default().to_string()
}

struct Gltf {
    root: JsonValue,
    buffers: Vec<Vec<u8>>,
}

/// Numbers of a buffer that belong together.
struct Accessor<'a> {
    data: &'a [u8],
    stride: usize,
    count: usize,
    kind: usize,
    width: usize,
}

impl Accessor<'_> {
    fn bytes<const N: usize>(&self, i: usize, k: usize) -> [u8; N] {
        let at = i * self.stride + k * N;
        std::array::from_fn(|b| self.data[at + b])
    }

    /// Number `k` of element `i`. Whole numbers stand for shares.
    fn float(&self, i: usize, k: usize) -> f32 {
        match self.kind {
            5120 => (i8::from_le_bytes(self.bytes(i, k)) as f32 / 127.0).max(-1.0),
            5122 => (i16::from_le_bytes(self.bytes(i, k)) as f32 / 32767.0).max(-1.0),
            BYTE => self.integer(i, k) as f32 / 255.0,
            SHORT => self.integer(i, k) as f32 / 65535.0,
            _ => f32::from_le_bytes(self.bytes(i, k)),
        }
    }

    fn integer(&self, i: usize, k: usize) -> u32 {
        match self.kind {
            BYTE => self.bytes::<1>(i, k)[0] as u32,
            SHORT => u16::from_le_bytes(self.bytes(i, k)) as u32,
            _ => u32::from_le_bytes(self.bytes(i, k)),
        }
    }

    /// All elements, with `missing` for the numbers that they do not have.
    fn floats<const N: usize>(&self, missing: f32) -> Result<Vec<[f32; N]>, String> {
        let number = |i, k| {
            if k < self.width {
                self.float(i, k)
            } else {
                missing
            }
        };
        let element = |i| std::array::from_fn(|k| number(i, k));
        let all: Vec<[f32; N]> = (0..self.count).map(element).collect();
        if !all.iter().flatten().all(|v| v.is_finite()) {
            return Err("a number is not finite".into());
        }
        Ok(all)
    }
}

const FLOAT: usize = 5126;
const BYTE: usize = 5121;
const SHORT: usize = 5123;
const INT: usize = 5125;

impl Gltf {
    fn item(&self, kind: &str, i: usize) -> Result<&JsonValue, String> {
        let item = list(&self.root, kind)?.get(i);
        item.ok_or_else(|| format!("no {i} in `{kind}`"))
    }

    fn read_buffers(&mut self, chunk: Option<&[u8]>, read: &mut Read) -> Result<(), String> {
        let buffers = list(&self.root, "buffers")?;
        if buffers.len() > MAX_BUFFERS {
            return Err(format!("more than {MAX_BUFFERS} buffers"));
        }
        let mut all = Vec::new();
        for (i, buffer) in buffers.iter().enumerate() {
            let size = required(buffer, "byteLength")?;
            let mut data = match (buffer.get("uri").and_then(JsonValue::as_str), chunk) {
                (Some(uri), _) => load(uri, read)?,
                (None, Some(chunk)) if i == 0 => chunk.to_vec(),
                _ => return Err(format!("buffer {i} has no data")),
            };
            if data.len() < size {
                return Err(format!("buffer {i} has less than {size} bytes"));
            }
            data.truncate(size);
            all.push(data);
        }
        self.buffers = all;
        Ok(())
    }

    fn view(&self, i: usize) -> Result<(&[u8], Option<usize>), String> {
        let view = self.item("bufferViews", i)?;
        let buffer = self.buffers.get(required(view, "buffer")?);
        let start = index(view, "byteOffset")?.unwrap_or(0);
        let end = start + required(view, "byteLength")?;
        let data = buffer.and_then(|b| b.get(start..end));
        let data = data.ok_or_else(|| format!("buffer view {i} is out of range"))?;
        Ok((data, index(view, "byteStride")?))
    }

    /// Checks everything about the numbers, so that they can be read without a question.
    fn accessor(&self, i: usize, kinds: &[usize], widths: &[&str]) -> Result<Accessor<'_>, String> {
        let accessor = self.item("accessors", i)?;
        if accessor.get("sparse").is_some() {
            return Err(format!("accessor {i} is sparse, which is not supported"));
        }
        let view = index(accessor, "bufferView")?;
        let view = view.ok_or_else(|| format!("accessor {i} has no buffer view"))?;
        let (data, stride) = self.view(view)?;
        let kind = required(accessor, "componentType")?;
        let shape = accessor.get("type").and_then(JsonValue::as_str);
        let shape = shape.unwrap_or_default();
        if !kinds.contains(&kind) || !widths.contains(&shape) {
            return Err(format!("accessor {i} cannot be {kind} {shape} here"));
        }
        let width = match shape {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => 16,
        };
        let size = width
            * match kind {
                5120 | BYTE => 1,
                5122 | SHORT => 2,
                _ => 4,
            };
        let stride = stride.unwrap_or(size);
        let count = required(accessor, "count")?;
        let start = index(accessor, "byteOffset")?.unwrap_or(0);
        // All of these have at most 32 bits.
        let end = start + stride * count.max(1) - stride + size;
        if count == 0 || !(size..=252.max(size)).contains(&stride) || end > data.len() {
            return Err(format!("accessor {i} is empty or out of range"));
        }
        Ok(Accessor {
            data: &data[start..end],
            stride,
            count,
            kind,
            width,
        })
    }

    /// Fills the parts of the model and returns which of them belong to each mesh.
    fn read_meshes(&self, model: &mut ModelData) -> Result<Vec<Range<usize>>, String> {
        let materials = list(&self.root, "materials")?.len();
        let (mut vertices, mut indices) = (0, 0);
        let mut ranges = Vec::new();
        let mut has_targets = false;
        for (i, mesh) in list(&self.root, "meshes")?.iter().enumerate() {
            let start = model.parts.len();
            for primitive in list(mesh, "primitives")? {
                let mut part = self
                    .read_primitive(primitive, (vertices, indices))
                    .map_err(|e| format!("mesh {i}: {e}"))?;
                vertices += part.mesh.positions.len();
                indices += part.mesh.indices.len();
                has_targets |= !list(primitive, "targets")?.is_empty();
                part.material = part.material.min(materials);
                model.parts.push(part);
            }
            if model.parts.len() == start {
                return Err(format!("mesh {i} is empty"));
            }
            ranges.push(start..model.parts.len());
        }
        if has_targets {
            model.notes.push("morph targets are not shown".into());
        }
        Ok(ranges)
    }

    /// `used` are the vertices and indices of the file so far.
    fn read_primitive(&self, from: &JsonValue, used: (usize, usize)) -> Result<ModelPart, String> {
        if index(from, "mode")?.unwrap_or(4) != 4 {
            return Err("only triangles are supported".into());
        }
        let attributes = from.get("attributes").ok_or("no attributes")?;
        let attribute = |key: &str, kinds: &[usize], widths: &[&str]| {
            let i = index(attributes, key)?;
            let accessor = i.map(|i| self.accessor(i, kinds, widths));
            accessor.transpose().map_err(|e| format!("{key}: {e}"))
        };
        let positions = attribute("POSITION", &[FLOAT], &["VEC3"])?;
        let positions = positions.ok_or("no positions")?;
        let count = positions.count;
        let corners = index(from, "indices")?;
        let corners = corners.map(|i| self.accessor(i, &[BYTE, SHORT, INT], &["SCALAR"]));
        let corners = corners.transpose()?;
        let corner_count = corners.as_ref().map_or(count, |c| c.count);
        check_counts(used.0 + count, used.1 + corner_count)?;
        if corner_count % 3 != 0 {
            return Err("the last triangle is not complete".into());
        }
        let same = |other: &Option<Accessor>| other.as_ref().is_none_or(|o| o.count == count);
        let shares = [FLOAT, BYTE, SHORT];
        let normals = attribute("NORMAL", &[FLOAT], &["VEC3"])?;
        let uvs = attribute("TEXCOORD_0", &shares, &["VEC2"])?;
        let colors = attribute("COLOR_0", &shares, &["VEC3", "VEC4"])?;
        let joints = attribute("JOINTS_0", &[BYTE, SHORT], &["VEC4"])?;
        let weights = attribute("WEIGHTS_0", &shares, &["VEC4"])?;
        if ![&normals, &uvs, &colors, &joints, &weights]
            .into_iter()
            .all(same)
        {
            return Err("attributes of different length".into());
        }
        if joints.is_some() != weights.is_some() {
            return Err("joints without weights".into());
        }
        let mut mesh = MeshData {
            positions: positions.floats(0.0)?,
            indices: match corners {
                Some(corners) => (0..corners.count).map(|i| corners.integer(i, 0)).collect(),
                None => (0..count as u32).collect(),
            },
            ..MeshData::default()
        };
        if mesh.indices.iter().any(|&i| i as usize >= count) {
            return Err("an index is out of range".into());
        }
        if let Some(normals) = normals {
            mesh.normals = normals.floats(0.0)?;
        }
        if let Some(uvs) = uvs {
            mesh.uvs = uvs.floats(0.0)?;
        }
        if let Some(colors) = colors {
            mesh.colors = colors.floats(1.0)?;
            for value in mesh.colors.iter_mut().flatten() {
                *value = value.clamp(0.0, 1.0);
            }
        }
        if let (Some(joints), Some(weights)) = (joints, weights) {
            let element = |i| std::array::from_fn(|k| joints.integer(i, k) as u16);
            mesh.joints = (0..count).map(element).collect();
            mesh.weights = weights.floats(0.0)?;
            for shares in &mut mesh.weights {
                let sum: f32 = shares.iter().sum();
                if shares.iter().any(|w| *w < 0.0) || sum <= 0.0 || !sum.is_finite() {
                    return Err("a vertex without weight".into());
                }
                *shares = shares.map(|w| w / sum);
            }
        }
        Ok(ModelPart {
            mesh,
            material: match index(from, "material")? {
                Some(i) => self.item("materials", i).map(|_| i)?,
                None => usize::MAX,
            },
        })
    }

    fn read_materials(&self, model: &mut ModelData, read: &mut Read) -> Result<(), String> {
        let materials = list(&self.root, "materials")?;
        // Pictures that nothing uses are not looked at.
        let mut used = vec![false; materials.len() + 1];
        for part in &model.parts {
            used[part.material] = true;
        }
        let mut images = HashMap::new();
        for (i, from) in materials.iter().enumerate() {
            let mut material = self.read_material(from, i)?;
            if let Some(source) = material.image.take()
                && used[i]
            {
                let mut parts = model.parts.iter().filter(|p| p.material == i);
                if parts.any(|p| p.mesh.uvs.is_empty()) {
                    return Err(format!("`{}` has a texture but no UVs", material.key));
                }
                if !images.contains_key(&source) {
                    if images.len() == MAX_IMAGES {
                        return Err(format!("more than {MAX_IMAGES} images"));
                    }
                    let unpacked: usize = model.images.iter().map(|i| i.rgba.len()).sum();
                    let image = self.read_image(source, MAX_IMAGE_BYTES - unpacked, read);
                    let image = image.map_err(|e| format!("image {source}: {e}"))?;
                    images.insert(source, model.images.len());
                    model.images.push(image);
                }
                material.image = Some(images[&source]);
            }
            model.materials.push(material);
        }
        if used[materials.len()] {
            model.materials.push(Material::default());
        }
        Ok(())
    }

    /// The image is the number in the file here.
    fn read_material(&self, from: &JsonValue, i: usize) -> Result<Material, String> {
        let empty = JsonValue::Null;
        let surface = from.get("pbrMetallicRoughness").unwrap_or(&empty);
        let color = numbers::<4>(surface, "baseColorFactor")?.unwrap_or([1.0; 4]);
        let emissive = numbers::<3>(from, "emissiveFactor")?.unwrap_or([0.0; 3]);
        if !color
            .iter()
            .chain(&emissive)
            .all(|v| (0.0..=1.0).contains(v))
        {
            return Err(format!("material {i}: a factor has to be from 0 to 1"));
        }
        let cutoff = match from.get("alphaMode").and_then(JsonValue::as_str) {
            None | Some("OPAQUE") => None,
            Some("MASK") => Some(share(from, "alphaCutoff", 0.5)?),
            Some("BLEND") => Some(0.0),
            Some(mode) => return Err(format!("unknown alpha mode `{mode}`")),
        };
        let mut material = Material {
            key: material_key(&name(from), i),
            color,
            surface: Some([
                share(surface, "metallicFactor", 1.0)?,
                share(surface, "roughnessFactor", 1.0)?,
            ]),
            emissive,
            double_sided: from.get("doubleSided").and_then(JsonValue::as_bool) == Some(true),
            cutoff,
            ..Material::default()
        };
        if let Some(texture) = surface.get("baseColorTexture") {
            if index(texture, "texCoord")?.unwrap_or(0) != 0 {
                return Err(format!("material {i} needs a second set of UVs"));
            }
            let texture = self.item("textures", required(texture, "index")?)?;
            material.image = Some(required(texture, "source")?);
            if let Some(sampler) = index(texture, "sampler")? {
                material.sampler = read_sampler(self.item("samplers", sampler)?)?;
            }
        }
        Ok(material)
    }

    fn read_image(&self, i: usize, budget: usize, read: &mut Read) -> Result<ImageData, String> {
        let image = self.item("images", i)?;
        if let Some(uri) = image.get("uri").and_then(JsonValue::as_str) {
            return decode_within(&load(uri, read)?, MAX_SIDE, budget);
        }
        let (data, _) = self.view(required(image, "bufferView")?)?;
        decode_within(data, MAX_SIDE, budget)
    }

    fn read_nodes(&self, model: &mut ModelData, meshes: &[Range<usize>]) -> Result<(), String> {
        let nodes = list(&self.root, "nodes")?;
        if nodes.len() > MAX_NODES {
            return Err(format!("more than {MAX_NODES} nodes"));
        }
        for (i, from) in nodes.iter().enumerate() {
            let (translation, rotation, scale) =
                read_place(from).map_err(|e| format!("node {i}: {e}"))?;
            let mesh = index(from, "mesh")?;
            let mesh = mesh.map(|m| meshes.get(m).ok_or(m)).transpose();
            let parts = mesh.map_err(|m| format!("node {i}: no mesh {m}"))?;
            model.nodes.push(ModelNode {
                name: name(from),
                parent: None,
                translation,
                rotation,
                scale,
                parts: parts.cloned().unwrap_or(0..0),
                skin: index(from, "skin")?,
            });
        }
        for (i, from) in nodes.iter().enumerate() {
            for child in list(from, "children")? {
                let child = whole(child).and_then(|c| model.nodes.get_mut(c));
                let child = child.ok_or_else(|| format!("node {i}: unknown child"))?;
                if child.parent.replace(i).is_some() {
                    return Err(format!("`{}` has two parents", child.name));
                }
            }
        }
        // Whoever is still under something after that many steps goes round in a circle.
        let mut above: Vec<_> = model.nodes.iter().map(|n| n.parent).collect();
        for _ in 0..nodes.len().next_power_of_two().ilog2() + 1 {
            above = above.iter().map(|a| a.and_then(|a| above[a])).collect();
        }
        if above.iter().any(Option::is_some) {
            return Err("the nodes form a circle".into());
        }
        Ok(())
    }

    fn read_skins(&self, model: &mut ModelData) -> Result<(), String> {
        for (i, from) in list(&self.root, "skins")?.iter().enumerate() {
            let joints: Option<Vec<_>> = list(from, "joints")?.iter().map(whole).collect();
            let joints = joints.ok_or_else(|| format!("skin {i}: unknown joint"))?;
            if joints.is_empty() || joints.len() > MAX_JOINTS {
                return Err(format!("skin {i} needs 1 to {MAX_JOINTS} joints"));
            }
            let mut seen = vec![false; model.nodes.len()];
            for &joint in &joints {
                if seen.get(joint) != Some(&false) {
                    return Err(format!("skin {i}: joint {joint} is unknown or there twice"));
                }
                seen[joint] = true;
            }
            let inverse_binds = match index(from, "inverseBindMatrices")? {
                None => vec![Mat4::IDENTITY; joints.len()],
                Some(at) => {
                    let binds = self.accessor(at, &[FLOAT], &["MAT4"])?;
                    if binds.count != joints.len() {
                        return Err(format!("skin {i}: not one matrix per joint"));
                    }
                    let matrix = |m: [f32; 16]| Mat4 {
                        cols: std::array::from_fn(|c| std::array::from_fn(|r| m[c * 4 + r])),
                    };
                    binds.floats(0.0)?.into_iter().map(matrix).collect()
                }
            };
            model.skins.push(Skin {
                joints,
                inverse_binds,
            });
        }
        for (i, node) in model.nodes.iter().enumerate() {
            let Some(skin) = node.skin else { continue };
            let skin = model.skins.get(skin);
            let skin = skin.ok_or_else(|| format!("node {i}: no skin {skin:?}"))?;
            let parts = &model.parts[node.parts.clone()];
            let mut joints = parts.iter().flat_map(|p| p.mesh.joints.iter().flatten());
            if joints.any(|&j| j as usize >= skin.joints.len()) {
                return Err(format!("node {i}: a vertex has an unknown joint"));
            }
        }
        if !model.skins.is_empty() {
            model.notes.push("the skeleton does not move".into());
        }
        Ok(())
    }

    fn read_animations(&self, model: &mut ModelData) -> Result<(), String> {
        let mut left = MAX_KEYS;
        for (i, from) in list(&self.root, "animations")?.iter().enumerate() {
            let animation = self.read_animation(from, model.nodes.len(), &mut left);
            let animation = animation.map_err(|e| format!("animation {i}: {e}"))?;
            model.animations.push(animation);
        }
        if !model.animations.is_empty() {
            model.notes.push("animations are not played".into());
        }
        Ok(())
    }

    /// `left` is the number of values that the rest of the file may have.
    fn read_animation(
        &self,
        from: &JsonValue,
        nodes: usize,
        left: &mut usize,
    ) -> Result<Animation, String> {
        let samplers = list(from, "samplers")?;
        let (mut channels, mut seen) = (Vec::new(), Vec::new());
        for channel in list(from, "channels")? {
            let target = channel.get("target").ok_or("a channel without target")?;
            let (property, width) = match target.get("path").and_then(JsonValue::as_str) {
                Some("translation") => (Property::Translation, "VEC3"),
                Some("rotation") => (Property::Rotation, "VEC4"),
                Some("scale") => (Property::Scale, "VEC3"),
                Some("weights") => continue,
                _ => return Err("a channel of an unknown property".into()),
            };
            // Without a node it is meant for an extension.
            let Some(node) = index(target, "node")? else {
                continue;
            };
            if node >= nodes {
                return Err(format!("no node {node}"));
            }
            seen.push((node, property));
            let sampler = samplers.get(required(channel, "sampler")?);
            let sampler = sampler.ok_or("a channel without sampler")?;
            let (interpolation, each) =
                match sampler.get("interpolation").and_then(JsonValue::as_str) {
                    None | Some("LINEAR") => (Interpolation::Linear, 1),
                    Some("STEP") => (Interpolation::Step, 1),
                    Some("CUBICSPLINE") => (Interpolation::Cubic, 3),
                    Some(other) => return Err(format!("unknown interpolation `{other}`")),
                };
            let times = self.accessor(required(sampler, "input")?, &[FLOAT], &["SCALAR"])?;
            let kinds: &[usize] = match property {
                Property::Rotation => &[FLOAT, 5120, BYTE, 5122, SHORT],
                _ => &[FLOAT],
            };
            let values = self.accessor(required(sampler, "output")?, kinds, &[width])?;
            if values.count != times.count * each {
                return Err("not one value per key".into());
            }
            *left = left.checked_sub(values.count).ok_or("too many keys")?;
            let times: Vec<_> = times.floats::<1>(0.0)?.into_iter().map(|t| t[0]).collect();
            if times[0] < 0.0 || times.windows(2).any(|t| t[0] >= t[1]) {
                return Err("the times do not grow".into());
            }
            channels.push(Channel {
                node,
                property,
                interpolation,
                times,
                values: values.floats(0.0)?,
            });
        }
        seen.sort_unstable();
        if seen.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err("two channels for one property".into());
        }
        let last = |c: &Channel| c.times.last().copied().unwrap_or(0.0);
        let name = name(from);
        Ok(Animation {
            name: if name.is_empty() {
                "animation".into()
            } else {
                name
            },
            duration: channels.iter().map(last).fold(0.0, f32::max),
            channels,
        })
    }
}

/// Nodes may share meshes, so that a small file can become a large model.
fn check_whole(model: &ModelData) -> Result<(), String> {
    const MAX_SIZE: f32 = 1e30;
    let farthest = |part: &ModelPart| {
        let numbers = part.mesh.positions.iter().flatten();
        numbers.fold(1.0f32, |far, v| far.max(v.abs()))
    };
    let farthest: Vec<_> = model.parts.iter().map(farthest).collect();
    let (mut vertices, mut indices) = (0, 0);
    for (node, place) in model.nodes.iter().zip(model.world()) {
        let size: f32 = place.cols.iter().flatten().map(|v| v.abs()).sum();
        for i in node.parts.clone() {
            // A sum without a value is not within the limit either.
            if (size * farthest[i]).partial_cmp(&MAX_SIZE) != Some(std::cmp::Ordering::Less) {
                return Err(format!("`{}` is too large or too far away", node.name));
            }
            let part = &model.parts[i];
            vertices += part.mesh.positions.len();
            indices += part.mesh.indices.len();
        }
    }
    if indices == 0 && model.animations.is_empty() {
        return Err("glTF shows no triangles".into());
    }
    check_counts(vertices, indices).map_err(|e| format!("all nodes together: {e}"))
}

fn read_place(from: &JsonValue) -> Result<(Vec3, Quat, Vec3), String> {
    if let Some(m) = numbers::<16>(from, "matrix")? {
        let cols = std::array::from_fn(|c| std::array::from_fn(|r| m[c * 4 + r]));
        let place = decompose(&Mat4 { cols });
        return place.ok_or_else(|| "the matrix is more than a place, turn and scale".into());
    }
    let translation = numbers::<3>(from, "translation")?.unwrap_or_default();
    let scale = numbers::<3>(from, "scale")?.unwrap_or([1.0; 3]);
    let [x, y, z, w] = numbers::<4>(from, "rotation")?.unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let rotation = Quat::new(x, y, z, w);
    if (rotation.length() - 1.0).abs() > 0.01 {
        return Err("the rotation has the wrong length".into());
    }
    Ok((translation.into(), rotation.normalize(), scale.into()))
}

fn read_sampler(from: &JsonValue) -> Result<Sampler, String> {
    let wrap = |key| match index(from, key)? {
        None | Some(10497) => Ok(Wrap::Repeat),
        Some(33071) => Ok(Wrap::Clamp),
        Some(33648) => Ok(Wrap::Mirror),
        Some(n) => Err(format!("unknown `{key}` {n}")),
    };
    let (linear_min, mips, linear_mip) = match index(from, "minFilter")? {
        None | Some(9987) => (true, true, true),
        Some(9728) => (false, false, false),
        Some(9729) => (true, false, false),
        Some(9984) => (false, true, false),
        Some(9985) => (true, true, false),
        Some(9986) => (false, true, true),
        Some(n) => return Err(format!("unknown `minFilter` {n}")),
    };
    let linear_mag = match index(from, "magFilter")? {
        None | Some(9729) => true,
        Some(9728) => false,
        Some(n) => return Err(format!("unknown `magFilter` {n}")),
    };
    Ok(Sampler {
        wrap: [wrap("wrapS")?, wrap("wrapT")?],
        linear_mag,
        linear_min,
        linear_mip,
        mips,
        anisotropy: 1,
    })
}

/// Name of a material in import settings, or its number if the name is of no use there.
fn material_key(name: &str, i: usize) -> String {
    let words: Vec<_> = name.split_whitespace().collect();
    let key = words.join(" ");
    if is_material_key(&key) && !key.starts_with("material#") {
        key
    } else {
        format!("material#{i}")
    }
}

/// Spaces only stand alone between words, as `material_key` leaves them.
pub(crate) fn is_material_key(key: &str) -> bool {
    let fits = |c: char| c.is_ascii_alphanumeric() || "_-.#".contains(c);
    let is_word = |word: &str| !word.is_empty() && word.chars().all(fits);
    key.len() <= 64 && key.split(' ').all(is_word)
}

/// Data of a URI, which is either in the URI itself or in a file.
fn load(uri: &str, read: &mut Read) -> Result<Vec<u8>, String> {
    let Some(data) = uri.strip_prefix("data:") else {
        return read(uri);
    };
    let encoded = data
        .split_once(";base64,")
        .ok_or("only base64 data URIs")?
        .1;
    decode_base64(encoded).ok_or_else(|| "damaged base64 data".into())
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    for group in text.chunks(4) {
        let mut bits = 0u32;
        for &c in group {
            let value = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            bits = bits << 6 | value as u32;
        }
        let bytes = (bits << (6 * (4 - group.len()))).to_be_bytes();
        out.extend_from_slice(&bytes[1..group.len()]);
        if group.len() == 1 {
            return None;
        }
    }
    Some(out)
}

/// Name of the file that a model means by a relative URI. It stays inside the assets.
pub fn resolve_uri(model: &str, uri: &str) -> Result<String, String> {
    let refused = || format!("`{uri}` is not a file next to the model");
    let mut bytes = Vec::with_capacity(uri.len());
    let mut rest = uri.as_bytes();
    while let Some((&c, after)) = rest.split_first() {
        rest = after;
        if c != b'%' {
            bytes.push(c);
            continue;
        }
        let digits = rest
            .get(..2)
            .filter(|d| d.iter().all(u8::is_ascii_hexdigit));
        let digits = std::str::from_utf8(digits.ok_or_else(refused)?).map_err(|_| refused())?;
        bytes.push(u8::from_str_radix(digits, 16).map_err(|_| refused())?);
        rest = &rest[2..];
    }
    let path = String::from_utf8(bytes).map_err(|_| refused())?;
    // A colon is a scheme or a drive.
    if path.is_empty() || path.starts_with('/') || path.contains([':', '\\', '\0', '?', '#']) {
        return Err(refused());
    }
    let mut parts: Vec<&str> = model.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop().ok_or_else(refused)?;
            }
            _ => parts.push(part),
        }
    }
    if parts.is_empty() {
        return Err(refused());
    }
    Ok(parts.join("/"))
}

#[cfg(test)]
#[path = "gltf_tests.rs"]
mod tests;
