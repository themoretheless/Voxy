//! Textured decal meshes and per-frame texture cache for the native player.
use crate::loader::LoadedPlayerProject;
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use voxy_assets::{AssetId, AssetSourceProvider, SourceStamp};
use voxy_gameplay::{
    Decal3D, MAX_DECAL_TEXTURE_DIMENSION, MAX_DECAL_TEXTURE_PIXEL_BYTES,
    MAX_DECAL_TEXTURE_SOURCE_BYTES, MAX_DECAL_TEXTURES, SceneDecals, TriggerDecal3D,
};
use voxy_render::{
    ImageAsset, ImageLimits, SceneGeometry, SceneMesh, SceneRenderer, SceneTexture, SceneVertex,
    TextureFilter, TextureSampling,
};

pub(super) struct DecalMeshGroup {
    pub(super) texture: Option<String>,
    pub(super) mesh: SceneMesh,
}

pub(super) struct UploadedDecal {
    pub(super) texture: Option<String>,
    pub(super) geometry: SceneGeometry,
}

fn decal_image_limits() -> ImageLimits {
    ImageLimits {
        source_bytes: MAX_DECAL_TEXTURE_SOURCE_BYTES,
        dimension: MAX_DECAL_TEXTURE_DIMENSION,
        pixel_bytes: MAX_DECAL_TEXTURE_PIXEL_BYTES,
    }
}

fn decal_texture_sampling() -> TextureSampling {
    TextureSampling {
        min_filter: TextureFilter::Linear,
        mag_filter: TextureFilter::Linear,
        mipmap_filter: Some(TextureFilter::Linear),
        ..Default::default()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum StampState {
    #[default]
    Missing,
    Present(SourceStamp),
    Unreadable,
}

fn source_stamp_state(provider: &AssetSourceProvider, id: &AssetId, limit: usize) -> StampState {
    match provider.source_stamp(id, limit) {
        Ok(Some(stamp)) => StampState::Present(stamp),
        Ok(None) => StampState::Missing,
        Err(_) => StampState::Unreadable,
    }
}

/// Uploaded RGBA8 mip-chain bytes: base level plus every mip level produced by
/// `ImageAsset::mip_chain` (matching linear mip sampling).
fn decal_mip_chain_bytes(width: u32, height: u32) -> u64 {
    let (mut width, mut height) = (u64::from(width), u64::from(height));
    let mut bytes = 0_u64;
    loop {
        bytes = bytes.saturating_add(width.saturating_mul(height).saturating_mul(4));
        if width <= 1 && height <= 1 {
            return bytes;
        }
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
}

fn finish_group(
    texture: Option<String>,
    vertices: Vec<SceneVertex>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
) -> Result<Option<DecalMeshGroup>, String> {
    if vertices.is_empty() {
        return Ok(None);
    }
    SceneMesh::new(vertices, indices)
        .and_then(|mesh| mesh.with_normals(normals))
        .map(|mesh| Some(DecalMeshGroup { texture, mesh }))
        .map_err(|error| error.to_string())
}

/// Builds far-to-near ordered decal draw groups. Adjacent quads sharing the
/// same texture key merge into one mesh; untextured quads use one white-fallback
/// group. The texture key is kept raw so missing assets can fall back at draw
/// time without changing group order.
pub(super) fn build_decal_meshes(
    graph: &voxy_scene::SceneGraph,
    decals: &SceneDecals,
    eye: Option<Vec3>,
) -> Result<Vec<DecalMeshGroup>, String> {
    let mut owners: Vec<_> = decals.owners().collect();
    if let Some(eye) = eye {
        owners.sort_by(|left, right| {
            let left = graph
                .world_matrix(*left)
                .ok()
                .map_or(0.0, |world| world.w_axis.truncate().distance_squared(eye));
            let right = graph
                .world_matrix(*right)
                .ok()
                .map_or(0.0, |world| world.w_axis.truncate().distance_squared(eye));
            right.total_cmp(&left)
        });
    }
    let mut groups = Vec::new();
    let mut current_texture: Option<Option<String>> = None;
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let flush = |groups: &mut Vec<DecalMeshGroup>,
                 current_texture: &mut Option<Option<String>>,
                 vertices: &mut Vec<SceneVertex>,
                 normals: &mut Vec<[f32; 3]>,
                 indices: &mut Vec<u32>|
     -> Result<(), String> {
        let Some(texture) = current_texture.take() else {
            return Ok(());
        };
        if let Some(group) = finish_group(
            texture,
            std::mem::take(vertices),
            std::mem::take(normals),
            std::mem::take(indices),
        )? {
            groups.push(group);
        }
        Ok(())
    };
    for owner in owners {
        let Some(decal) = graph
            .component::<Decal3D>(owner)
            .map_err(|error| error.to_string())?
        else {
            continue;
        };
        if !decal.valid() {
            return Err("invalid game.decal-3d.v1 descriptor".into());
        }
        let alpha = decals.alpha(owner);
        if alpha <= 0.0 {
            continue;
        }
        if current_texture.as_ref() != Some(&decal.texture) {
            flush(
                &mut groups,
                &mut current_texture,
                &mut vertices,
                &mut normals,
                &mut indices,
            )?;
            current_texture = Some(decal.texture.clone());
        }
        let world = graph
            .world_matrix(owner)
            .map_err(|error| error.to_string())?;
        let base = u32::try_from(vertices.len()).map_err(|_| "decal vertex capacity exceeded")?;
        let normal = world
            .transform_vector3(Vec3::Z)
            .normalize_or_zero()
            .to_array();
        for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            normals.push(normal);
            let position =
                world.transform_point3(Vec3::new(x * decal.size[0], y * decal.size[1], 0.001));
            vertices.push(SceneVertex {
                position: position.to_array(),
                uv: [x + 0.5, 0.5 - y],
                color: [
                    decal.color[0],
                    decal.color[1],
                    decal.color[2],
                    decal.color[3] * alpha,
                ],
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    flush(
        &mut groups,
        &mut current_texture,
        &mut vertices,
        &mut normals,
        &mut indices,
    )?;
    Ok(groups)
}

/// Legacy single-mesh projection used by existing native mesh tests.
#[cfg(test)]
pub(super) fn build_decal_mesh(
    graph: &voxy_scene::SceneGraph,
    decals: &SceneDecals,
    eye: Option<Vec3>,
) -> Result<Option<SceneMesh>, String> {
    let groups = build_decal_meshes(graph, decals, eye)?;
    if groups.is_empty() {
        return Ok(None);
    }
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    for group in groups {
        let mesh = group.mesh;
        let base = u32::try_from(vertices.len()).map_err(|_| "decal vertex capacity exceeded")?;
        let authored = mesh
            .authored_normals()
            .ok_or("decal mesh is missing authored normals")?;
        normals.extend_from_slice(authored);
        vertices.extend_from_slice(mesh.vertices());
        indices.extend(mesh.indices().iter().map(|index| index + base));
    }
    SceneMesh::new(vertices, indices)
        .and_then(|mesh| mesh.with_normals(normals))
        .map(Some)
        .map_err(|error| error.to_string())
}

pub(super) fn upload_decal_groups(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    groups: Vec<DecalMeshGroup>,
) -> Result<Vec<UploadedDecal>, String> {
    let mut uploaded = Vec::with_capacity(groups.len());
    for group in groups {
        let mut geometry = renderer
            .upload_mesh(device, &group.mesh)
            .map_err(|error| error.to_string())?;
        geometry.set_depth_mode(voxy_render::SceneDepthMode::Transparent);
        uploaded.push(UploadedDecal {
            texture: group.texture,
            geometry,
        });
    }
    Ok(uploaded)
}

fn decal_texture_keys(graph: &voxy_scene::SceneGraph) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for (_, decal) in graph.components::<Decal3D>() {
        if let Some(texture) = &decal.texture {
            keys.insert(texture.clone());
        }
    }
    for (_, trigger) in graph.components::<TriggerDecal3D>() {
        if let Some(texture) = &trigger.decal.texture {
            keys.insert(texture.clone());
        }
    }
    keys
}

#[derive(Debug, Clone)]
struct CachedDecalTexture {
    source: String,
    #[cfg_attr(not(test), allow(dead_code))]
    fingerprint: Option<[u8; 32]>,
    stamp: StampState,
    bytes: u64,
    texture: Option<Arc<SceneTexture>>,
}

/// Per-runtime decal texture cache. Unreferenced entries are evicted, changed
/// source length/mtime stamps reload, and missing/invalid images stay cached as
/// `None` for the white fallback without being retried every frame. Count and
/// uploaded RGBA8 mip-chain byte budgets are enforced per scene.
#[derive(Debug, Default)]
pub(super) struct DecalTextures {
    entries: BTreeMap<String, CachedDecalTexture>,
    /// Test override; production uses `MAX_DECAL_TEXTURE_PIXEL_BYTES`.
    byte_budget: Option<u64>,
    #[cfg_attr(not(test), allow(dead_code))]
    fingerprint_calls: u64,
    #[cfg_attr(not(test), allow(dead_code))]
    read_calls: u64,
}

impl DecalTextures {
    pub(super) fn refresh(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &LoadedPlayerProject,
        graph: &voxy_scene::SceneGraph,
    ) -> Result<(), String> {
        let keys = decal_texture_keys(graph);
        if keys.len() > MAX_DECAL_TEXTURES {
            return Err("decal texture count budget exceeded".into());
        }
        if keys.is_empty() {
            self.entries.clear();
            return Ok(());
        }
        let budget = self.byte_budget.unwrap_or(MAX_DECAL_TEXTURE_PIXEL_BYTES);
        let mut next = BTreeMap::new();
        let mut decoded_bytes = 0u64;
        for key in keys {
            let Some(source) = project.assets.source(&AssetId(key.clone())) else {
                continue;
            };
            let source_id = source.observation_id();
            let stamp = source_stamp_state(
                &project.provider,
                &source_id,
                MAX_DECAL_TEXTURE_SOURCE_BYTES,
            );
            if let Some(previous) = self.entries.get(&key)
                && previous.source == source.as_str()
                && previous.stamp == stamp
            {
                decoded_bytes = decoded_bytes.saturating_add(previous.bytes);
                if decoded_bytes > budget {
                    return Err("decal texture byte budget exceeded".into());
                }
                next.insert(key, previous.clone());
                continue;
            }
            let fingerprint = if matches!(stamp, StampState::Present(_)) {
                self.fingerprint_calls += 1;
                project
                    .provider
                    .fingerprint(&source_id, MAX_DECAL_TEXTURE_SOURCE_BYTES)
                    .ok()
            } else {
                None
            };
            let mut texture = None;
            let mut bytes = 0u64;
            if matches!(stamp, StampState::Present(_))
                && fingerprint.is_some()
                && let Ok(raw) = {
                    self.read_calls += 1;
                    project
                        .provider
                        .read(&source_id, MAX_DECAL_TEXTURE_SOURCE_BYTES)
                }
                && let Ok(image) = ImageAsset::decode(&raw, decal_image_limits())
            {
                bytes = decal_mip_chain_bytes(image.width(), image.height());
                decoded_bytes = decoded_bytes.saturating_add(bytes);
                if decoded_bytes > budget {
                    return Err("decal texture byte budget exceeded".into());
                }
                let uploaded = renderer
                    .upload_image_mips(device, queue, &image.mip_chain(), decal_texture_sampling())
                    .map_err(|error| error.to_string())?;
                texture = Some(Arc::new(uploaded));
            }
            next.insert(
                key,
                CachedDecalTexture {
                    source: source.as_str().to_owned(),
                    fingerprint,
                    stamp,
                    bytes,
                    texture,
                },
            );
        }
        self.entries = next;
        Ok(())
    }

    pub(super) fn texture<'a>(
        &'a self,
        key: Option<&str>,
        fallback: &'a SceneTexture,
    ) -> &'a SceneTexture {
        key.and_then(|key| self.entries.get(key))
            .and_then(|entry| entry.texture.as_deref())
            .unwrap_or(fallback)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decal(texture: Option<&str>) -> Decal3D {
        Decal3D {
            texture: texture.map(str::to_owned),
            size: [2.0, 1.0],
            color: [0.5, 0.25, 0.75, 0.8],
            lifetime: None,
            fade: true,
        }
    }

    #[test]
    fn native_decal_meshes_group_adjacent_textures_in_far_to_near_order() -> Result<(), String> {
        let mut scene = voxy_scene::SceneGraph::new(5);
        for (texture, z) in [
            (Some("burn"), 1.0),
            (Some("burn"), 2.0),
            (Some("missing"), 4.0),
            (None, 5.0),
        ] {
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: Vec3::new(0.0, 0.0, z),
                        ..Default::default()
                    },
                )
                .map_err(|error| error.to_string())?;
            scene
                .insert_component(owner, decal(texture))
                .map_err(|error| error.to_string())?;
        }
        let decals = SceneDecals::build(&scene).map_err(|error| error.to_string())?;
        let groups = build_decal_meshes(&scene, &decals, Some(Vec3::new(0.0, 0.0, 10.0)))?;
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].texture.as_deref(), Some("burn"));
        assert_eq!(groups[1].texture.as_deref(), Some("missing"));
        assert_eq!(groups[2].texture, None);
        assert_eq!(groups[0].mesh.vertices().len(), 8);
        assert!((groups[0].mesh.vertices()[0].position[2] - 1.001).abs() < 1e-4);
        assert!((groups[0].mesh.vertices()[4].position[2] - 2.001).abs() < 1e-4);
        assert_eq!(groups[0].mesh.vertices()[0].uv, [0.0, 1.0]);
        assert_eq!(groups[0].mesh.vertices()[0].color, [0.5, 0.25, 0.75, 0.8]);
        assert_eq!(
            groups[0].mesh.authored_normals().map(|normals| normals[0]),
            Some([0.0, 0.0, 1.0])
        );
        Ok(())
    }

    #[test]
    fn native_decal_texture_keys_include_trigger_templates() {
        let mut scene = voxy_scene::SceneGraph::new(4);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene.insert_component(owner, decal(Some("body"))).unwrap();
        let trigger = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                trigger,
                TriggerDecal3D {
                    decal: decal(Some("trigger")),
                    despawn_on_exit: true,
                },
            )
            .unwrap();
        assert_eq!(
            decal_texture_keys(&scene).into_iter().collect::<Vec<_>>(),
            vec!["body".to_owned(), "trigger".to_owned()]
        );
    }

    fn classify(r: u8, g: u8, b: u8) -> &'static str {
        let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
        if r >= 100.0 && r >= 1.5 * g && r >= 1.5 * b {
            "red"
        } else if g >= 100.0 && g >= 1.5 * r && g >= 1.5 * b {
            "green"
        } else if b >= 100.0 && b >= 1.4 * r && b >= 1.25 * g {
            "blue"
        } else if r >= 100.0 && g >= 100.0 && b < 90.0 {
            "yellow"
        } else if r >= 100.0 && b >= 100.0 && g < 90.0 {
            "magenta"
        } else {
            "other"
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "builds a temp project and checks uploaded, fallback, textured and reloaded GPU decals"
    )]
    #[ignore = "requires a real GPU adapter"]
    fn offscreen_textured_decals_and_fallbacks_render_pixels() -> Result<(), String> {
        let root = std::env::temp_dir().join(format!(
            "voxy-native-decals-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|error| error.to_string())?
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("textures")).map_err(|error| error.to_string())?;
        std::fs::write(
            root.join("textures/burn.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/burn.png"
            ),
        )
        .map_err(|error| error.to_string())?;
        std::fs::write(
            root.join("textures/soot.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/soot.png"
            ),
        )
        .map_err(|error| error.to_string())?;
        std::fs::write(root.join("textures/broken.png"), b"not a png")
            .map_err(|error| error.to_string())?;
        // 4097 px exceeds the 4096 px image limit -> white fallback.
        std::fs::write(
            root.join("textures/oversized.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/browser-decals-exit-project/textures/oversized.png"
            ),
        )
        .map_err(|error| error.to_string())?;
        std::fs::write(
            root.join("assets.json"),
            br#"{"version":1,"assets":[{"asset":"decal-burn","source":"textures/burn.png"},{"asset":"decal-soot","source":"textures/soot.png"},{"asset":"decal-broken","source":"textures/broken.png"},{"asset":"decal-oversized","source":"textures/oversized.png"},{"asset":"decal-missing-file","source":"textures/missing-file.png"}]}"#,
        )
        .map_err(|error| error.to_string())?;
        std::fs::write(
            root.join("project.voxy"),
            br#"{"version":1,"name":"Native Decals","asset_manifest":"assets.json","startup_scene":"main.scene.json"}"#,
        )
        .map_err(|error| error.to_string())?;
        let decal = |id: &str, x: f32, y: f32, color: [f32; 4], texture: Option<&str>| {
            let mut component = serde_json::json!({
                "size": [1.4, 1.4],
                "color": color,
                "fade": true,
            });
            if let Some(texture) = texture {
                component["texture"] = serde_json::json!(texture);
            }
            serde_json::json!({
                "id": id,
                "parent": null,
                "name": id,
                "active": true,
                "translation": [x, y, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": {"game.decal-3d.v1": component},
            })
        };
        let scene = serde_json::json!({
            "version": 1,
            "objects": [
                {
                    "id": "camera", "parent": null, "name": "Camera", "active": true,
                    "translation": [0.0, 0.0, 0.0],
                    "rotation": [0.0, 0.0, 0.0, 1.0], "scale": [1.0, 1.0, 1.0],
                    "components": {"editor.camera.v1": {
                        "legacy": false, "perspective": true, "target": [0.0, 0.0, 0.0],
                        "distance": 4.5, "yaw": 0.0, "pitch": 0.0
                    }}
                },
                decal("burn", -1.5, 0.8, [1.0, 1.0, 1.0, 1.0], Some("decal-burn")),
                decal("soot", 0.0, 0.8, [1.0, 1.0, 1.0, 1.0], Some("decal-soot")),
                decal("untextured", 1.5, 0.8, [1.0, 1.0, 0.0, 1.0], None),
                decal("missing", -1.5, -0.8, [0.2, 0.4, 1.0, 1.0], Some("decal-missing")),
                decal("broken", 1.5, -0.8, [0.2, 1.0, 0.2, 1.0], Some("decal-broken")),
                decal("oversized", 0.0, 2.45, [0.2, 1.0, 0.2, 1.0], Some("decal-oversized")),
                decal("missing-file", 0.0, -2.45, [0.2, 0.4, 1.0, 1.0], Some("decal-missing-file")),
            ]
        });
        std::fs::write(
            root.join("main.scene.json"),
            serde_json::to_vec(&scene).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        let registry = crate::loader::build_player_registry()?;
        let project = LoadedPlayerProject::open(&root, &registry)?;
        let mut runtime = crate::runtime::StandaloneRuntime::start(registry, project, false)?;
        let mut target =
            crate::render::OffscreenRenderer::create_for_test(&mut runtime, [960, 540])?;
        target.submit(&mut runtime, false)?;
        let (first_burn, first_soot, unchanged) = {
            let gfx = target.graphics();
            for key in ["decal-burn", "decal-soot"] {
                assert!(
                    gfx.decal_textures.entries[key].texture.is_some(),
                    "missing uploaded decal texture {key}"
                );
                assert_eq!(gfx.decal_textures.entries[key].bytes, 340);
            }
            assert!(gfx.decal_textures.entries["decal-broken"].texture.is_none());
            assert_eq!(gfx.decal_textures.entries["decal-broken"].bytes, 0);
            assert!(
                gfx.decal_textures.entries["decal-burn"]
                    .fingerprint
                    .is_some()
            );
            assert!(
                gfx.decal_textures.entries["decal-broken"]
                    .fingerprint
                    .is_some()
            );
            for key in ["decal-oversized", "decal-missing-file"] {
                assert!(
                    gfx.decal_textures.entries[key].texture.is_none(),
                    "fallback entry {key} should not upload"
                );
                assert_eq!(gfx.decal_textures.entries[key].bytes, 0);
            }
            assert!(
                gfx.decal_textures.entries["decal-oversized"]
                    .fingerprint
                    .is_some()
            );
            assert!(
                gfx.decal_textures.entries["decal-missing-file"]
                    .fingerprint
                    .is_none()
            );
            assert!(!gfx.decal_textures.entries.contains_key("decal-missing"));
            (
                Arc::clone(
                    gfx.decal_textures.entries["decal-burn"]
                        .texture
                        .as_ref()
                        .unwrap(),
                ),
                Arc::clone(
                    gfx.decal_textures.entries["decal-soot"]
                        .texture
                        .as_ref()
                        .unwrap(),
                ),
                (
                    gfx.decal_textures.fingerprint_calls,
                    gfx.decal_textures.read_calls,
                ),
            )
        };
        let png = target.png()?;
        // An unchanged frame reuses every cached texture without hashing/reading.
        target.submit(&mut runtime, false)?;
        {
            let gfx = target.graphics();
            assert_eq!(
                (
                    gfx.decal_textures.fingerprint_calls,
                    gfx.decal_textures.read_calls
                ),
                unchanged
            );
            assert!(Arc::ptr_eq(
                &first_burn,
                gfx.decal_textures.entries["decal-burn"]
                    .texture
                    .as_ref()
                    .unwrap()
            ));
            assert!(Arc::ptr_eq(
                &first_soot,
                gfx.decal_textures.entries["decal-soot"]
                    .texture
                    .as_ref()
                    .unwrap()
            ));
        }
        // Editing a referenced texture asset reloads its GPU handle on the next frame.
        std::fs::write(
            root.join("textures/soot.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/burn.png"
            ),
        )
        .map_err(|error| error.to_string())?;
        let before_reload = {
            let gfx = target.graphics();
            (
                gfx.decal_textures.fingerprint_calls,
                gfx.decal_textures.read_calls,
            )
        };
        target.submit(&mut runtime, false)?;
        {
            let gfx = target.graphics();
            assert_eq!(
                (
                    gfx.decal_textures.fingerprint_calls,
                    gfx.decal_textures.read_calls
                ),
                (before_reload.0 + 1, before_reload.1 + 1)
            );
            let reloaded = gfx.decal_textures.entries["decal-soot"]
                .texture
                .as_ref()
                .unwrap();
            assert!(!Arc::ptr_eq(&first_soot, reloaded));
            assert!(Arc::ptr_eq(
                &first_burn,
                gfx.decal_textures.entries["decal-burn"]
                    .texture
                    .as_ref()
                    .unwrap()
            ));
        }
        let image = voxy_render::ImageAsset::decode(
            &png,
            voxy_render::ImageLimits {
                source_bytes: 16 * 1024 * 1024,
                dimension: 4096,
                pixel_bytes: 64 * 1024 * 1024,
            },
        )
        .map_err(|error| error.to_string())?;
        let width = f32::from(u16::try_from(image.width()).map_err(|_| "width")?);
        let height = f32::from(u16::try_from(image.height()).map_err(|_| "height")?);
        let half_h = 4.5 * 30_f32.to_radians().tan();
        let half_w = half_h * width / height;
        let count = |cx: f32, cy: f32, class: &str| -> usize {
            let px = |x: f32| (((x / half_w) * 0.5 + 0.5) * width) as i32;
            let py = |y: f32| ((0.5 - (y / half_h) * 0.5) * height) as i32;
            let (x0, x1) = (px(cx - 0.45), px(cx + 0.45));
            let (y0, y1) = (py(cy + 0.45), py(cy - 0.45));
            let mut total = 0;
            for y in y0.max(0)..y1.min(image.height() as i32) {
                for x in x0.max(0)..x1.min(image.width() as i32) {
                    let offset = ((y as u32 * image.width() + x as u32) * 4) as usize;
                    let rgba = &image.rgba()[offset..offset + 4];
                    if classify(rgba[0], rgba[1], rgba[2]) == class {
                        total += 1;
                    }
                }
            }
            total
        };
        assert!(count(-1.5, 0.8, "red") > 100);
        assert!(count(-1.5, 0.8, "green") > 100);
        assert!(count(-1.5, 0.8, "blue") > 100);
        assert!(count(-1.5, 0.8, "yellow") > 100);
        assert!(count(0.0, 0.8, "magenta") > 1000);
        assert!(count(1.5, 0.8, "yellow") > 1000);
        assert!(count(-1.5, -0.8, "blue") > 1000);
        assert!(count(1.5, -0.8, "green") > 1000);
        // Two 8x8 textures cost 340 mip-chain bytes each; a reduced budget
        // rejects the cross-texture total before replacing entries.
        target.graphics_mut().decal_textures.byte_budget = Some(600);
        assert_eq!(
            target.submit(&mut runtime, false).unwrap_err(),
            "decal texture byte budget exceeded"
        );
        {
            let gfx = target.graphics();
            assert!(gfx.decal_textures.entries["decal-burn"].texture.is_some());
            assert!(gfx.decal_textures.entries["decal-soot"].texture.is_some());
        }
        // Changing a runtime decal's texture key evicts the unreferenced entry.
        target.graphics_mut().decal_textures.byte_budget = None;
        let burn_owner = runtime
            .project
            .loaded
            .resolve(&voxy_scene::ObjectId("burn".into()))
            .ok_or("missing burn decal owner")?;
        runtime
            .project
            .loaded
            .graph
            .insert_component(
                burn_owner,
                Decal3D {
                    texture: None,
                    size: [1.4, 1.4],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: true,
                },
            )
            .map_err(|error| error.to_string())?;
        target.submit(&mut runtime, false)?;
        let before_missing_file = {
            let gfx = target.graphics();
            assert!(!gfx.decal_textures.entries.contains_key("decal-burn"));
            for key in [
                "decal-soot",
                "decal-broken",
                "decal-oversized",
                "decal-missing-file",
            ] {
                assert!(
                    gfx.decal_textures.entries.contains_key(key),
                    "missing entry {key}"
                );
            }
            assert!(gfx.decal_textures.entries["decal-soot"].texture.is_some());
            (
                gfx.decal_textures.fingerprint_calls,
                gfx.decal_textures.read_calls,
            )
        };
        // A previously missing mapped file appears: one stat change reloads it,
        // while unchanged oversized/invalid fallbacks are not retried.
        std::fs::write(
            root.join("textures/missing-file.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/trigger.png"
            ),
        )
        .map_err(|error| error.to_string())?;
        target.submit(&mut runtime, false)?;
        {
            let gfx = target.graphics();
            assert_eq!(
                (
                    gfx.decal_textures.fingerprint_calls,
                    gfx.decal_textures.read_calls
                ),
                (before_missing_file.0 + 1, before_missing_file.1 + 1)
            );
            let entry = &gfx.decal_textures.entries["decal-missing-file"];
            assert!(entry.texture.is_some());
            assert_eq!(entry.bytes, 340);
            assert!(entry.fingerprint.is_some());
        }
        std::fs::remove_dir_all(&root).ok();
        Ok(())
    }

    #[test]
    fn native_decal_mip_chain_bytes_cover_base_and_mip_levels() {
        assert_eq!(decal_mip_chain_bytes(1, 1), 4);
        assert_eq!(decal_mip_chain_bytes(2, 1), 12);
        assert_eq!(decal_mip_chain_bytes(8, 8), 340);
        assert_eq!(decal_mip_chain_bytes(4096, 4096), 89_478_484);
    }
}
