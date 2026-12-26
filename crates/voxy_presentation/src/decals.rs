//! World-space decal quads and their texture-coalesced draw order.
use crate::{Cached, PresentationError, TexturedMesh};
use glam::{Mat4, Vec3};
use std::collections::BTreeSet;
use voxy_gameplay::{Decal3D, SceneDecals, TriggerDecal3D};
use voxy_render::{
    DrawTransform, SceneDepthMode, SceneDraw, SceneGeometry, SceneMesh, SceneRenderer,
    SceneTexture, SceneVertex,
};
use voxy_scene::SceneGraph;

/// Corners of a unit decal in drawing order.
const CORNERS: [(f32, f32); 4] = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];

/// One visible decal placed in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct DecalQuad {
    texture: Option<String>,
    /// World origin of the owning node, the distance sort key.
    origin: Vec3,
    normal: [f32; 3],
    vertices: [SceneVertex; 4],
}

impl DecalQuad {
    /// Places `decal` with its owner's world matrix. `alpha` is the live fade.
    #[must_use]
    pub fn new(world: Mat4, decal: &Decal3D, alpha: f32) -> Self {
        let [red, green, blue, opacity] = decal.color;
        Self {
            texture: decal.texture.clone(),
            origin: world.w_axis.truncate(),
            normal: world
                .transform_vector3(Vec3::Z)
                .normalize_or_zero()
                .to_array(),
            vertices: CORNERS.map(|(x, y)| SceneVertex {
                position: world
                    .transform_point3(Vec3::new(x * decal.size[0], y * decal.size[1], 0.001))
                    .to_array(),
                uv: [x + 0.5, 0.5 - y],
                color: [red, green, blue, opacity * alpha],
            }),
        }
    }
}

/// Every live decal that is still visible.
///
/// # Errors
/// Fails for a decal outside its codec bounds or a node the graph rejects.
pub fn scene_decal_quads(
    graph: &SceneGraph,
    decals: &SceneDecals,
) -> Result<Vec<DecalQuad>, PresentationError> {
    let mut quads = Vec::new();
    for owner in decals.owners() {
        let Some(decal) = graph.component::<Decal3D>(owner)? else {
            continue;
        };
        if !decal.valid() {
            return Err(PresentationError::InvalidDecal);
        }
        let alpha = decals.alpha(owner);
        if alpha > 0.0 {
            quads.push(DecalQuad::new(graph.world_matrix(owner)?, decal, alpha));
        }
    }
    Ok(quads)
}

/// Orders decals far to near from `eye`. Without an eye the order stays.
pub fn sort_decals(quads: &mut [DecalQuad], eye: Option<Vec3>) {
    if let Some(eye) = eye {
        let distance = |quad: &DecalQuad| quad.origin.distance_squared(eye);
        quads.sort_by(|left, right| distance(right).total_cmp(&distance(left)));
    }
}

/// Merges neighbours that share a texture key, in the given order. The key
/// stays raw, so a missing texture cannot change the order.
///
/// # Errors
/// Fails when the renderer rejects the geometry.
pub fn decal_batches(quads: &[DecalQuad]) -> Result<Vec<TexturedMesh>, PresentationError> {
    quads
        .chunk_by(|left, right| left.texture == right.texture)
        .map(|run| {
            let mut vertices = Vec::with_capacity(run.len() * 4);
            let mut normals = Vec::with_capacity(run.len() * 4);
            let mut indices = Vec::with_capacity(run.len() * 6);
            for quad in run {
                let base =
                    u32::try_from(vertices.len()).map_err(|_| PresentationError::VertexBudget)?;
                vertices.extend_from_slice(&quad.vertices);
                normals.extend_from_slice(&[quad.normal; 4]);
                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
            Ok(TexturedMesh {
                texture: run[0].texture.clone(),
                mesh: SceneMesh::new(vertices, indices)?.with_normals(normals)?,
            })
        })
        .collect()
}

/// The decals of one view on the GPU. They are uploaded again only when a decal
/// changes or the camera changes their order.
#[derive(Debug, Default)]
pub struct DecalPass {
    groups: Cached<Vec<DecalQuad>, Vec<DecalGroup>>,
    transform: Option<DrawTransform>,
}

/// Uploaded decals that draw with one texture.
#[derive(Debug)]
struct DecalGroup {
    texture: Option<String>,
    geometry: SceneGeometry,
}

impl DecalPass {
    /// Takes the decals of this frame, seen from `eye`.
    ///
    /// # Errors
    /// Fails when the renderer rejects or cannot store the geometry. The
    /// previous decals then stay, and the next call tries again.
    pub fn update(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        mut quads: Vec<DecalQuad>,
        eye: Option<Vec3>,
    ) -> Result<(), PresentationError> {
        sort_decals(&mut quads, eye);
        self.groups.update(quads, |quads| {
            let upload = |batch: TexturedMesh| {
                let mut geometry = renderer.upload_mesh(device, &batch.mesh)?;
                geometry.set_depth_mode(SceneDepthMode::Transparent);
                Ok(DecalGroup {
                    texture: batch.texture,
                    geometry,
                })
            };
            decal_batches(quads)?.into_iter().map(upload).collect()
        })
    }

    /// Sets the camera of this frame. Costs nothing without decals.
    ///
    /// # Errors
    /// Fails for a matrix that is not finite.
    pub fn update_camera(
        &mut self,
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view_projection: Mat4,
    ) -> Result<(), PresentationError> {
        if self.groups.get().is_none_or(Vec::is_empty) {
            return Ok(());
        }
        let transform = match &mut self.transform {
            Some(transform) => transform,
            empty => empty.insert(renderer.create_transform(device, Mat4::IDENTITY)?.into()),
        };
        Ok(transform.update_camera(queue, view_projection)?)
    }

    /// World draws in painter order. `texture` finds the image of a key.
    pub fn draws<'a>(
        &'a self,
        texture: impl Fn(Option<&str>) -> &'a SceneTexture,
    ) -> impl Iterator<Item = SceneDraw<'a>> {
        let groups = self.groups.get().into_iter().flatten();
        groups.filter_map(move |group| {
            Some(SceneDraw {
                geometry: &group.geometry,
                texture: texture(group.texture.as_deref()),
                transform: self.transform.as_ref()?.uniform(),
                overlay: false,
            })
        })
    }
}

/// Texture keys of every decal and trigger decal template in the scene, so a
/// triggered decal already has its texture when it appears.
#[must_use]
pub fn decal_texture_keys(graph: &SceneGraph) -> BTreeSet<String> {
    let live = graph
        .components::<Decal3D>()
        .filter_map(|(_, decal)| decal.texture.clone());
    let templates = graph
        .components::<TriggerDecal3D>()
        .filter_map(|(_, trigger)| trigger.decal.texture.clone());
    live.chain(templates).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_scene::Transform;

    const EYE: Vec3 = Vec3::new(0.0, 0.0, 10.0);

    fn decal(texture: Option<&str>) -> Decal3D {
        Decal3D {
            texture: texture.map(str::to_owned),
            size: [2.0, 1.0],
            color: [0.5, 0.25, 0.75, 0.8],
            lifetime: None,
            fade: true,
        }
    }

    fn scene(decals: &[(Option<&str>, f32)]) -> SceneGraph {
        let mut scene = SceneGraph::new(8);
        for (texture, z) in decals {
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(0.0, 0.0, *z),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene.insert_component(owner, decal(*texture)).unwrap();
        }
        scene
    }

    fn batches(decals: &[(Option<&str>, f32)], eye: Option<Vec3>) -> Vec<TexturedMesh> {
        let scene = scene(decals);
        let live = SceneDecals::build(&scene).unwrap();
        let mut quads = scene_decal_quads(&scene, &live).unwrap();
        sort_decals(&mut quads, eye);
        decal_batches(&quads).unwrap()
    }

    fn depths(batch: &TexturedMesh) -> Vec<f32> {
        batch
            .mesh
            .vertices()
            .chunks(4)
            .map(|quad| (quad[0].position[2] * 1_000.0).round() / 1_000.0)
            .collect()
    }

    #[test]
    fn neighbours_with_one_texture_merge_in_far_to_near_order() {
        let batches = batches(
            &[(None, 5.0), (Some("a"), 2.0), (Some("a"), 1.0)],
            Some(EYE),
        );
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].texture.as_deref(), Some("a"));
        assert_eq!(batches[1].texture, None);
        assert_eq!(depths(&batches[0]), [1.001, 2.001]);
        assert_eq!(depths(&batches[1]), [5.001]);
        let mesh = &batches[0].mesh;
        assert_eq!(mesh.vertices()[0].uv, [0.0, 1.0]);
        assert_eq!(mesh.vertices()[0].color, [0.5, 0.25, 0.75, 0.8]);
        assert_eq!(mesh.authored_normals().unwrap(), [[0.0, 0.0, 1.0]; 8]);
        assert_eq!(mesh.indices(), [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
    }

    #[test]
    fn interleaved_textures_split_without_reordering() {
        let batches = batches(
            &[(Some("a"), 1.0), (Some("b"), 2.0), (Some("a"), 3.0)],
            Some(EYE),
        );
        let keys: Vec<_> = batches.iter().map(|b| b.texture.as_deref()).collect();
        assert_eq!(keys, [Some("a"), Some("b"), Some("a")]);
        assert_eq!(depths(&batches[1]), [2.001]);
    }

    #[test]
    fn without_an_eye_the_scene_order_is_kept() {
        let batches = batches(&[(None, 5.0), (None, 1.0), (None, 3.0)], None);
        assert_eq!(batches.len(), 1);
        assert_eq!(depths(&batches[0]), [5.001, 1.001, 3.001]);
    }

    #[test]
    fn a_pass_uploads_only_changed_decals_or_a_new_order() {
        let (device, queue) = wgpu::Device::noop(&Default::default());
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let white = renderer
            .upload_texture(&device, &queue, 1, 1, &[255; 4])
            .unwrap();
        let mut pass = DecalPass::default();
        // The uploads in use, and the texture keys in drawing order.
        let mut frame = |quads: &[DecalQuad], z: f32| {
            let eye = Some(Vec3::new(0.0, 0.0, z));
            pass.update(&renderer, &device, quads.to_vec(), eye)
                .unwrap();
            pass.update_camera(&renderer, &device, &queue, Mat4::IDENTITY)
                .unwrap();
            let keys = std::cell::RefCell::new(Vec::new());
            let draws = pass.draws(|key| {
                keys.borrow_mut().push(key.map(str::to_owned));
                &white
            });
            for draw in draws {
                assert_eq!(draw.geometry.depth_mode(), SceneDepthMode::Transparent);
                assert!(!draw.overlay);
            }
            (pass.groups.get().unwrap().as_ptr(), keys.into_inner())
        };
        let at = |texture, z, alpha| {
            let world = Mat4::from_translation(Vec3::new(0.0, 0.0, z));
            DecalQuad::new(world, &decal(Some(texture)), alpha)
        };
        let key = |key: &str| Some(key.to_owned());
        assert_eq!(frame(&[], 9.0).1, []);
        let quads = [at("a", 1.0, 1.0), at("b", 2.0, 1.0)];
        let first = frame(&quads, 9.0);
        assert_eq!(first.1, [key("a"), key("b")]);
        assert_eq!(frame(&quads, 9.0), first, "the same frame");
        assert_eq!(frame(&quads, 5.0), first, "the order stays");
        let behind = frame(&quads, -9.0);
        assert_ne!(behind.0, first.0);
        assert_eq!(behind.1, [key("b"), key("a")]);
        let faded = frame(&[at("a", 1.0, 0.5), quads[1].clone()], -9.0);
        assert_ne!(faded.0, behind.0);
        assert_eq!(frame(&[], -9.0).1, [], "the last decal is gone");
    }

    #[test]
    fn a_rejected_decal_keeps_the_previous_ones_and_is_tried_again() {
        let (device, _) = wgpu::Device::noop(&Default::default());
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let mut pass = DecalPass::default();
        let good = DecalQuad::new(Mat4::IDENTITY, &decal(None), 1.0);
        let bad = DecalQuad::new(Mat4::IDENTITY, &decal(None), f32::NAN);
        let mut update = |quad: &DecalQuad| {
            let result = pass.update(&renderer, &device, vec![quad.clone()], None);
            (result.is_ok(), pass.groups.get().unwrap().as_ptr())
        };
        let first = update(&good);
        assert_eq!(update(&bad), (false, first.1));
        assert_eq!(update(&bad), (false, first.1));
        assert_eq!(update(&good), first);
    }

    #[test]
    fn fade_scales_opacity_only() {
        let quad = DecalQuad::new(Mat4::IDENTITY, &decal(None), 0.5);
        assert_eq!(quad.vertices[0].color, [0.5, 0.25, 0.75, 0.4]);
    }

    #[test]
    fn an_invalid_live_decal_is_rejected() {
        let mut scene = scene(&[(None, 1.0)]);
        let live = SceneDecals::build(&scene).unwrap();
        let owner = live.owners().next().unwrap();
        let broken = Decal3D {
            size: [0.0, 1.0],
            ..decal(None)
        };
        scene.insert_component(owner, broken).unwrap();
        assert_eq!(
            scene_decal_quads(&scene, &live).unwrap_err().to_string(),
            "invalid game.decal-3d.v1 descriptor"
        );
    }

    #[test]
    fn texture_keys_include_trigger_templates() {
        let mut scene = scene(&[(Some("body"), 0.0), (None, 0.0)]);
        let trigger = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                trigger,
                TriggerDecal3D {
                    decal: decal(Some("trigger")),
                    despawn_on_exit: true,
                },
            )
            .unwrap();
        let keys: Vec<_> = decal_texture_keys(&scene).into_iter().collect();
        assert_eq!(keys, ["body", "trigger"]);
    }
}
