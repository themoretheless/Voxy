//! Shared project glTF decoding for filesystem and package resource providers.
use glam::{Mat4, Vec3};
use voxy_render::{
    ImageAsset, ImageLimits, SceneMesh, SceneVertex, TextureFilter, TextureSampling, TextureWrap,
};
use voxy_scene::Transform;

#[derive(Clone, Debug)]
pub struct ImportedNode {
    pub name: String,
    pub parent: Option<usize>,
    pub local: Transform,
    pub mesh: Option<SceneMesh>,
    pub image: Option<usize>,
    pub sampling: TextureSampling,
    pub use_mips: bool,
    pub geometry_key: Option<(usize, usize)>,
    /// Stable material key from the glTF material name or `material#<index>` fallback.
    pub material: String,
}
/// A static model or the source data required by the animated importer.
#[derive(Debug)]
pub enum ImportedGltf {
    Static {
        mesh: SceneMesh,
        nodes: Vec<ImportedNode>,
        images: Vec<ImageAsset>,
    },
    Animated {
        buffers: Vec<Vec<u8>>,
        images: Vec<ImageAsset>,
    },
}

/// Rejection reason for [`select_static_part`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StaticPartError {
    OutOfRange,
}

impl StaticPartError {
    /// Human-readable message including the requested node index.
    #[must_use]
    pub fn message(self, part: u32) -> String {
        match self {
            Self::OutOfRange => format!("invalid imported model part {part}"),
        }
    }
}

/// Resolved `editor.model-part.v1` selection.
#[derive(Clone, Copy, Debug)]
pub enum StaticPart<'a> {
    /// A mesh-bearing imported node rendered as one base-geometry part.
    Mesh(&'a ImportedNode),
    /// An in-range non-mesh node (hierarchy container or helper node): it
    /// draws nothing, matching editor expanded hierarchies.
    Empty,
}

/// Resolves an `editor.model-part.v1` node index against imported static glTF
/// nodes. Mesh-bearing nodes select one base-geometry part; any other in-range
/// node draws nothing. Out-of-range indices reject.
/// # Errors
/// Returns [`StaticPartError::OutOfRange`].
pub fn select_static_part(
    nodes: &[ImportedNode],
    part: u32,
) -> Result<StaticPart<'_>, StaticPartError> {
    let node = nodes
        .get(part as usize)
        .ok_or(StaticPartError::OutOfRange)?;
    if node.mesh.is_some() {
        return Ok(StaticPart::Mesh(node));
    }
    Ok(StaticPart::Empty)
}

/// Decodes a project model with a caller-owned, bounded external URI reader.
///
/// # Errors
/// Rejects malformed glTF, unsupported features, and inputs exceeding import budgets.
pub fn import_project_gltf<E>(
    bytes: &[u8],
    read_uri: impl FnMut(&str) -> Result<Vec<u8>, E>,
) -> Result<ImportedGltf, E>
where
    E: From<&'static str>
        + From<gltf::Error>
        + From<crate::ModelError>
        + From<voxy_render::SceneError>
        + From<voxy_render::ImageAssetError>
        + From<std::num::TryFromIntError>,
{
    let gltf = gltf::Gltf::from_slice(bytes)?;
    import_document(bytes.len(), &gltf, read_uri)
}

/// Admit rigged, animated and morph-only project files into fixed-step playback.
/// Static geometry stays with the renderer and needs no headless texture reads.
///
/// # Errors
/// Rejects malformed documents and invalid animated resources.
pub fn import_playback_gltf<E>(
    bytes: &[u8],
    read_uri: impl FnMut(&str) -> Result<Vec<u8>, E>,
) -> Result<Option<ImportedGltf>, E>
where
    E: From<&'static str>
        + From<gltf::Error>
        + From<crate::ModelError>
        + From<voxy_render::SceneError>
        + From<voxy_render::ImageAssetError>
        + From<std::num::TryFromIntError>,
{
    let gltf = gltf::Gltf::from_slice(bytes)?;
    uses_playback(&gltf)
        .then(|| import_document(bytes.len(), &gltf, read_uri))
        .transpose()
}

fn uses_playback(gltf: &gltf::Gltf) -> bool {
    gltf.animations().next().is_some()
        || gltf.skins().next().is_some()
        || gltf.meshes().any(|mesh| {
            mesh.primitives()
                .any(|p| p.morph_targets().next().is_some())
        })
}

#[expect(
    clippy::too_many_lines,
    reason = "one validated import for static and animated resources"
)]
fn import_document<E>(
    source_bytes: usize,
    gltf: &gltf::Gltf,
    mut read_uri: impl FnMut(&str) -> Result<Vec<u8>, E>,
) -> Result<ImportedGltf, E>
where
    E: From<&'static str>
        + From<gltf::Error>
        + From<crate::ModelError>
        + From<voxy_render::SceneError>
        + From<voxy_render::ImageAssetError>
        + From<std::num::TryFromIntError>,
{
    if gltf.extensions_required().next().is_some() {
        return Err("required glTF extensions unsupported".into());
    }
    if gltf.nodes().count() > 128 || gltf.buffers().count() > 16 || gltf.images().count() > 16 {
        return Err("glTF object budget exceeded".into());
    }
    let mut buffers = Vec::new();
    for buffer in gltf.buffers() {
        let data = match buffer.source() {
            gltf::buffer::Source::Bin => gltf.blob.clone().ok_or("GLB missing BIN chunk")?,
            gltf::buffer::Source::Uri(uri) => read_uri(uri)?,
        };
        if data.len() < buffer.length() {
            return Err("truncated glTF buffer".into());
        }
        buffers.push(data);
    }
    // Reader utilities assume valid accessor ranges; check every view/accessor first.
    for view in gltf.views() {
        if view
            .offset()
            .checked_add(view.length())
            .is_none_or(|end| end > buffers[view.buffer().index()].len())
        {
            return Err("glTF view outside buffer".into());
        }
    }
    for accessor in gltf.accessors() {
        if accessor.sparse().is_some() {
            return Err("sparse accessors unsupported".into());
        }
        let view = accessor.view().ok_or("accessor missing view")?;
        let stride = view.stride().unwrap_or(accessor.size());
        let end = accessor
            .count()
            .checked_sub(1)
            .and_then(|n| n.checked_mul(stride))
            .and_then(|n| n.checked_add(accessor.offset()))
            .and_then(|n| n.checked_add(accessor.size()));
        if end.is_none_or(|end| end > view.length()) {
            return Err("glTF accessor outside view".into());
        }
    }
    let images = if gltf
        .buffers()
        .all(|buffer| matches!(buffer.source(), gltf::buffer::Source::Bin))
        && gltf
            .images()
            .all(|image| matches!(image.source(), gltf::image::Source::View { .. }))
    {
        crate::ModelAsset::decode_embedded_images_from(
            gltf,
            source_bytes,
            ImageLimits {
                source_bytes: 16 * 1024 * 1024,
                dimension: 2048,
                pixel_bytes: 32 * 1024 * 1024,
            },
            16,
        )?
    } else {
        let mut images = Vec::new();
        for image in gltf.images() {
            let data = match image.source() {
                gltf::image::Source::View { view, .. } => buffers[view.buffer().index()]
                    [view.offset()..view.offset() + view.length()]
                    .to_vec(),
                gltf::image::Source::Uri { uri, .. } => read_uri(uri)?,
            };
            images.push(ImageAsset::decode(
                &data,
                ImageLimits {
                    source_bytes: 16 * 1024 * 1024,
                    dimension: 2048,
                    pixel_bytes: 32 * 1024 * 1024
                        - u64::try_from(
                            images
                                .iter()
                                .map(|image: &ImageAsset| image.rgba().len())
                                .sum::<usize>(),
                        )?,
                },
            )?);
        }
        images
    };
    if images.iter().map(|image| image.rgba().len()).sum::<usize>() > 32 * 1024 * 1024 {
        return Err("decoded image budget exceeded".into());
    }
    if uses_playback(gltf) {
        return Ok(ImportedGltf::Animated { buffers, images });
    }
    let raw: Vec<_> = gltf.nodes().collect();
    let mut parents = vec![None; raw.len()];
    let mut children_list = vec![Vec::new(); raw.len()];
    let mut indegree = vec![0_usize; raw.len()];
    for node in &raw {
        let parent_idx = node.index();
        for child in node.children() {
            let child_idx = child.index();
            if parents[child_idx].replace(parent_idx).is_some() {
                return Err("glTF node has multiple parents".into());
            }
            children_list[parent_idx].push(child_idx);
            indegree[child_idx] += 1;
        }
    }
    let mut ready = std::collections::BinaryHeap::with_capacity(raw.len());
    for (index, &deg) in indegree.iter().enumerate() {
        if deg == 0 {
            ready.push(std::cmp::Reverse(index));
        }
    }
    let mut order = Vec::with_capacity(raw.len());
    while let Some(std::cmp::Reverse(index)) = ready.pop() {
        order.push(index);
        for &child in &children_list[index] {
            indegree[child] -= 1;
            if indegree[child] == 0 {
                ready.push(std::cmp::Reverse(child));
            }
        }
    }
    if order.len() != raw.len() {
        return Err("cyclic glTF hierarchy".into());
    }
    let mut remap = vec![0; raw.len()];
    for (index, &raw_index) in order.iter().enumerate() {
        remap[raw_index] = index;
    }
    let mut nodes: Vec<ImportedNode> = Vec::new();
    let mut primitive_nodes = Vec::new();
    let mut worlds: Vec<Mat4> = Vec::new();
    let mut all_vertices = Vec::new();
    let mut all_normals: Option<Vec<[f32; 3]>> = Some(Vec::new());
    let mut all_indices = Vec::new();
    for raw_index in order {
        let node = &raw[raw_index];
        let (translation, rotation, scale) = node.transform().decomposed();
        let local = Transform {
            translation: Vec3::from_array(translation),
            rotation: glam::Quat::from_array(rotation),
            scale: Vec3::from_array(scale),
        };
        let matrix =
            Mat4::from_scale_rotation_translation(local.scale, local.rotation, local.translation);
        if !matrix.is_finite()
            || !matrix.abs_diff_eq(Mat4::from_cols_array_2d(&node.transform().matrix()), 1e-4)
        {
            return Err("glTF transform must be finite TRS".into());
        }
        let parent = parents[raw_index].map(|parent| remap[parent]);
        let world = parent.map_or(matrix, |parent| worlds[parent] * matrix);
        worlds.push(world);
        let mut imported = ImportedNode {
            name: node.name().unwrap_or("glTF node").to_owned(),
            parent,
            local,
            mesh: None,
            image: None,
            sampling: TextureSampling::default(),
            use_mips: false,
            geometry_key: None,
            material: crate::DEFAULT_MATERIAL_KEY.to_owned(),
        };
        if let Some(mesh) = node.mesh() {
            let count = mesh.primitives().count();
            if count == 0 {
                return Err("empty glTF mesh".into());
            }
            if raw.len() + primitive_nodes.len() + if count > 1 { count } else { 0 } > 128 {
                return Err("glTF primitive node budget exceeded".into());
            }
            for primitive in mesh.primitives() {
                if primitive.mode() != gltf::mesh::Mode::Triangles
                    || primitive.morph_targets().next().is_some()
                {
                    return Err("triangle primitives without morphs required".into());
                }
                let mut part = imported.clone();
                part.geometry_key = Some((mesh.index(), primitive.index()));
                let material = primitive.material();
                part.material = crate::material_key(material.name(), material.index());
                let pbr = material.pbr_metallic_roughness();
                if let Some(texture) = pbr.base_color_texture() {
                    if texture.tex_coord() != 0 {
                        return Err("base color requires TEXCOORD_0".into());
                    }
                    part.image = Some(texture.texture().source().index());
                    let sampler = texture.texture().sampler();
                    let wrap = |mode| match mode {
                        gltf::texture::WrappingMode::ClampToEdge => TextureWrap::Clamp,
                        gltf::texture::WrappingMode::Repeat => TextureWrap::Repeat,
                        gltf::texture::WrappingMode::MirroredRepeat => TextureWrap::Mirror,
                    };
                    part.use_mips = !matches!(
                        sampler.min_filter(),
                        Some(gltf::texture::MinFilter::Nearest | gltf::texture::MinFilter::Linear)
                    );
                    part.sampling = TextureSampling {
                        wrap_u: wrap(sampler.wrap_s()),
                        wrap_v: wrap(sampler.wrap_t()),
                        min_filter: match sampler.min_filter() {
                            Some(
                                gltf::texture::MinFilter::Nearest
                                | gltf::texture::MinFilter::NearestMipmapNearest
                                | gltf::texture::MinFilter::NearestMipmapLinear,
                            ) => TextureFilter::Nearest,
                            _ => TextureFilter::Linear,
                        },
                        mag_filter: if sampler.mag_filter()
                            == Some(gltf::texture::MagFilter::Nearest)
                        {
                            TextureFilter::Nearest
                        } else {
                            TextureFilter::Linear
                        },
                        mipmap_filter: Some(match sampler.min_filter() {
                            Some(
                                gltf::texture::MinFilter::NearestMipmapNearest
                                | gltf::texture::MinFilter::LinearMipmapNearest,
                            ) => TextureFilter::Nearest,
                            _ => TextureFilter::Linear,
                        }),
                        anisotropy: 1,
                    };
                }
                let position_count = primitive
                    .get(&gltf::Semantic::Positions)
                    .ok_or("missing positions")?
                    .count();
                if position_count > 65_536
                    || all_vertices.len() + position_count > 65_536
                    || primitive
                        .indices()
                        .is_some_and(|accessor| accessor.count() > 196_608)
                {
                    return Err("the model is too detailed: at most 65536 points and 65536 triangles in a mesh fit".into());
                }
                let reader = primitive.reader(|buffer| Some(buffers[buffer.index()].as_slice()));
                let positions: Vec<_> = reader
                    .read_positions()
                    .ok_or("missing glTF positions")?
                    .collect();
                if positions.len() > 65_536
                    || all_vertices
                        .len()
                        .checked_add(positions.len())
                        .is_none_or(|count| count > 65_536)
                {
                    return Err("glTF vertex budget exceeded".into());
                }
                let uvs: Vec<_> = reader.read_tex_coords(0).map_or_else(
                    || vec![[0.; 2]; positions.len()],
                    |uv| uv.into_f32().collect(),
                );
                if uvs.len() != positions.len()
                    || (part.image.is_some() && reader.read_tex_coords(0).is_none())
                {
                    return Err("glTF UV count mismatch or missing texture UV".into());
                }
                let colors: Vec<_> = reader.read_colors(0).map_or_else(
                    || vec![[1.; 4]; positions.len()],
                    |colors| colors.into_rgba_f32().collect(),
                );
                if colors.len() != positions.len() {
                    return Err("glTF color count mismatch".into());
                }
                let factor = pbr.base_color_factor();
                let vertices: Vec<_> = positions
                    .into_iter()
                    .zip(uvs)
                    .zip(colors)
                    .map(|((position, uv), color)| SceneVertex {
                        position,
                        uv,
                        color: std::array::from_fn(|i| color[i] * factor[i]),
                    })
                    .collect();
                let indices: Vec<_> = reader.read_indices().map_or_else(
                    || (0..vertices.len() as u32).collect(),
                    |indices| indices.into_u32().collect(),
                );
                if all_indices
                    .len()
                    .checked_add(indices.len())
                    .is_none_or(|count| count > 196_608)
                {
                    return Err("glTF index budget exceeded".into());
                }
                let authored_normals: Option<Vec<[f32; 3]>> =
                    reader.read_normals().map(Iterator::collect);
                let mut part_mesh = SceneMesh::new(vertices.clone(), indices.clone())?;
                if let Some(normals) = authored_normals.clone() {
                    part_mesh = part_mesh.with_normals(normals)?;
                }
                part.mesh = Some(part_mesh);
                let base = all_vertices.len() as u32;
                all_vertices.extend(vertices.into_iter().map(|vertex| {
                    SceneVertex {
                        position: world
                            .transform_point3(Vec3::from_array(vertex.position))
                            .to_array(),
                        ..vertex
                    }
                }));
                if let (Some(accum), Some(normals)) = (&mut all_normals, authored_normals) {
                    let normal_matrix = glam::Mat3::from_mat4(world).inverse().transpose();
                    if normal_matrix.is_finite() {
                        accum.extend(normals.into_iter().map(|n| {
                            (normal_matrix * Vec3::from_array(n))
                                .normalize_or_zero()
                                .to_array()
                        }));
                    } else {
                        all_normals = None;
                    }
                } else {
                    all_normals = None;
                }
                all_indices.extend(indices.into_iter().map(|index| index + base));
                if count == 1 {
                    imported = part;
                } else {
                    part.parent = Some(remap[raw_index]);
                    part.local = Transform::default();
                    part.name = format!("{}/primitive-{}", imported.name, primitive.index());
                    primitive_nodes.push(part);
                }
            }
        }
        nodes.push(imported);
    }
    nodes.extend(primitive_nodes);
    let mut combined_mesh = SceneMesh::new(all_vertices, all_indices)?;
    if let Some(normals) = all_normals
        && normals.len() == combined_mesh.vertices().len()
    {
        combined_mesh = combined_mesh.with_normals(normals)?;
    }
    Ok(ImportedGltf::Static {
        mesh: combined_mesh,
        nodes,
        images,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn static_multi_material_fixture() -> (Vec<u8>, Vec<u8>) {
        let mut bytes = Vec::new();
        for value in [0f32, 0., 0., 1., 0., 0., 0., 1., 0.] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend([0u16, 1, 2].iter().flat_map(|index| index.to_le_bytes()));
        bytes.extend([0u8, 0]);
        for value in [0f32, 0., 1., 0., 0., 1.] {
            bytes.extend(value.to_le_bytes());
        }
        assert_eq!(bytes.len(), 68);
        let document = serde_json::json!({
            "asset": {"version": "2.0"},
            "buffers": [{"uri": "static.bin", "byteLength": 68}],
            "bufferViews": [
                {"buffer": 0, "byteOffset": 0, "byteLength": 36},
                {"buffer": 0, "byteOffset": 36, "byteLength": 6},
                {"buffer": 0, "byteOffset": 44, "byteLength": 24}
            ],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                 "min": [0, 0, 0], "max": [1, 1, 0]},
                {"bufferView": 1, "componentType": 5123, "count": 3, "type": "SCALAR"},
                {"bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC2"}
            ],
            "materials": [
                {"name": "  Bark  ", "pbrMetallicRoughness": {}},
                {"pbrMetallicRoughness": {}},
                {"name": "wood/bark", "pbrMetallicRoughness": {}}
            ],
            "meshes": [
                {"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 2},
                                  "indices": 1, "material": 0}]},
                {"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 2},
                                  "indices": 1, "material": 1}]},
                {"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 2},
                                  "indices": 1}]}
            ],
            "nodes": [
                {"name": "root", "children": [1, 2, 3]},
                {"name": "bark", "mesh": 0},
                {"name": "unnamed", "mesh": 1},
                {"name": "plain", "mesh": 2}
            ],
            "scenes": [{"nodes": [0]}],
            "scene": 0
        });
        (serde_json::to_vec(&document).unwrap(), bytes)
    }

    #[test]
    fn static_nodes_carry_normalized_material_keys() {
        let (json, bytes) = static_multi_material_fixture();
        let imported = import_project_gltf::<Box<dyn std::error::Error>>(&json, |uri| {
            if uri == "static.bin" {
                Ok(bytes.clone())
            } else {
                Err(format!("unexpected uri {uri}").into())
            }
        })
        .unwrap();
        let ImportedGltf::Static { nodes, images, .. } = imported else {
            panic!("static fixture must not require playback admission");
        };
        assert!(images.is_empty());
        let keys: Vec<_> = nodes
            .iter()
            .map(|node| (node.name.as_str(), node.material.as_str()))
            .collect();
        assert_eq!(
            keys,
            [
                ("root", "material#default"),
                ("bark", "Bark"),
                ("unnamed", "material#1"),
                ("plain", "material#default"),
            ]
        );
        assert!(nodes[0].mesh.is_none());
        assert_eq!(nodes[1].geometry_key, Some((0, 0)));
        assert_eq!(nodes[2].geometry_key, Some((1, 0)));
        assert_eq!(nodes[3].geometry_key, Some((2, 0)));
    }

    #[test]
    fn static_part_selection_requires_in_range_mesh_node() {
        let (json, bytes) = static_multi_material_fixture();
        let imported = import_project_gltf::<Box<dyn std::error::Error>>(&json, |uri| {
            if uri == "static.bin" {
                Ok(bytes.clone())
            } else {
                Err(format!("unexpected uri {uri}").into())
            }
        })
        .unwrap();
        let ImportedGltf::Static { nodes, .. } = imported else {
            panic!("static fixture required");
        };
        // Node 0 is the hierarchy root: an in-range non-mesh node draws nothing.
        assert!(matches!(
            select_static_part(&nodes, 0).unwrap(),
            StaticPart::Empty
        ));
        assert_eq!(
            select_static_part(&nodes, 4).unwrap_err(),
            StaticPartError::OutOfRange
        );
        let StaticPart::Mesh(bark) = select_static_part(&nodes, 1).unwrap() else {
            panic!("node 1 must be a mesh part");
        };
        assert_eq!(bark.name, "bark");
        let StaticPart::Mesh(unnamed) = select_static_part(&nodes, 2).unwrap() else {
            panic!("node 2 must be a mesh part");
        };
        assert_eq!(unnamed.name, "unnamed");
        assert_eq!(
            StaticPartError::OutOfRange.message(9),
            "invalid imported model part 9"
        );
    }
}
