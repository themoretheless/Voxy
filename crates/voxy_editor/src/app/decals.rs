//! World-space decal authoring, validation and viewport geometry.
use crate::prefab_authoring::AuthoringProject;
use crate::*;
use glam::Vec3;
use std::sync::Arc;
use voxy_assets::{AssetId, AssetLocations, AssetSourceProvider, SourcePath, SourceStamp};
use voxy_render::{
    ImageAsset, ImageLimits, SceneMesh, SceneTexture, SceneVertex, TextureFilter, TextureSampling,
};

pub(crate) const DECAL_SCHEMA: &str = "game.decal-3d.v1";
pub(crate) const TRIGGER_DECAL_SCHEMA: &str = "game.trigger-decal-3d.v1";

/// Default size, color and finite lifetime for a newly authored decal.
/// A finite lifetime is kept as a real field so the Components inspector
/// always exposes it as editable JSON.
pub(crate) fn default_decal() -> voxy_gameplay::Decal3D {
    voxy_gameplay::Decal3D {
        texture: None,
        size: [1.0, 1.0],
        color: [1.0; 4],
        lifetime: Some(5.0),
        fade: true,
    }
}

pub(crate) fn default_trigger_decal() -> voxy_gameplay::TriggerDecal3D {
    voxy_gameplay::TriggerDecal3D {
        decal: default_decal(),
        despawn_on_exit: true,
    }
}

/// Rejects authored decal descriptors outside the runtime codec bounds.
pub(crate) fn validate_document(document: &voxy_scene::SceneDocument) -> Result<(), EditorError> {
    crate::component_fields::validate_decal_descriptors(document)
}

/// Rejects live decal descriptors outside the runtime codec bounds.
pub(crate) fn validate_scene(graph: &voxy_scene::SceneGraph) -> Result<(), EditorError> {
    for (_, decal) in graph.components::<voxy_gameplay::Decal3D>() {
        if !decal.valid() {
            return Err("invalid game.decal-3d.v1 descriptor".into());
        }
    }
    for (_, trigger) in graph.components::<voxy_gameplay::TriggerDecal3D>() {
        if !trigger.valid() {
            return Err("invalid game.trigger-decal-3d.v1 descriptor".into());
        }
    }
    Ok(())
}

struct MeshDecal {
    owner: voxy_scene::NodeId,
    decal: voxy_gameplay::Decal3D,
    alpha: f32,
}

/// One draw group of decal quads sharing a texture key. Groups are emitted in
/// global far-to-near order; adjacent quads with the same texture key merge.
pub(crate) struct DecalMeshGroup {
    pub(crate) texture: Option<String>,
    pub(crate) mesh: SceneMesh,
}

fn decal_texture_keys(graph: &voxy_scene::SceneGraph) -> std::collections::BTreeSet<String> {
    let mut keys = std::collections::BTreeSet::new();
    for (_, decal) in graph.components::<voxy_gameplay::Decal3D>() {
        if let Some(texture) = &decal.texture {
            keys.insert(texture.clone());
        }
    }
    for (_, trigger) in graph.components::<voxy_gameplay::TriggerDecal3D>() {
        if let Some(texture) = &trigger.decal.texture {
            keys.insert(texture.clone());
        }
    }
    keys
}

fn decal_image_limits() -> ImageLimits {
    ImageLimits {
        source_bytes: voxy_gameplay::MAX_DECAL_TEXTURE_SOURCE_BYTES,
        dimension: voxy_gameplay::MAX_DECAL_TEXTURE_DIMENSION,
        pixel_bytes: voxy_gameplay::MAX_DECAL_TEXTURE_PIXEL_BYTES,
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

#[derive(Debug, Clone)]
struct CachedDecalTexture {
    source: String,
    #[cfg_attr(not(test), allow(dead_code))]
    fingerprint: Option<[u8; 32]>,
    stamp: StampState,
    bytes: u64,
    texture: Option<Arc<SceneTexture>>,
}

/// Per-viewport decal texture cache. Entries are resolved through the project
/// asset manifest (or a direct project path when no manifest exists), evicted
/// when no longer referenced, and reloaded when their cheap length/mtime stamp
/// changes. Missing, undecodable or over-limit images remain cached as `None`
/// and draw with the untextured white fallback without being retried every
/// frame. `bytes` accounts for the full uploaded RGBA8 mip chain.
#[derive(Debug, Default)]
pub(crate) struct DecalTextures {
    manifest_checked: bool,
    direct: bool,
    manifest_id: Option<AssetId>,
    manifest_stamp: StampState,
    locations: Option<AssetLocations>,
    /// Test override; production uses `MAX_DECAL_TEXTURE_PIXEL_BYTES`.
    byte_budget: Option<u64>,
    entries: std::collections::BTreeMap<String, CachedDecalTexture>,
    #[cfg_attr(not(test), allow(dead_code))]
    fingerprint_calls: u64,
    #[cfg_attr(not(test), allow(dead_code))]
    read_calls: u64,
}

impl DecalTextures {
    pub(crate) fn texture<'a>(
        &'a self,
        key: Option<&str>,
        fallback: &'a SceneTexture,
    ) -> &'a SceneTexture {
        key.and_then(|key| self.entries.get(key))
            .and_then(|entry| entry.texture.as_deref())
            .unwrap_or(fallback)
    }

    fn refresh_manifest(&mut self, project: &AuthoringProject) {
        let direct = project.manifest.is_none();
        if direct {
            if self.manifest_checked && self.direct {
                return;
            }
            self.manifest_checked = true;
            self.direct = true;
            self.manifest_id = None;
            self.manifest_stamp = StampState::Missing;
            self.locations = None;
            return;
        }
        let manifest = project.manifest.as_ref().expect("manifest checked present");
        let stamp = source_stamp_state(&project.provider, manifest, 65_536);
        if self.manifest_checked
            && !self.direct
            && self.manifest_id.as_ref() == Some(manifest)
            && self.manifest_stamp == stamp
        {
            return;
        }
        self.manifest_checked = true;
        self.direct = false;
        self.manifest_id = Some(manifest.clone());
        self.manifest_stamp = stamp;
        self.locations = if matches!(stamp, StampState::Present(_)) {
            self.fingerprint_calls += 1;
            let verified = project.provider.fingerprint(manifest, 65_536).is_ok();
            if verified {
                self.read_calls += 1;
                project
                    .provider
                    .read(manifest, 65_536)
                    .ok()
                    .and_then(|bytes| std::str::from_utf8(&bytes).ok().map(str::to_owned))
                    .and_then(|text| AssetLocations::from_json(&text, 128, 65_536, 65_536).ok())
            } else {
                None
            }
        } else {
            None
        };
    }

    fn resolve_source(&self, key: &str) -> Option<SourcePath> {
        if self.direct {
            return SourcePath::new(key).ok();
        }
        self.locations
            .as_ref()
            .and_then(|locations| locations.source(&AssetId(key.to_owned())).cloned())
    }

    fn refresh(
        &mut self,
        renderer: &voxy_render::SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        project: &AuthoringProject,
        graph: &voxy_scene::SceneGraph,
    ) -> Result<(), EditorError> {
        let keys = decal_texture_keys(graph);
        if keys.len() > voxy_gameplay::MAX_DECAL_TEXTURES {
            return Err("decal texture count budget exceeded".into());
        }
        if keys.is_empty() {
            self.entries.clear();
            return Ok(());
        }
        self.refresh_manifest(project);
        let budget = self
            .byte_budget
            .unwrap_or(voxy_gameplay::MAX_DECAL_TEXTURE_PIXEL_BYTES);
        let mut next = std::collections::BTreeMap::new();
        let mut decoded_bytes = 0u64;
        for key in keys {
            let Some(source) = self.resolve_source(&key) else {
                continue;
            };
            let source_id = source.observation_id();
            let stamp = source_stamp_state(
                &project.provider,
                &source_id,
                voxy_gameplay::MAX_DECAL_TEXTURE_SOURCE_BYTES,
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
                    .fingerprint(&source_id, voxy_gameplay::MAX_DECAL_TEXTURE_SOURCE_BYTES)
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
                        .read(&source_id, voxy_gameplay::MAX_DECAL_TEXTURE_SOURCE_BYTES)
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
                    .map_err(|error| EditorError::from(error.to_string()))?;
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
}

pub(crate) fn refresh_textures(
    graphics: &mut crate::Graphics,
    project: &AuthoringProject,
    graph: &voxy_scene::SceneGraph,
) -> Result<(), EditorError> {
    let textures = &mut graphics.decal_textures;
    textures.refresh(
        &graphics.renderer,
        &graphics.device,
        &graphics.queue,
        project,
        graph,
    )
}

pub(crate) fn upload_groups(
    graphics: &mut crate::Graphics,
    view: u8,
    groups: Vec<DecalMeshGroup>,
    view_projection: glam::Mat4,
) -> Result<(), EditorError> {
    if groups.is_empty() {
        return Ok(());
    }
    let mut uploaded = Vec::with_capacity(groups.len());
    for group in groups {
        let mut geometry = graphics
            .renderer
            .upload_mesh(&graphics.device, &group.mesh)?;
        geometry.set_depth_mode(voxy_render::SceneDepthMode::Transparent);
        uploaded.push((group.texture, geometry));
    }
    graphics.decal_geometries.insert(view, uploaded);
    let transform = match graphics.decal_transforms.entry(view) {
        std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
        std::collections::btree_map::Entry::Vacant(entry) => entry.insert(
            graphics
                .renderer
                .create_transform(&graphics.device, glam::Mat4::IDENTITY)?,
        ),
    };
    transform.update(&graphics.queue, view_projection)?;
    Ok(())
}

fn collect_decals(
    graph: &voxy_scene::SceneGraph,
    decals: Option<&voxy_gameplay::SceneDecals>,
) -> Result<Vec<MeshDecal>, EditorError> {
    let mut entries = Vec::new();
    if let Some(decals) = decals {
        for (_, trigger) in graph.active_components::<voxy_gameplay::TriggerDecal3D>() {
            if !trigger.valid() {
                return Err("invalid game.trigger-decal-3d.v1 descriptor".into());
            }
        }
        for owner in decals.owners() {
            let Some(decal) = graph.component::<voxy_gameplay::Decal3D>(owner)? else {
                continue;
            };
            if !decal.valid() {
                return Err("invalid game.decal-3d.v1 descriptor".into());
            }
            entries.push(MeshDecal {
                owner,
                decal: decal.clone(),
                alpha: decals.alpha(owner),
            });
        }
        return Ok(entries);
    }
    // Edit mode previews authored decals and trigger-decal templates. Play
    // renders only live `SceneDecals` entries so templates do not linger.
    for (owner, decal) in graph.active_components::<voxy_gameplay::Decal3D>() {
        if !decal.valid() {
            return Err("invalid game.decal-3d.v1 descriptor".into());
        }
        entries.push(MeshDecal {
            owner,
            decal: decal.clone(),
            alpha: 1.0,
        });
    }
    for (owner, trigger) in graph.active_components::<voxy_gameplay::TriggerDecal3D>() {
        if !trigger.valid() {
            return Err("invalid game.trigger-decal-3d.v1 descriptor".into());
        }
        entries.push(MeshDecal {
            owner,
            decal: trigger.decal.clone(),
            alpha: 1.0,
        });
    }
    Ok(entries)
}

fn sorted_entries(
    graph: &voxy_scene::SceneGraph,
    decals: Option<&voxy_gameplay::SceneDecals>,
    eye: Option<glam::Vec3>,
) -> Result<Vec<MeshDecal>, EditorError> {
    let mut entries = collect_decals(graph, decals)?;
    entries.retain(|entry| entry.alpha > 0.0);
    if let Some(eye) = eye {
        entries.sort_by(|left, right| {
            let distance = |owner| {
                graph
                    .world_matrix(owner)
                    .ok()
                    .map_or(0.0, |world| world.w_axis.truncate().distance_squared(eye))
            };
            distance(right.owner).total_cmp(&distance(left.owner))
        });
    }
    Ok(entries)
}

fn build_entries_mesh(
    graph: &voxy_scene::SceneGraph,
    entries: &[MeshDecal],
) -> Result<Option<SceneMesh>, EditorError> {
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    for MeshDecal {
        owner,
        decal,
        alpha,
    } in entries
    {
        let (owner, decal, alpha) = (*owner, decal, *alpha);
        let world = graph.world_matrix(owner)?;
        let base = vertices.len() as u32;
        let normal = world
            .transform_vector3(Vec3::Z)
            .normalize_or_zero()
            .to_array();
        for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            normals.push(normal);
            vertices.push(SceneVertex {
                position: world
                    .transform_point3(Vec3::new(x * decal.size[0], y * decal.size[1], 0.001))
                    .to_array(),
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
    if vertices.is_empty() {
        return Ok(None);
    }
    SceneMesh::new(vertices, indices)
        .and_then(|mesh| mesh.with_normals(normals))
        .map(Some)
        .map_err(|error| error.to_string().into())
}

/// Builds one merged mesh for editor preview and legacy callers.
#[cfg(test)]
pub(crate) fn build_mesh(
    graph: &voxy_scene::SceneGraph,
    decals: Option<&voxy_gameplay::SceneDecals>,
    eye: Option<glam::Vec3>,
) -> Result<Option<SceneMesh>, EditorError> {
    let entries = sorted_entries(graph, decals, eye)?;
    build_entries_mesh(graph, &entries)
}

/// Splits far-to-near sorted decal quads into contiguous groups sharing a
/// texture key. Untextured decals form one white-fallback group.
pub(crate) fn build_mesh_groups(
    graph: &voxy_scene::SceneGraph,
    decals: Option<&voxy_gameplay::SceneDecals>,
    eye: Option<glam::Vec3>,
) -> Result<Vec<DecalMeshGroup>, EditorError> {
    let entries = sorted_entries(graph, decals, eye)?;
    let mut groups = Vec::new();
    let mut start = 0;
    while start < entries.len() {
        let texture = entries[start].decal.texture.clone();
        let mut end = start + 1;
        while end < entries.len() && entries[end].decal.texture == texture {
            end += 1;
        }
        if let Some(mesh) = build_entries_mesh(graph, &entries[start..end])? {
            groups.push(DecalMeshGroup { texture, mesh });
        }
        start = end;
    }
    Ok(groups)
}

impl App {
    fn check_decal_edit(&self) -> Result<(), EditorError> {
        if self.standalone {
            return Err("open the editor to author decals".into());
        }
        if self.play.playing.is_some() {
            return Err("stop play before editing decals".into());
        }
        if self.editor_file_status().is_some() {
            return Err("finish the current file operation before editing decals".into());
        }
        if self.designing_ui() {
            return Err("leave UI layout mode before authoring decals".into());
        }
        if self.retarget_draft.is_some() {
            return Err("apply or cancel the retarget profile edit first".into());
        }
        Ok(())
    }

    /// World pose for a newly authored decal.
    ///
    /// When an object is selected (and is not an authored camera), the decal is
    /// placed at that object's world origin and adopts its world rotation with
    /// unit scale, so it lies on the selected object's local XY surface. With no
    /// usable selection it is placed at the viewport camera target in front of
    /// the view.
    fn decal_placement(&self) -> Result<voxy_scene::Transform, EditorError> {
        if let Some(&node) = self.instances.get(self.selected)
            && self.scene.component::<EditorCamera>(node)?.is_none()
        {
            let world = self.scene.world_matrix(node)?;
            let (_, rotation, translation) = world.to_scale_rotation_translation();
            if translation.is_finite() && rotation.is_finite() {
                let rotation = if rotation.length_squared() > 1e-8 {
                    rotation.normalize()
                } else {
                    glam::Quat::IDENTITY
                };
                return Ok(voxy_scene::Transform {
                    translation,
                    rotation,
                    scale: Vec3::ONE,
                });
            }
        }
        Ok(voxy_scene::Transform {
            translation: self.camera.target,
            ..Default::default()
        })
    }

    fn decal_component_page(&self, id: &voxy_scene::ObjectId, schema: &str) -> usize {
        self.authoring_document()
            .ok()
            .and_then(|document| {
                let object = document.objects.iter().find(|object| &object.id == id)?;
                let fields = crate::component_fields::fields(object).ok()?;
                fields
                    .iter()
                    .position(|field| field.schema == schema)
                    .map(|index| index / 6)
            })
            .unwrap_or(0)
    }

    fn focus_decal_components(&mut self, id: &voxy_scene::ObjectId, schema: &str) {
        self.inspector = InspectorMode::Components(self.decal_component_page(id, schema));
        self.field = None;
        self.component_edit = None;
        self.parenting = None;
        self.follow_pick = None;
        self.panel_cache = None;
    }

    /// Spawns a new root node carrying `game.decal-3d.v1`, selects it, opens
    /// its Components fields and commits one undoable authoring history step.
    pub(crate) fn add_decal(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.check_decal_edit()?;
        if self.instances.len() >= scene_limits::OBJECTS {
            return Err("scene object capacity reached".into());
        }
        let sequence = self.authoring.next_object_id;
        let id = voxy_scene::ObjectId(format!("object-{sequence}"));
        let placement = self.decal_placement()?;
        let mut document = self.authoring_document()?;
        document.objects.push(voxy_scene::SceneObject {
            id: id.clone(),
            name: format!("Decal {sequence}"),
            parent: None,
            active: true,
            translation: placement.translation.to_array(),
            precise_translation_bits: None,
            rotation: placement.rotation.to_array(),
            scale: [1.0; 3],
            components: std::collections::BTreeMap::from([(
                DECAL_SCHEMA.to_owned(),
                serde_json::to_value(default_decal())?,
            )]),
        });
        validate_document(&document)?;
        let next = self.validate_authoring_document(&document)?;
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit(document, &self.authoring.authoring_project.registry)?;
        self.restore_authoring()?;
        self.authoring.next_object_id = next;
        self.select_object_ids(std::slice::from_ref(&id));
        self.tree_scroll = self.selected.saturating_sub(3);
        self.focus_decal_components(&id, DECAL_SCHEMA);
        self.update_edit_title();
        Ok(())
    }

    /// Adds or removes `game.trigger-decal-3d.v1` on the selected node.
    pub(crate) fn toggle_trigger_decal(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.check_decal_edit()?;
        let index = self.selected;
        if index >= self.instances.len() {
            return Err("select an object to attach a trigger decal".into());
        }
        let id = self.object_ids[index].clone();
        let mut document = self.authoring_document()?;
        let object = document
            .objects
            .get_mut(index)
            .ok_or("select an object to attach a trigger decal")?;
        if object.components.remove(TRIGGER_DECAL_SCHEMA).is_none() {
            object.components.insert(
                TRIGGER_DECAL_SCHEMA.to_owned(),
                serde_json::to_value(default_trigger_decal())?,
            );
        }
        validate_document(&document)?;
        let next = self.validate_authoring_document(&document)?;
        self.authoring
            .history
            .as_mut()
            .ok_or("missing history")?
            .commit(document, &self.authoring.authoring_project.registry)?;
        self.restore_authoring()?;
        self.authoring.next_object_id = next;
        self.select_object_ids(std::slice::from_ref(&id));
        self.focus_decal_components(&id, TRIGGER_DECAL_SCHEMA);
        self.update_edit_title();
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn decal_mesh(&self, eye: Option<Vec3>) -> Result<Option<SceneMesh>, EditorError> {
        build_mesh(&self.scene, self.play.decals.as_ref(), eye)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_decal_mesh_builds_world_quad() {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::Decal3D {
                    texture: None,
                    size: [1.0, 2.0],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: true,
                },
            )
            .unwrap();
        let mesh = build_mesh(&scene, None, None).unwrap().unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        assert_eq!(mesh.indices().len(), 6);
        assert_eq!(mesh.authored_normals().unwrap()[0], [0.0, 0.0, 1.0]);
    }
    #[test]
    fn editor_decal_mesh_sorts_far_to_near() {
        let mut scene = voxy_scene::SceneGraph::new(2);
        for z in [1.0_f32, 5.0] {
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: glam::Vec3::new(0.0, 0.0, z),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    voxy_gameplay::Decal3D {
                        texture: None,
                        size: [1.0; 2],
                        color: [1.0; 4],
                        lifetime: None,
                        fade: true,
                    },
                )
                .unwrap();
        }
        let mesh = build_mesh(&scene, None, Some(glam::Vec3::new(0.0, 0.0, 10.0)))
            .unwrap()
            .unwrap();
        assert!((mesh.vertices()[0].position[2] - 1.001).abs() < 1e-4);
        assert!((mesh.vertices()[4].position[2] - 5.001).abs() < 1e-4);
    }

    #[test]
    fn trigger_decal_previews_only_in_edit_mode_and_rejects_invalid() {
        let mut scene = voxy_scene::SceneGraph::new(2);
        let trigger = scene
            .spawn(
                None,
                voxy_scene::Transform {
                    translation: glam::Vec3::new(0.0, 0.0, 2.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(
                trigger,
                voxy_gameplay::TriggerDecal3D {
                    decal: voxy_gameplay::Decal3D {
                        texture: None,
                        size: [2.0, 4.0],
                        color: [1.0, 0.0, 0.0, 1.0],
                        lifetime: Some(2.0),
                        fade: true,
                    },
                    despawn_on_exit: true,
                },
            )
            .unwrap();
        let mesh = build_mesh(&scene, None, None).unwrap().unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        let xs: Vec<f32> = mesh.vertices().iter().map(|v| v.position[0]).collect();
        let ys: Vec<f32> = mesh.vertices().iter().map(|v| v.position[1]).collect();
        assert!(
            (xs.iter().copied().fold(f32::MIN, f32::max)
                - xs.iter().copied().fold(f32::MAX, f32::min)
                - 2.0)
                .abs()
                < 1e-4
        );
        assert!(
            (ys.iter().copied().fold(f32::MIN, f32::max)
                - ys.iter().copied().fold(f32::MAX, f32::min)
                - 4.0)
                .abs()
                < 1e-4
        );
        assert_eq!(mesh.vertices()[0].color, [1.0, 0.0, 0.0, 1.0]);
        let decals = voxy_gameplay::SceneDecals::build(&scene).unwrap();
        assert!(build_mesh(&scene, Some(&decals), None).unwrap().is_none());
        scene
            .insert_component(
                trigger,
                voxy_gameplay::TriggerDecal3D {
                    decal: voxy_gameplay::Decal3D {
                        texture: None,
                        size: [0.0, 1.0],
                        color: [1.0; 4],
                        lifetime: None,
                        fade: true,
                    },
                    despawn_on_exit: true,
                },
            )
            .unwrap();
        for decals in [None, Some(&decals)] {
            assert_eq!(
                build_mesh(&scene, decals, None).unwrap_err().to_string(),
                "invalid game.trigger-decal-3d.v1 descriptor"
            );
        }
    }

    #[test]
    fn descriptor_validation_rejects_out_of_range_decal_values() {
        for (size, color, lifetime) in [
            ([0.0, 1.0], [1.0; 4], None),
            ([1.0, 1.0], [1.5, 1.0, 1.0, 1.0], None),
            ([1.0, 1.0], [1.0; 4], Some(0.001)),
            ([1.0, 1.0], [1.0; 4], Some(601.0)),
        ] {
            let mut scene = voxy_scene::SceneGraph::new(1);
            let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
            scene
                .insert_component(
                    owner,
                    voxy_gameplay::Decal3D {
                        texture: None,
                        size,
                        color,
                        lifetime,
                        fade: true,
                    },
                )
                .unwrap();
            assert_eq!(
                build_mesh(&scene, None, None).unwrap_err().to_string(),
                "invalid game.decal-3d.v1 descriptor"
            );
            assert_eq!(
                validate_scene(&scene).unwrap_err().to_string(),
                "invalid game.decal-3d.v1 descriptor"
            );
        }
        let valid = voxy_scene::SceneDocument::from_json(
            r#"{"version":1,"objects":[{"id":"d","parent":null,"name":"Decal","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[1,1],"color":[1,1,1,1],"lifetime":5.0,"fade":true}}}]}"#,
        )
        .unwrap();
        assert!(validate_document(&valid).is_ok());
        for (json, expected) in [
            (
                r#"{"version":1,"objects":[{"id":"d","parent":null,"name":"Decal","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[0,1],"color":[1,1,1,1],"lifetime":5.0,"fade":true}}}]}"#,
                "invalid game.decal-3d.v1 descriptor",
            ),
            (
                r#"{"version":1,"objects":[{"id":"d","parent":null,"name":"Decal","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.trigger-decal-3d.v1":{"decal":{"size":[1,1],"color":[1,1.5,1,1],"lifetime":5.0,"fade":true},"despawn_on_exit":true}}}]}"#,
                "invalid game.trigger-decal-3d.v1 descriptor",
            ),
        ] {
            let invalid = voxy_scene::SceneDocument::from_json(json).unwrap();
            assert_eq!(
                validate_document(&invalid).unwrap_err().to_string(),
                expected
            );
        }
    }

    #[test]
    fn authored_decal_mesh_reflects_inspector_edits() {
        use crate::project_prefab_tests::Temp;
        let temp = Temp::new();
        let project = crate::project::create(&temp.0.join("decal-mesh"), "Decal mesh").unwrap();
        let mut app = crate::App::from_project(&project).unwrap();
        app.panel_action(crate::panels::Action::AddDecal).unwrap();
        let before = app.authoring_document().unwrap();
        let fields = crate::component_fields::fields(&before.objects[0]).unwrap();
        let at = |path: &str| {
            fields
                .iter()
                .position(|field| field.schema == "game.decal-3d.v1" && field.path == path)
                .unwrap()
        };
        app.edit_component_field(at("/size/0"), "2.5").unwrap();
        app.edit_component_field(at("/size/1"), "0.5").unwrap();
        app.edit_component_field(at("/color/0"), "0.25").unwrap();
        app.edit_component_field(at("/color/3"), "0.5").unwrap();
        let mesh = build_mesh(&app.scene, None, Some(glam::Vec3::new(0.0, 0.0, 10.0)))
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        let xs: Vec<f32> = mesh.vertices().iter().map(|v| v.position[0]).collect();
        let ys: Vec<f32> = mesh.vertices().iter().map(|v| v.position[1]).collect();
        assert!(
            (xs.iter().copied().fold(f32::MIN, f32::max)
                - xs.iter().copied().fold(f32::MAX, f32::min)
                - 2.5)
                .abs()
                < 1e-4
        );
        assert!(
            (ys.iter().copied().fold(f32::MIN, f32::max)
                - ys.iter().copied().fold(f32::MAX, f32::min)
                - 0.5)
                .abs()
                < 1e-4
        );
        assert_eq!(mesh.vertices()[0].color, [0.25, 1.0, 1.0, 0.5]);
        app.stop_workers().unwrap();
    }

    #[test]
    fn editor_decal_mesh_groups_adjacent_textures_in_far_to_near_order() {
        let mut scene = voxy_scene::SceneGraph::new(6);
        for (texture, z) in [
            (Some("a"), 1.0),
            (Some("a"), 2.0),
            (None, 5.0),
            (Some("b"), 6.0),
        ] {
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: glam::Vec3::new(0.0, 0.0, z),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    voxy_gameplay::Decal3D {
                        texture: texture.map(str::to_owned),
                        size: [1.0; 2],
                        color: [1.0; 4],
                        lifetime: None,
                        fade: true,
                    },
                )
                .unwrap();
        }
        let groups =
            build_mesh_groups(&scene, None, Some(glam::Vec3::new(0.0, 0.0, 10.0))).unwrap();
        assert_eq!(groups.len(), 3);
        assert_eq!(groups[0].texture.as_deref(), Some("a"));
        assert_eq!(groups[1].texture, None);
        assert_eq!(groups[2].texture.as_deref(), Some("b"));
        assert_eq!(groups[0].mesh.vertices().len(), 8);
        // Adjacent "a" quads stay far-to-near within their merged group.
        assert!((groups[0].mesh.vertices()[0].position[2] - 1.001).abs() < 1e-4);
        assert!((groups[0].mesh.vertices()[4].position[2] - 2.001).abs() < 1e-4);
        assert_eq!(groups[2].mesh.vertices()[0].uv, [0.0, 1.0]);
    }

    #[test]
    fn editor_decal_texture_source_resolution_uses_manifest_or_direct_paths() {
        let mut locations = AssetLocations::new(4, 128);
        locations
            .bind(
                AssetId("burn".into()),
                SourcePath::new("textures/burn.png").unwrap(),
            )
            .unwrap();
        let manifest = DecalTextures {
            manifest_checked: true,
            direct: false,
            locations: Some(locations),
            ..Default::default()
        };
        assert_eq!(
            manifest
                .resolve_source("burn")
                .map(|source| source.as_str().to_owned()),
            Some("textures/burn.png".into())
        );
        assert!(manifest.resolve_source("missing").is_none());
        let direct = DecalTextures {
            direct: true,
            ..Default::default()
        };
        assert_eq!(
            direct
                .resolve_source("textures/direct.png")
                .map(|source| source.as_str().to_owned()),
            Some("textures/direct.png".into())
        );
    }

    #[test]
    fn editor_decal_validation_rejects_invalid_texture_keys() {
        for texture in [
            String::new(),
            "x".repeat(voxy_gameplay::MAX_DECAL_TEXTURE_KEY_BYTES + 1),
            "bad\nkey".to_owned(),
        ] {
            let document = voxy_scene::SceneDocument {
                version: 1,
                objects: vec![voxy_scene::SceneObject {
                    id: voxy_scene::ObjectId("decal".into()),
                    parent: None,
                    name: "Decal".into(),
                    active: true,
                    translation: [0.0; 3],
                    precise_translation_bits: None,
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0; 3],
                    components: std::collections::BTreeMap::from([(
                        "game.decal-3d.v1".to_owned(),
                        serde_json::json!({
                            "size": [1.0, 1.0],
                            "color": [1.0, 1.0, 1.0, 1.0],
                            "lifetime": 5.0,
                            "fade": true,
                            "texture": texture
                        }),
                    )]),
                }],
            };
            assert_eq!(
                validate_document(&document).unwrap_err().to_string(),
                "invalid game.decal-3d.v1 descriptor"
            );
        }
        let valid = voxy_scene::SceneDocument::from_json(
            r#"{"version":1,"objects":[{"id":"d","parent":null,"name":"Decal","active":true,"translation":[0,0,0],"rotation":[0,0,0,1],"scale":[1,1,1],"components":{"game.decal-3d.v1":{"size":[1,1],"color":[1,1,1,1],"lifetime":5.0,"fade":true,"texture":"textures/burn.png"}}}]}"#,
        )
        .unwrap();
        assert!(validate_document(&valid).is_ok());
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "covers manifest/direct resolution, reload, fallback, eviction and key budget"
    )]
    #[ignore = "requires a physical GPU adapter"]
    fn editor_decal_texture_cache_loads_reloads_evicts_and_bounds() {
        let root = std::env::temp_dir().join(format!(
            "voxy-editor-decals-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("textures")).unwrap();
        std::fs::write(
            root.join("textures/burn.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/burn.png"
            ),
        )
        .unwrap();
        std::fs::write(
            root.join("textures/soot.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/soot.png"
            ),
        )
        .unwrap();
        std::fs::write(root.join("textures/broken.png"), b"not a png").unwrap();
        // 4097 px exceeds MAX_DECAL_TEXTURE_DIMENSION=4096 -> white fallback.
        std::fs::write(
            root.join("textures/oversized.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/browser-decals-exit-project/textures/oversized.png"
            ),
        )
        .unwrap();
        let project = AuthoringProject::new(&root, &crate::InputRecipe::Direct).unwrap();
        let instance = voxy_render::GraphicsOptions::default().create_instance();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let renderer = voxy_render::SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mut scene = voxy_scene::SceneGraph::new(4);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::Decal3D {
                    texture: Some("textures/burn.png".into()),
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: true,
                },
            )
            .unwrap();
        let mut cache = DecalTextures::default();
        cache
            .refresh(&renderer, &device, &queue, &project, &scene)
            .unwrap();
        assert!(cache.entries["textures/burn.png"].texture.is_some());
        assert_eq!(cache.entries["textures/burn.png"].bytes, 340);
        assert!(cache.entries["textures/burn.png"].fingerprint.is_some());
        let first = Arc::clone(cache.entries["textures/burn.png"].texture.as_ref().unwrap());
        // Unchanged frames reuse the cached handle without hashing or reading again.
        let unchanged = (cache.fingerprint_calls, cache.read_calls);
        cache
            .refresh(&renderer, &device, &queue, &project, &scene)
            .unwrap();
        assert_eq!((cache.fingerprint_calls, cache.read_calls), unchanged);
        assert!(Arc::ptr_eq(
            &first,
            cache.entries["textures/burn.png"].texture.as_ref().unwrap()
        ));
        // Replacing a texture asset file reloads it on the next refresh.
        std::fs::write(
            root.join("textures/burn.png"),
            include_bytes!(
                "../../../../docs/engine-status-2026-12-12/vmodel/decals/project/textures/soot.png"
            ),
        )
        .unwrap();
        let before_reload = (cache.fingerprint_calls, cache.read_calls);
        cache
            .refresh(&renderer, &device, &queue, &project, &scene)
            .unwrap();
        assert_eq!(
            (cache.fingerprint_calls, cache.read_calls),
            (before_reload.0 + 1, before_reload.1 + 1)
        );
        let second = Arc::clone(cache.entries["textures/burn.png"].texture.as_ref().unwrap());
        assert!(!Arc::ptr_eq(&first, &second));
        let white = renderer
            .upload_texture(&device, &queue, 1, 1, &[255; 4])
            .unwrap();
        assert!(std::ptr::eq(
            cache.texture(Some("textures/burn.png"), &white),
            second.as_ref()
        ));
        // Invalid bytes and missing files remain white-fallback entries.
        scene
            .insert_component(
                owner,
                voxy_gameplay::Decal3D {
                    texture: Some("textures/broken.png".into()),
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: true,
                },
            )
            .unwrap();
        cache
            .refresh(&renderer, &device, &queue, &project, &scene)
            .unwrap();
        assert!(cache.entries["textures/broken.png"].texture.is_none());
        assert_eq!(cache.entries["textures/broken.png"].bytes, 0);
        assert!(cache.entries["textures/broken.png"].fingerprint.is_some());
        // Invalid images are cached without retrying fingerprint/read each frame.
        let invalid_loaded = (cache.fingerprint_calls, cache.read_calls);
        cache
            .refresh(&renderer, &device, &queue, &project, &scene)
            .unwrap();
        assert_eq!((cache.fingerprint_calls, cache.read_calls), invalid_loaded);
        assert!(std::ptr::eq(
            cache.texture(Some("textures/burn.png"), &white),
            std::ptr::from_ref(&white)
        ));
        assert!(std::ptr::eq(
            cache.texture(Some("textures/broken.png"), &white),
            std::ptr::from_ref(&white)
        ));
        // Oversized dimensions are decoded lazily to a cached white fallback.
        scene
            .insert_component(
                owner,
                voxy_gameplay::Decal3D {
                    texture: Some("textures/oversized.png".into()),
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: true,
                },
            )
            .unwrap();
        let before_oversized = (cache.fingerprint_calls, cache.read_calls);
        cache
            .refresh(&renderer, &device, &queue, &project, &scene)
            .unwrap();
        assert!(!cache.entries.contains_key("textures/broken.png"));
        assert!(cache.entries["textures/oversized.png"].texture.is_none());
        assert_eq!(cache.entries["textures/oversized.png"].bytes, 0);
        assert!(
            cache.entries["textures/oversized.png"]
                .fingerprint
                .is_some()
        );
        assert_eq!(
            (cache.fingerprint_calls, cache.read_calls),
            (before_oversized.0 + 1, before_oversized.1 + 1)
        );
        let oversized_loaded = (cache.fingerprint_calls, cache.read_calls);
        cache
            .refresh(&renderer, &device, &queue, &project, &scene)
            .unwrap();
        assert_eq!(
            (cache.fingerprint_calls, cache.read_calls),
            oversized_loaded
        );
        assert!(std::ptr::eq(
            cache.texture(Some("textures/oversized.png"), &white),
            std::ptr::from_ref(&white)
        ));
        // Changing the referenced key evicts the previous texture entry.
        scene
            .insert_component(
                owner,
                voxy_gameplay::Decal3D {
                    texture: Some("textures/missing.png".into()),
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: true,
                },
            )
            .unwrap();
        let before_missing = (cache.fingerprint_calls, cache.read_calls);
        cache
            .refresh(&renderer, &device, &queue, &project, &scene)
            .unwrap();
        assert!(!cache.entries.contains_key("textures/burn.png"));
        assert!(!cache.entries.contains_key("textures/broken.png"));
        assert!(!cache.entries.contains_key("textures/oversized.png"));
        assert!(cache.entries["textures/missing.png"].texture.is_none());
        assert!(cache.entries["textures/missing.png"].fingerprint.is_none());
        assert_eq!((cache.fingerprint_calls, cache.read_calls), before_missing);
        cache
            .refresh(&renderer, &device, &queue, &project, &scene)
            .unwrap();
        assert_eq!((cache.fingerprint_calls, cache.read_calls), before_missing);
        // More distinct keys than the scene budget rejects before any read.
        let mut too_many = voxy_scene::SceneGraph::new(70);
        for index in 0..=voxy_gameplay::MAX_DECAL_TEXTURES {
            let node = too_many
                .spawn(None, voxy_scene::Transform::default())
                .unwrap();
            too_many
                .insert_component(
                    node,
                    voxy_gameplay::Decal3D {
                        texture: Some(format!("texture-{index}")),
                        size: [1.0; 2],
                        color: [1.0; 4],
                        lifetime: None,
                        fade: true,
                    },
                )
                .unwrap();
        }
        assert_eq!(
            cache
                .refresh(&renderer, &device, &queue, &project, &too_many)
                .unwrap_err()
                .to_string(),
            "decal texture count budget exceeded"
        );
        // Manifest-backed projects resolve logical asset keys to source paths.
        std::fs::write(
            root.join("assets.json"),
            br#"{"version":1,"assets":[{"asset":"decal-burn","source":"textures/burn.png"}]}"#,
        )
        .unwrap();
        let manifest_project = AuthoringProject::new(
            &root,
            &crate::InputRecipe::Manifest(AssetId("assets.json".into())),
        )
        .unwrap();
        let mut manifest_scene = voxy_scene::SceneGraph::new(2);
        let node = manifest_scene
            .spawn(None, voxy_scene::Transform::default())
            .unwrap();
        manifest_scene
            .insert_component(
                node,
                voxy_gameplay::Decal3D {
                    texture: Some("decal-burn".into()),
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: true,
                },
            )
            .unwrap();
        let mut manifest_cache = DecalTextures::default();
        manifest_cache
            .refresh(
                &renderer,
                &device,
                &queue,
                &manifest_project,
                &manifest_scene,
            )
            .unwrap();
        assert!(manifest_cache.entries["decal-burn"].texture.is_some());
        assert_eq!(manifest_cache.entries["decal-burn"].bytes, 340);
        assert_eq!(
            manifest_cache.entries["decal-burn"].source,
            "textures/burn.png"
        );
        let manifest_unchanged = (manifest_cache.fingerprint_calls, manifest_cache.read_calls);
        manifest_cache
            .refresh(
                &renderer,
                &device,
                &queue,
                &manifest_project,
                &manifest_scene,
            )
            .unwrap();
        assert_eq!(
            (manifest_cache.fingerprint_calls, manifest_cache.read_calls),
            manifest_unchanged
        );
        // A changed manifest is re-read once, and its new mapping resolves.
        std::fs::write(
            root.join("assets.json"),
            br#"{"version":1,"assets":[{"asset":"decal-burn","source":"textures/burn.png"},{"asset":"decal-soot","source":"textures/soot.png"}]}"#,
        )
        .unwrap();
        let soot_node = manifest_scene
            .spawn(None, voxy_scene::Transform::default())
            .unwrap();
        manifest_scene
            .insert_component(
                soot_node,
                voxy_gameplay::Decal3D {
                    texture: Some("decal-soot".into()),
                    size: [1.0; 2],
                    color: [1.0; 4],
                    lifetime: None,
                    fade: true,
                },
            )
            .unwrap();
        let before_manifest_change = (manifest_cache.fingerprint_calls, manifest_cache.read_calls);
        manifest_cache
            .refresh(
                &renderer,
                &device,
                &queue,
                &manifest_project,
                &manifest_scene,
            )
            .unwrap();
        assert_eq!(
            (manifest_cache.fingerprint_calls, manifest_cache.read_calls),
            (before_manifest_change.0 + 2, before_manifest_change.1 + 2)
        );
        assert!(manifest_cache.entries["decal-soot"].texture.is_some());
        let manifest_refreshed = (manifest_cache.fingerprint_calls, manifest_cache.read_calls);
        manifest_cache
            .refresh(
                &renderer,
                &device,
                &queue,
                &manifest_project,
                &manifest_scene,
            )
            .unwrap();
        assert_eq!(
            (manifest_cache.fingerprint_calls, manifest_cache.read_calls),
            manifest_refreshed
        );
        // Two 8x8 textures cost 340 mip-chain bytes each; a reduced budget
        // rejects the cross-texture total before replacing entries.
        manifest_cache.byte_budget = Some(600);
        assert_eq!(
            manifest_cache
                .refresh(
                    &renderer,
                    &device,
                    &queue,
                    &manifest_project,
                    &manifest_scene,
                )
                .unwrap_err()
                .to_string(),
            "decal texture byte budget exceeded"
        );
        assert!(manifest_cache.entries["decal-burn"].texture.is_some());
        assert!(manifest_cache.entries["decal-soot"].texture.is_some());
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn decal_mip_chain_bytes_cover_base_and_mip_levels() {
        assert_eq!(decal_mip_chain_bytes(1, 1), 4);
        assert_eq!(decal_mip_chain_bytes(2, 1), 12);
        assert_eq!(decal_mip_chain_bytes(8, 8), 340);
        assert_eq!(decal_mip_chain_bytes(4096, 4096), 89_478_484);
    }
}
