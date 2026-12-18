//! Editor-free GPU scene/UI renderer and PNG offscreen capture for `voxy_player`.

use super::loader::{
    StandaloneLight, StandaloneMaterial, load_optional_model_sidecar, lod::StaticLodAsset,
};
use super::runtime::StandaloneRuntime;
use glam::{Mat4, Vec2, Vec3};
#[path = "render/lod.rs"]
mod lod;
#[path = "render/offscreen.rs"]
mod offscreen;
pub use offscreen::{OffscreenRenderer, capture_offscreen_png};
#[cfg(test)]
#[path = "render/animation_reference.rs"]
mod animation_reference;
#[path = "render/decal.rs"]
mod decal;
#[path = "render/draw_transform.rs"]
mod draw_transform;
use draw_transform::DrawTransform;
#[path = "render/fog.rs"]
mod fog;
#[path = "render/particle_mesh.rs"]
mod particle_mesh;
#[path = "render/skin.rs"]
mod skin;
#[path = "render/text_overlay.rs"]
mod text_overlay;
#[path = "render/ui_cache.rs"]
mod ui_cache;
#[path = "render/ui_images.rs"]
mod ui_images;

use lod::{
    DEFAULT_GEOMETRY_BUDGET_BYTES, LodViewKey, PRIMARY_VIEW, SECONDARY_VIEW, UploadedGeometry,
    configured_geometry_budget, upload_static_lod,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;
use voxy_assets::{AssetId, AssetLocations, AssetSourceProvider, SourcePath};
use voxy_gameplay::{UiControl, append_focus_ring, control_overlay_rects, prepare_ui_text};
use voxy_model::{ImportedGltf, ModelAsset, ModelGeometry};
#[cfg(test)]
use voxy_render::SceneVertex;
use voxy_render::{
    ObjAsset, ObjLimits, OrbitView, RenderOutcome, SceneCamera, SceneDraw, SceneGeometry,
    SceneLodHistory, SceneMesh, SceneProjection, SceneRenderer, SceneTexture, SceneTransform,
    UiTextDraw,
};

pub use voxy_render::LAMBERT_SCENE_SHADER as STANDALONE_MATERIAL_WGSL;

use voxy_scene::NodeId;

type ModelKey = (String, Option<u32>);

#[derive(Debug)]
struct UploadedPart {
    local: Mat4,
    geometry: UploadedGeometry,
    texture: Option<Arc<SceneTexture>>,
}

#[derive(Debug)]
struct UploadedModel {
    parts: Vec<UploadedPart>,
    animated: Option<Arc<ModelAsset>>,
    animated_textures: Vec<Option<Arc<SceneTexture>>>,
    skinned_lod: Option<Arc<voxy_render::SkinnedLodMesh>>,
}

#[derive(Debug)]
struct DrawSlot {
    owner: NodeId,
    asset: (String, Option<u32>),
    transforms: Vec<DrawTransform>,
    secondary: Vec<DrawTransform>,
    animation_transform: DrawTransform,
    animation_secondary: DrawTransform,
}

use voxy_gameplay::{UiElement, UiElementSnapshot, UiText};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Notice {
    pub message: &'static str,
    pub failed: bool,
}

/// Render-only labels never take input or become part of a saved scene.
pub fn overlay_line(
    owner: voxy_scene::NodeId,
    rect: [f32; 4],
    line: String,
    text_size: f32,
    color: [f32; 4],
    text_align: voxy_gameplay::UiTextAlign,
) -> UiElementSnapshot {
    UiElementSnapshot {
        owner,
        descriptor: UiElement {
            origin: [0.0; 2],
            size: [1.0; 2],
            color,
            layer: 100,
            enabled: true,
            action: None,
            text: Some(UiText {
                font: super::runtime::OVERLAY_FONT.to_owned(),
                content: line,
                size: text_size,
                color: [1.0; 4],
            }),
        },
        image: None,
        control: None,
        control_state: None,
        accessibility: None,
        text_input: None,
        text_input_placeholder_active: false,
        text_shadow: None,
        text_outline: None,
        text_spacing: None,
        text_best_fit: None,
        text_overflow: None,
        aspect_ratio_fitter: None,
        rich_text: None,
        text_align,
        text_valign: voxy_gameplay::UiTextVAlign::Center,
        rect,
        clip: Some(rect),
        scroll: [0.0; 2],
        zoom: 1.0,
        scrollable: false,
        enabled: true,
        group_alpha: 1.0,
        interactable: true,
        blocks_raycasts: true,
        selected: None,
    }
}

pub struct StandaloneGraphics {
    pub renderer: SceneRenderer,
    fog: Option<fog::State>,
    shadow: Option<std::sync::Arc<voxy_render::ShadowMap>>,
    white_texture: SceneTexture,
    models: BTreeMap<ModelKey, UploadedModel>,
    slots: Vec<DrawSlot>,
    lod_history: BTreeMap<LodViewKey, SceneLodHistory>,
    geometry_budget: Option<u64>,
    ui_geometry: Option<SceneGeometry>,
    ui_text_draws: Vec<UiTextOverlayLayer>,
    ui_cache: ui_cache::UiCache,
    ui_image_textures: ui_images::UiImageTextures,
    pub(crate) ui_viewport: Option<Vec2>,
    pub(crate) ui_matrix: Mat4,
    notice: Option<ui_cache::NoticeDraw>,
    ui_transform: SceneTransform,
    decal_geometries: Vec<decal::UploadedDecal>,
    decal_geometries_secondary: Vec<decal::UploadedDecal>,
    decal_textures: decal::DecalTextures,
    skins: skin::Skins,

    decal_transform: SceneTransform,
    decal_transform_secondary: SceneTransform,
    loaded_scene: Option<voxy_scene::SceneId>,
}

/// One painter-ordered UI text overlay layer. Glyph passes sample the shaped
/// atlas texture; rich-text underline/strikethrough quads are untextured and
/// paint through the white fallback after their label's main pass.
pub(super) enum UiTextOverlayLayer {
    Text(UiTextDraw),
    Quads(SceneGeometry),
}

impl std::fmt::Debug for StandaloneGraphics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StandaloneGraphics")
            .field("models", &self.models.len())
            .field("draw_slots", &self.slots.len())
            .field("lod_history", &self.lod_history.len())
            .field(
                "geometry_budget",
                &self
                    .geometry_budget
                    .unwrap_or(DEFAULT_GEOMETRY_BUDGET_BYTES),
            )
            .field("loaded_scene", &self.loaded_scene)
            .finish_non_exhaustive()
    }
}

impl StandaloneGraphics {
    /// Keep both profiling boundaries around draw preparation. Acquiring
    /// the surface and encoding either scene path comes after them.
    pub fn present(
        &mut self,
        surface: &mut voxy_render::SceneSurface,
        runtime: &mut StandaloneRuntime,
        size: [u32; 2],
        mut timing: Option<voxy_render::FrameTimestamps<'_>>,
    ) -> Result<(RenderOutcome, Instant, Instant), String> {
        let device = surface.device().clone();
        let queue = surface.queue().clone();
        let updated = Instant::now();
        let (renderer, world_draws, secondary_draws, overlays, secondary_viewport, fog) =
            self.prepare_draws(&device, &queue, runtime, size, &mut timing)?;
        let views = scene_views(&world_draws, &secondary_draws, secondary_viewport, size);
        let prepared = Instant::now();
        let outcome = if let Some(mut fog) = fog.fog {
            let outcome = surface
                .render_custom(|encoder, output| {
                    fog.encode(timing, encoder, output, renderer, &views, &overlays)
                })
                .map_err(|e| e.to_string())?;
            if outcome == RenderOutcome::Presented {
                fog.submitted(&queue);
            }
            outcome
        } else {
            surface
                .render_scene_views_with_shadows(
                    renderer,
                    &views,
                    &overlays,
                    fog.direct.as_slice(),
                    timing,
                )
                .map_err(|e| e.to_string())?
        };
        Ok((outcome, updated, prepared))
    }

    pub fn build(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut renderer: SceneRenderer,
        runtime: &StandaloneRuntime,
    ) -> Result<Self, String> {
        pollster::block_on(renderer.reload_shader(device, STANDALONE_MATERIAL_WGSL))
            .map_err(|e| e.to_string())?;
        let white_texture = renderer
            .upload_texture(device, queue, 1, 1, &[255; 4])
            .map_err(|e| e.to_string())?;
        let ui_transform = renderer
            .create_transform(device, Mat4::IDENTITY)
            .map_err(|e| e.to_string())?;
        let decal_transform = renderer
            .create_transform(device, Mat4::IDENTITY)
            .map_err(|e| e.to_string())?;
        let decal_transform_secondary = renderer
            .create_transform(device, Mat4::IDENTITY)
            .map_err(|e| e.to_string())?;
        let mut gfx = Self {
            renderer,
            fog: None,
            shadow: None,
            white_texture,
            models: BTreeMap::new(),
            slots: Vec::new(),
            lod_history: BTreeMap::new(),
            geometry_budget: None,
            ui_geometry: None,
            ui_text_draws: Vec::new(),
            ui_cache: ui_cache::UiCache::default(),
            ui_image_textures: ui_images::UiImageTextures::default(),
            ui_viewport: None,
            ui_matrix: Mat4::IDENTITY,
            notice: None,
            ui_transform,
            decal_geometries: Vec::new(),
            decal_geometries_secondary: Vec::new(),
            decal_textures: Default::default(),
            skins: Default::default(),

            decal_transform,
            decal_transform_secondary,
            loaded_scene: None,
        };
        gfx.sync_scene(device, queue, runtime)?;
        Ok(gfx)
    }

    pub fn sync_scene(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        runtime: &StandaloneRuntime,
    ) -> Result<(), String> {
        // Restart and same-path save restore allocate fresh node handles.
        // The path alone cannot identify the graph or the bound mesh owners.
        let graph = &runtime.project.loaded.graph;
        if self.loaded_scene == Some(graph.identity())
            && graph
                .components::<String>()
                .map(|(owner, id)| (owner, id, model_part(graph, owner)))
                .eq(self
                    .slots
                    .iter()
                    .map(|slot| (slot.owner, &slot.asset.0, slot.asset.1)))
        {
            return Ok(());
        }
        self.loaded_scene = None;
        self.models.clear();
        self.slots.clear();
        self.lod_history.clear();

        self.skins = Default::default();
        self.ui_text_draws.clear();
        self.ui_geometry = None;
        self.ui_cache = ui_cache::UiCache::default();
        self.ui_image_textures = ui_images::UiImageTextures::default();
        for (owner, model_id) in graph.components::<String>() {
            let part = model_part(graph, owner);
            // Expanded-hierarchy containers (`u32::MAX`) own children that draw
            // individual parts; the container itself has no geometry.
            if part == Some(u32::MAX) {
                continue;
            }
            let key = (model_id.clone(), part);
            if !self.models.contains_key(&key) {
                let uploaded = upload_project_model(
                    &runtime.project.provider,
                    &runtime.project.assets,
                    runtime.models.get(model_id),
                    runtime.models.static_lod(model_id),
                    &key,
                    &self.renderer,
                    device,
                    queue,
                )?;
                self.models.insert(key.clone(), uploaded);
            }
            let part_count = self.models[&key].parts.len();
            let mut transforms = Vec::with_capacity(part_count);
            let mut secondary = Vec::with_capacity(part_count);
            for _ in 0..part_count {
                transforms.push(
                    self.renderer
                        .create_transform(device, Mat4::IDENTITY)
                        .map_err(|e| e.to_string())?
                        .into(),
                );
                secondary.push(
                    self.renderer
                        .create_transform(device, Mat4::IDENTITY)
                        .map_err(|e| e.to_string())?
                        .into(),
                );
            }
            self.slots.push(DrawSlot {
                owner,
                asset: key,
                transforms,
                secondary,
                animation_transform: self
                    .renderer
                    .create_transform(device, Mat4::IDENTITY)
                    .map_err(|e| e.to_string())?
                    .into(),
                animation_secondary: self
                    .renderer
                    .create_transform(device, Mat4::IDENTITY)
                    .map_err(|e| e.to_string())?
                    .into(),
            });
        }
        self.skins = skin::Skins::build(&self.renderer, &self.slots, &self.models)?;
        if self.geometry_budget.is_none() && self.models.values().any(UploadedModel::has_lod) {
            self.geometry_budget = Some(configured_geometry_budget()?);
        }
        self.loaded_scene = Some(graph.identity());
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "draw assembly is one ordered GPU publication pipeline"
    )]
    fn prepare_draws<'a>(
        &'a mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        runtime: &mut StandaloneRuntime,
        size: [u32; 2],
        timing: &mut Option<voxy_render::FrameTimestamps<'_>>,
    ) -> Result<
        (
            &'a SceneRenderer,
            Vec<SceneDraw<'a>>,
            Vec<SceneDraw<'a>>,
            Vec<SceneDraw<'a>>,
            Option<[u32; 4]>,
            fog::Passes<'a>,
        ),
        String,
    > {
        self.sync_scene(device, queue, runtime)?;
        let viewport = self
            .ui_viewport
            .unwrap_or_else(|| Vec2::new(size[0].max(1) as f32, size[1].max(1) as f32));
        let setup = prepare_view_setup(runtime, size)?;
        let vp = setup.primary_vp;
        let secondary_vp = setup.secondary_vp;
        let light = StandaloneLight::active(&runtime.project.loaded.graph).map(|(_, l)| l);
        if light.is_some_and(|l| !l.valid()) {
            return Err("invalid presentation light".into());
        }
        if let Err(error) = self.update_ui_text_draws(device, queue, runtime, viewport) {
            eprintln!("voxy_player: UI text overlay unavailable: {error}");
            self.ui_text_draws.clear();
            self.ui_cache.clear_text();
        }
        if let Err(error) = self.update_ui_images(device, queue, runtime, viewport) {
            eprintln!("voxy_player: UI image overlay unavailable: {error}");
            self.ui_cache.images = None;
            self.ui_cache.particle_images = None;
        }
        self.update_ui_geometry(device, runtime, viewport)?;
        runtime.render_worlds.clear();
        let views = lod::lod_views(&setup);
        let worlds = lod::scene_worlds(runtime, &self.slots)?;
        self.reconcile_lod(device, &worlds, &views)?;
        let mut world_draws = Vec::new();
        let mut secondary_draws = Vec::new();
        let mut fog = fog::prepare(
            &mut self.fog,
            &mut self.shadow,
            device,
            &mut self.renderer,
            runtime,
            &setup,
            size,
        )?;
        let graph = &runtime.project.loaded.graph;
        self.skins.prepare(
            &self.renderer,
            device,
            queue,
            skin::Scene {
                slots: &self.slots,
                models: &self.models,
                graph,
                animations: &runtime.animations,
            },
            timing,
        )?;
        self.skins
            .select_lod(&self.renderer, device, &worlds, &views)?;
        for (slot_index, slot) in self.slots.iter_mut().enumerate() {
            let Some(node_world) = worlds.get(slot_index).copied().flatten() else {
                continue;
            };
            let mat = graph
                .component::<StandaloneMaterial>(slot.owner)
                .ok()
                .flatten()
                .copied()
                .unwrap_or_default();
            if !mat.valid() {
                return Err("invalid presentation material".into());
            }
            let light_vec = mat.direct_light(light);
            let light_color = mat.light_color(light);
            let casts = fog.casts(graph, slot.owner)?;
            let model = &self.models[&slot.asset];
            if let Some(animated) = &model.animated {
                let primary = slot.animation_transform.prepare(
                    queue,
                    vp * node_world,
                    node_world,
                    mat.tint,
                    light_vec,
                    light_color,
                )?;
                let secondary = secondary_vp
                    .map(|vp| {
                        slot.animation_secondary.prepare(
                            queue,
                            vp * node_world,
                            node_world,
                            mat.tint,
                            light_vec,
                            light_color,
                        )
                    })
                    .transpose()?;
                for primitive in 0..animated.primitives.len() {
                    let geometry =
                        self.skins
                            .geometry_for_view(slot_index, primitive, PRIMARY_VIEW)?;
                    let texture = model.animated_textures[primitive]
                        .as_deref()
                        .unwrap_or(&self.white_texture);
                    if casts {
                        fog.add_caster(geometry, node_world)?;
                    }
                    world_draws.push(SceneDraw {
                        geometry,
                        texture,
                        transform: primary,
                        overlay: false,
                    });
                    if let Some(transform) = secondary {
                        let secondary_geometry =
                            self.skins
                                .geometry_for_view(slot_index, primitive, SECONDARY_VIEW)?;
                        secondary_draws.push(SceneDraw {
                            geometry: secondary_geometry,
                            texture,
                            transform,
                            overlay: false,
                        });
                    }
                }
                continue;
            }
            let owner = slot.owner;
            for ((part, tf), secondary_tf) in model
                .parts
                .iter()
                .zip(&mut slot.transforms)
                .zip(&mut slot.secondary)
            {
                let world = node_world * part.local;
                let primary_geometry = {
                    let history = part
                        .geometry
                        .is_lod()
                        .then(|| self.lod_history.entry((PRIMARY_VIEW, owner)).or_default());
                    part.geometry.for_view(
                        Some(setup.primary_camera),
                        world,
                        setup.primary_viewport,
                        history,
                    )
                };
                let tf = tf.prepare(queue, vp * world, world, mat.tint, light_vec, light_color)?;
                if casts {
                    fog.add_caster(primary_geometry, world)?;
                }
                world_draws.push(SceneDraw {
                    geometry: primary_geometry,
                    texture: part.texture.as_deref().unwrap_or(&self.white_texture),
                    transform: tf,
                    overlay: false,
                });
                if let Some(secondary_vp) = secondary_vp {
                    let secondary_camera = setup
                        .secondary_camera
                        .ok_or("secondary viewport has no camera")?;
                    let secondary_viewport = setup
                        .secondary_viewport_size
                        .ok_or("secondary camera has no viewport")?;
                    let secondary_geometry = {
                        let history = part
                            .geometry
                            .is_lod()
                            .then(|| self.lod_history.entry((SECONDARY_VIEW, owner)).or_default());
                        part.geometry.for_view(
                            Some(secondary_camera),
                            world,
                            secondary_viewport,
                            history,
                        )
                    };
                    let secondary_tf = secondary_tf.prepare(
                        queue,
                        secondary_vp * world,
                        world,
                        mat.tint,
                        light_vec,
                        light_color,
                    )?;
                    secondary_draws.push(SceneDraw {
                        geometry: secondary_geometry,
                        texture: part.texture.as_deref().unwrap_or(&self.white_texture),
                        transform: secondary_tf,
                        overlay: false,
                    });
                }
            }
        }
        self.decal_textures.refresh(
            &self.renderer,
            device,
            queue,
            &runtime.project,
            &runtime.project.loaded.graph,
        )?;
        let graph = &runtime.project.loaded.graph;
        let primary_groups =
            decal::build_decal_meshes(graph, &runtime.decals, Some(setup.primary_eye))?;
        let secondary_groups = match setup.secondary_eye {
            Some(eye) => decal::build_decal_meshes(graph, &runtime.decals, Some(eye))?,
            None => Vec::new(),
        };
        self.decal_geometries = decal::upload_decal_groups(&self.renderer, device, primary_groups)?;
        self.decal_geometries_secondary =
            decal::upload_decal_groups(&self.renderer, device, secondary_groups)?;
        if !self.decal_geometries.is_empty() {
            self.decal_transform
                .update(queue, vp)
                .map_err(|e| e.to_string())?;
            for group in &self.decal_geometries {
                world_draws.push(SceneDraw {
                    geometry: &group.geometry,
                    texture: self
                        .decal_textures
                        .texture(group.texture.as_deref(), &self.white_texture),
                    transform: &self.decal_transform,
                    overlay: false,
                });
            }
        }
        if let Some(secondary_vp) = secondary_vp
            && !self.decal_geometries_secondary.is_empty()
        {
            self.decal_transform_secondary
                .update(queue, secondary_vp)
                .map_err(|e| e.to_string())?;
            for group in &self.decal_geometries_secondary {
                secondary_draws.push(SceneDraw {
                    geometry: &group.geometry,
                    texture: self
                        .decal_textures
                        .texture(group.texture.as_deref(), &self.white_texture),
                    transform: &self.decal_transform_secondary,
                    overlay: false,
                });
            }
        }
        if self.ui_geometry.is_some()
            || self
                .ui_cache
                .images
                .as_ref()
                .is_some_and(|(_, _, images)| !images.is_empty())
            || self
                .ui_cache
                .particle_images
                .as_ref()
                .is_some_and(|images| !images.is_empty())
            || !self.ui_text_draws.is_empty()
            || self.ui_cache.tooltip.is_some()
            || self.notice.is_some()
        {
            self.ui_transform
                .update(queue, self.ui_matrix)
                .map_err(|e| e.to_string())?;
        }
        let mut overlays = Vec::new();
        let ui_images = self
            .ui_cache
            .images
            .as_ref()
            .map_or(&[][..], |(_, _, images)| images.as_slice());
        let particle_images = self.ui_cache.particle_images.as_deref().unwrap_or(&[]);
        append_overlays(
            self.ui_geometry.as_ref(),
            particle_images,
            ui_images,
            &self.ui_image_textures,
            &self.ui_transform,
            &self.ui_text_draws,
            &[],
            &self.white_texture,
            &mut overlays,
        );
        if let Some((background, label)) = &self.ui_cache.tooltip {
            append_overlays(
                Some(background),
                &[],
                &[],
                &self.ui_image_textures,
                &self.ui_transform,
                &[],
                std::slice::from_ref(label),
                &self.white_texture,
                &mut overlays,
            );
        }
        if let Some(notice) = &self.notice {
            append_overlays(
                notice.background.as_ref(),
                &[],
                &[],
                &self.ui_image_textures,
                &self.ui_transform,
                &[],
                std::slice::from_ref(&notice.label),
                &self.white_texture,
                &mut overlays,
            );
        }
        Ok((
            &self.renderer,
            world_draws,
            secondary_draws,
            overlays,
            setup.secondary_viewport,
            fog,
        ))
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "painter-ordered overlay layers (untextured, particle textures, UI images, text) stay explicit at the single draw-list assembly point"
)]
fn append_overlays<'a>(
    ui_geometry: Option<&'a SceneGeometry>,
    particle_images: &'a [ui_images::UploadedUiImage],
    ui_images: &'a [ui_images::UploadedUiImage],
    ui_image_textures: &'a ui_images::UiImageTextures,
    ui_transform: &'a SceneTransform,
    ui_text_draws: &'a [UiTextOverlayLayer],
    extra_text_draws: &'a [UiTextDraw],
    white_texture: &'a SceneTexture,
    overlays: &mut Vec<SceneDraw<'a>>,
) {
    if let Some(ui_geom) = ui_geometry {
        overlays.push(SceneDraw {
            geometry: ui_geom,
            texture: white_texture,
            transform: ui_transform,
            overlay: true,
        });
    }
    // Textured particle billboards draw above the untextured UI/trail batch and
    // below UI images, matching the layer order of the legacy sprite quads
    // that used to live in `ui_geometry`.
    for image in particle_images {
        overlays.push(SceneDraw {
            geometry: &image.geometry,
            texture: ui_image_textures.texture(image.texture.as_deref(), white_texture),
            transform: ui_transform,
            overlay: true,
        });
    }
    for image in ui_images {
        overlays.push(SceneDraw {
            geometry: &image.geometry,
            texture: ui_image_textures.texture(image.texture.as_deref(), white_texture),
            transform: ui_transform,
            overlay: true,
        });
    }
    for layer in ui_text_draws {
        match layer {
            UiTextOverlayLayer::Text(text) => overlays.push(SceneDraw {
                geometry: &text.geometry,
                texture: &text.texture,
                transform: ui_transform,
                overlay: true,
            }),
            UiTextOverlayLayer::Quads(geometry) => overlays.push(SceneDraw {
                geometry,
                texture: white_texture,
                transform: ui_transform,
                overlay: true,
            }),
        }
    }
    for text in extra_text_draws {
        overlays.push(SceneDraw {
            geometry: &text.geometry,
            texture: &text.texture,
            transform: ui_transform,
            overlay: true,
        });
    }
}

fn build_ui_text_draw(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &voxy_gameplay::PreparedUiText,
    element: &voxy_gameplay::UiElementSnapshot,
    viewport: Vec2,
) -> Result<Option<UiTextDraw>, String> {
    Ok(
        build_ui_text_draws(renderer, device, queue, label, element, viewport)?
            .into_iter()
            .last(),
    )
}

/// Logical origin and colour of each text pass in paint order: shadow, the
/// four outline neighbours, then the main text at offset `[0, 0]`.
fn ui_text_pass_layouts(
    label: &voxy_gameplay::PreparedUiText,
    element: &voxy_gameplay::UiElementSnapshot,
) -> Vec<([f32; 2], [f32; 4])> {
    element
        .text_effect_passes()
        .into_iter()
        .map(|pass| {
            (
                [
                    label.origin[0] + pass.offset[0],
                    label.origin[1] + pass.offset[1],
                ],
                pass.color,
            )
        })
        .collect()
}

/// Renderer glyphs for one `text_effect_passes()` pass. Only the main pass
/// reads rich-text colours and `<b>`/`<i>` flags (italic shears via `shear`).
fn ui_text_pass_glyphs<'a>(
    label: &'a voxy_gameplay::PreparedUiText,
    element: &'a voxy_gameplay::UiElementSnapshot,
    pass_index: usize,
    pass_count: usize,
) -> impl Iterator<Item = voxy_render::LabelGlyph> + 'a {
    let main = pass_index + 1 == pass_count;
    label.run.glyphs().iter().flat_map(move |glyph| {
        let style = if main {
            element.main_text_glyph_style(glyph.cluster as usize)
        } else {
            voxy_gameplay::UiRichTextStyle::default()
        };
        let color = main
            .then(|| element.main_text_glyph_color(glyph.cluster as usize))
            .flatten();
        let shear = if main { style.italic_shear() } else { 0.0 };
        let base = voxy_render::LabelGlyph {
            origin: glyph.origin,
            offset: glyph.region.origin,
            size: glyph.region.size,
            color,
            shear,
        };
        let bold = (main && style.bold).then(|| voxy_render::LabelGlyph {
            origin: [
                glyph.origin[0] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[0],
                glyph.origin[1] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[1],
            ],
            offset: glyph.region.origin,
            size: glyph.region.size,
            color,
            shear,
        });
        [Some(base), bold].into_iter().flatten()
    })
}

/// Solid underline/strikethrough quads for one label's main pass, ready for
/// `upload_ui_rects`: `(rect, color)` in the same absolute logical pixels as
/// [`ui_text_pass_layouts`]. Legacy and style-free labels return an empty list
/// so their overlay geometry stays byte-identical.
fn ui_text_decoration_rects(
    label: &voxy_gameplay::PreparedUiText,
    element: &voxy_gameplay::UiElementSnapshot,
) -> Vec<([f32; 4], [f32; 4])> {
    element
        .rich_text_decorations(label)
        .into_iter()
        .map(|decoration| (decoration.rect, decoration.color))
        .collect()
}

fn build_ui_text_draws(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &voxy_gameplay::PreparedUiText,
    element: &voxy_gameplay::UiElementSnapshot,
    viewport: Vec2,
) -> Result<Vec<UiTextDraw>, String> {
    let Some(clip) = element.text_clip() else {
        return Ok(Vec::new());
    };
    if element.descriptor.text.is_none() {
        return Ok(Vec::new());
    }
    let atlas = label.run.atlas();
    let mut draws = Vec::new();
    let layouts = ui_text_pass_layouts(label, element);
    let pass_count = layouts.len();
    for (pass_index, (origin, color)) in layouts.into_iter().enumerate() {
        let glyphs = ui_text_pass_glyphs(label, element, pass_index, pass_count);
        if let Some(draw) = voxy_render::upload_ui_label(
            renderer,
            device,
            queue,
            voxy_render::LabelAtlas {
                dimensions: atlas.dimensions(),
                alpha: atlas.alpha(),
                origin,
                color,
                clip,
                viewport,
            },
            glyphs,
        )? {
            draws.push(draw);
        }
    }
    Ok(draws)
}

struct ViewSetup {
    primary_camera: SceneCamera,
    secondary_camera: Option<SceneCamera>,
    primary_vp: Mat4,
    primary_eye: Vec3,
    primary_viewport: [u32; 2],
    secondary_vp: Option<Mat4>,
    secondary_eye: Option<Vec3>,
    secondary_viewport: Option<[u32; 4]>,
    secondary_viewport_size: Option<[u32; 2]>,
}

fn prepare_view_setup(runtime: &StandaloneRuntime, size: [u32; 2]) -> Result<ViewSetup, String> {
    let viewport = Vec2::new(size[0].max(1) as f32, size[1].max(1) as f32);
    let secondary_view = runtime.secondary_view().filter(|_| size[0] >= 2).cloned();
    let primary_size = if secondary_view.is_some() {
        Vec2::new((size[0] / 2) as f32, viewport.y)
    } else {
        viewport
    };
    let primary_view = runtime.shaken_view();
    let primary_camera = resolve_camera(primary_view.as_ref(), primary_size);
    let primary_vp = primary_camera
        .view_projection()
        .map_err(|e| e.to_string())?;
    let primary_eye = primary_camera.eye;
    let Some(secondary_size) = secondary_view
        .is_some()
        .then(|| Vec2::new((viewport.x - primary_size.x).max(1.0), viewport.y))
    else {
        return Ok(ViewSetup {
            primary_camera,
            secondary_camera: None,
            primary_vp,
            primary_eye,
            primary_viewport: [primary_size.x as u32, primary_size.y as u32],
            secondary_vp: None,
            secondary_eye: None,
            secondary_viewport: None,
            secondary_viewport_size: None,
        });
    };
    let secondary_camera = resolve_camera(secondary_view.as_ref(), secondary_size);
    let secondary_vp = secondary_camera
        .view_projection()
        .map_err(|e| e.to_string())?;
    let secondary_eye = Some(secondary_camera.eye);
    let width = size[0] / 2;
    Ok(ViewSetup {
        primary_camera,
        secondary_camera: Some(secondary_camera),
        primary_vp,
        primary_eye,
        primary_viewport: [primary_size.x as u32, primary_size.y as u32],
        secondary_vp: Some(secondary_vp),
        secondary_eye,
        secondary_viewport: Some([width, 0, size[0] - width, size[1]]),
        secondary_viewport_size: Some([secondary_size.x as u32, secondary_size.y as u32]),
    })
}

fn compute_view_projection_for(view: Option<&OrbitView>, size: Vec2) -> Result<Mat4, String> {
    resolve_camera(view, size)
        .view_projection()
        .map_err(|e| e.to_string())
}

fn resolve_camera(view: Option<&OrbitView>, size: Vec2) -> SceneCamera {
    if let Some(view) = view
        && let Ok(Some(cam)) = view.scene_camera(size)
    {
        return cam;
    }
    SceneCamera {
        eye: Vec3::new(3.5, 3.0, 6.0),
        target: Vec3::new(0.0, 0.8, 0.0),
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 55_f32.to_radians(),
            aspect: (size.x / size.y).max(0.05),
            near: 0.1,
            far: 1000.0,
        },
    }
}

fn append_control_rects(
    rects: &mut Vec<([f32; 4], [f32; 4])>,
    control: &UiControl,
    state: (f32, bool),
    clip: [f32; 4],
    enabled: bool,
) {
    rects.extend(control_overlay_rects(*control, state, clip, enabled));
}

/// Project one particle with its emitter's render mode. The shared
/// `particle_render_quad` keeps editor, native and browser quad geometry
/// identical; `Billboard` stays the legacy arithmetic.
fn particle_billboard_for(
    particle: &voxy_gameplay::Particle3D,
    renderer: voxy_gameplay::ParticleRenderer3D,
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<(f32, voxy_render::UiQuad)> {
    let quad = voxy_gameplay::particle_render_quad(particle, renderer, view_projection, viewport)?;
    Some((
        quad.depth,
        voxy_render::UiQuad {
            rect: quad.rect,
            color: quad.color,
            rotation: quad.rotation,
        },
    ))
}

#[cfg(test)]
fn particle_sprites(
    particles: &[voxy_gameplay::Particle3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Vec<voxy_render::UiQuad> {
    keyed_particle_sprites(
        particles.iter().enumerate().map(|(index, particle)| {
            (
                index,
                particle,
                voxy_gameplay::ParticleRenderer3D::default(),
            )
        }),
        view_projection,
        viewport,
    )
}

/// Mode-aware sprite list for the live system. All-billboard particles stay in
/// exactly the legacy far-to-near order and geometry. Particles whose emitter
/// carries a `game.particle-mesh-renderer-3d.v1` template are skipped here:
/// treating them as billboards would be wrong, and their projected triangles
/// are built separately by
/// [`particle_mesh::particle_mesh_batches`] (appended after every trail and
/// billboard batch by `ui_cache::particle_quad_batches`).
fn particle_sprites_for_system(
    system: &voxy_gameplay::ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> Vec<voxy_render::UiQuad> {
    keyed_particle_sprites(
        system
            .particles()
            .iter()
            .enumerate()
            .filter(|(index, _)| !system.particle_is_mesh(*index))
            .map(|(index, particle)| {
                (
                    index,
                    particle,
                    system.particle_renderer(index).unwrap_or_default(),
                )
            }),
        view_projection,
        viewport,
    )
}

fn keyed_particle_sprites<'a>(
    particles: impl Iterator<
        Item = (
            usize,
            &'a voxy_gameplay::Particle3D,
            voxy_gameplay::ParticleRenderer3D,
        ),
    >,
    view_projection: Mat4,
    viewport: Vec2,
) -> Vec<voxy_render::UiQuad> {
    let mut keyed = Vec::with_capacity(particles.size_hint().0);
    for (index, particle, renderer) in particles {
        if let Some((depth, quad)) =
            particle_billboard_for(particle, renderer, view_projection, viewport)
        {
            keyed.push((
                voxy_gameplay::ParticleSortItem::new(index, depth, particle.age, renderer),
                quad,
            ));
        }
    }
    // Each particle's own emitter sort mode / fudge decides the global painter
    // order; the all-default `by_distance` path is the legacy far-to-near sort.
    voxy_gameplay::sort_particles(&mut keyed, |(sort, _)| *sort);
    keyed.into_iter().map(|(_, quad)| quad).collect()
}

/// Converts exposed trail strips into depth-sorted oriented screen quads.
/// Uses the shared [`voxy_gameplay::particle_trail_strip_quads`] projection so
/// the native player, editor and browser player agree on trail geometry and
/// UVs. With no texture this is the legacy untextured path: one rotated
/// rectangle per consecutive vertex pair, averaged width/colour/endpoint depth
/// and `[0, 0, 1, 1]` UVs. The caller paints these quads before
/// `particle_sprites`, so trails sit behind particle heads in the overlay's
/// painter order. Textured trails are emitted as sprite batches by
/// `particle_quad_batches` instead.
fn particle_trail_quads(
    trails: &[voxy_gameplay::ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Vec<voxy_render::UiQuad> {
    let mut keyed = Vec::new();
    for trail in trails {
        for quad in
            voxy_gameplay::particle_trail_strip_quads(trail, None, view_projection, viewport)
        {
            keyed.push((
                quad.depth,
                voxy_render::UiQuad {
                    rect: quad.rect,
                    color: quad.color,
                    rotation: quad.rotation,
                },
            ));
        }
    }
    keyed.sort_by(|left, right| right.0.total_cmp(&left.0));
    keyed.into_iter().map(|(_, quad)| quad).collect()
}

fn model_part(graph: &voxy_scene::SceneGraph, owner: NodeId) -> Option<u32> {
    graph
        .component::<super::loader::StandaloneModelPart>(owner)
        .ok()
        .flatten()
        .map(|part| part.node)
}

#[expect(
    clippy::too_many_arguments,
    reason = "model upload joins project inputs, simulation resources and GPU handles"
)]
fn upload_project_model(
    provider: &AssetSourceProvider,
    assets: &AssetLocations,
    skin_resource: Option<&super::loader::models::Skin>,
    lod_resource: Option<&Arc<StaticLodAsset>>,
    key: &ModelKey,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    let (model_id, selected) = key;
    let source = assets
        .source(&AssetId(model_id.to_owned()))
        .ok_or_else(|| format!("unresolved model asset {model_id}"))?;
    let ext = std::path::Path::new(source.as_str())
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "vmodel" {
        if let Some(skin) = skin_resource {
            let skinned_lod = skin
                .skinned_lod
                .clone()
                .ok_or_else(|| format!("model {model_id}: missing certified skinned LOD source"))?;
            let mut uploaded = upload_animated_model(
                skin.asset.clone(),
                &skin.images,
                None,
                renderer,
                device,
                queue,
            )?;
            uploaded.skinned_lod = Some(skinned_lod);
            return Ok(uploaded);
        }
        if let Some(asset) = lod_resource {
            return upload_static_lod(asset, *selected, renderer, device, queue);
        }
        let loaded = super::loader::lod::load_lod_model(provider, source)
            .map_err(|error| format!("model {model_id}: {error}"))?;
        return match loaded {
            super::loader::lod::LoadedLodModel::Static(asset) => {
                upload_static_lod(&asset, *selected, renderer, device, queue)
            }
            super::loader::lod::LoadedLodModel::Skinned(asset) => {
                let mut uploaded = upload_animated_model(
                    asset.model,
                    &asset.images,
                    None,
                    renderer,
                    device,
                    queue,
                )?;
                uploaded.skinned_lod = Some(asset.lod);
                Ok(uploaded)
            }
        };
    }
    let sidecar = load_optional_model_sidecar(provider, source)?;
    if let Some(skin) = skin_resource {
        return upload_animated_model(
            skin.asset.clone(),
            &skin.images,
            sidecar,
            renderer,
            device,
            queue,
        );
    }
    if ext == "obj" {
        if selected.is_some() {
            return Err("model part selection requires a glTF hierarchy".into());
        }
        let limits = ObjLimits::default();
        let raw = provider.read(&source.observation_id(), limits.source_bytes)?;
        let text = std::str::from_utf8(&raw).map_err(|e| e.to_string())?;
        let obj = ObjAsset::parse(text, limits).map_err(|e| e.to_string())?;
        return upload_static_mesh(obj.mesh, sidecar, renderer, device);
    }
    upload_gltf_model(
        provider, source, *selected, sidecar, renderer, device, queue,
    )
}

fn upload_static_mesh(
    mut mesh: SceneMesh,
    sidecar: Option<super::loader::StandaloneModelImport>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
) -> Result<UploadedModel, String> {
    if let Some(cfg) = sidecar {
        mesh = cfg.static_mesh(&mesh).map_err(|e| e.to_string())?;
    }
    let geometry = renderer
        .upload_mesh(device, &mesh)
        .map_err(|e| e.to_string())?;
    Ok(UploadedModel {
        animated: None,
        animated_textures: Vec::new(),
        skinned_lod: None,
        parts: vec![UploadedPart {
            local: Mat4::IDENTITY,
            geometry: UploadedGeometry::Single(Arc::new(geometry)),
            texture: None,
        }],
    })
}

fn upload_gltf_model(
    provider: &AssetSourceProvider,
    source: &SourcePath,
    selected: Option<u32>,
    sidecar: Option<super::loader::StandaloneModelImport>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    let (_, imported) = super::loader::models::read_gltf(provider, source)?;
    match imported {
        ImportedGltf::Static {
            mesh,
            mut nodes,
            images,
        } => {
            if let Some(index) = selected {
                let node = select_model_part(&mut nodes, index)?;
                return upload_static_gltf_nodes(
                    std::slice::from_ref(node),
                    &images,
                    sidecar,
                    renderer,
                    device,
                    queue,
                );
            }
            // Whole untextured models in Play use the importer's combined mesh.
            // Its normals include the normalized inverse-transpose even for an
            // identity node. Raw node normals can yield different final pixels.
            if nodes.iter().all(|node| node.image.is_none()) {
                return upload_static_mesh(mesh, sidecar, renderer, device);
            }
            upload_static_gltf_nodes(&nodes, &images, sidecar, renderer, device, queue)
        }
        ImportedGltf::Animated { .. } => {
            Err("animated model was not admitted by simulation".into())
        }
    }
}

fn upload_animated_model(
    parsed: Arc<ModelAsset>,
    images: &[voxy_render::ImageAsset],
    sidecar: Option<super::loader::StandaloneModelImport>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    let mut animated_textures = Vec::with_capacity(parsed.primitives.len());
    for primitive in &parsed.primitives {
        let Some((image_index, sampling, use_mips)) =
            resolved_animated_texture(primitive, sidecar.as_ref())
        else {
            animated_textures.push(None);
            continue;
        };
        let image = images
            .get(image_index)
            .ok_or("animated model texture image is missing")?;
        let texture = if use_mips {
            renderer.upload_image_mips(device, queue, &image.mip_chain(), sampling)
        } else {
            renderer.upload_image(device, queue, image, sampling)
        }
        .map_err(|e| e.to_string())?;
        animated_textures.push(Some(Arc::new(texture)));
    }
    Ok(UploadedModel {
        parts: Vec::new(),
        animated: Some(parsed),
        animated_textures,
        skinned_lod: None,
    })
}

fn select_model_part(
    nodes: &mut [voxy_model::ImportedNode],
    index: u32,
) -> Result<&voxy_model::ImportedNode, String> {
    let position = usize::try_from(index).map_err(|_| format!("missing model part {index}"))?;
    // In-range non-mesh nodes (hierarchy containers/helpers) draw nothing,
    // matching editor expanded hierarchies and browser part selection.
    let node = nodes
        .get_mut(position)
        .ok_or_else(|| format!("missing model part {index}"))?;
    // The scene hierarchy already applies this node's authored local transform.
    node.parent = None;
    node.local = Default::default();
    Ok(node)
}

fn upload_static_gltf_nodes(
    nodes: &[voxy_model::ImportedNode],
    images: &[voxy_render::ImageAsset],
    sidecar: Option<super::loader::StandaloneModelImport>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    let mut worlds: Vec<Mat4> = Vec::with_capacity(nodes.len());
    let mut parts = Vec::new();
    for node in nodes {
        let local = match sidecar {
            // The editor scales node offsets with the same sidecar; keep static
            // glTF hierarchy placement identical between Play and standalone.
            Some(cfg) => sidecar_node_local(node, cfg)?,
            None => node.local.matrix().map_err(|e| e.to_string())?,
        };
        let world = node.parent.map_or(local, |p| worlds[p] * local);
        worlds.push(world);
        let Some(raw_mesh) = &node.mesh else {
            continue;
        };
        let mesh = match sidecar {
            Some(cfg) => cfg.static_mesh(raw_mesh).map_err(|e| e.to_string())?,
            None => raw_mesh.clone(),
        };
        let geometry = renderer
            .upload_mesh(device, &mesh)
            .map(Arc::new)
            .map_err(|e| e.to_string())?;
        let texture = if let Some((img_idx, sampling, use_mips)) =
            resolved_static_texture(node, sidecar.as_ref())
            && let Some(img) = images.get(img_idx)
        {
            let texture = if use_mips {
                renderer.upload_image_mips(device, queue, &img.mip_chain(), sampling)
            } else {
                renderer.upload_image(device, queue, img, sampling)
            }
            .map_err(|e| e.to_string())?;
            Some(Arc::new(texture))
        } else {
            None
        };
        parts.push(UploadedPart {
            local: world,
            geometry: UploadedGeometry::Single(geometry),
            texture,
        });
    }
    Ok(UploadedModel {
        parts,
        animated: None,
        animated_textures: Vec::new(),
        skinned_lod: None,
    })
}

/// Resolves one texture binding against optional model-wide/per-material sidecar settings.
///
/// `None` when the binding has no base-color image. With a sidecar the material key
/// selects its override (field-by-field fallback to model-wide); without one the
/// glTF-authored sampling is retained.
fn resolved_texture_binding(
    material: &str,
    image: Option<usize>,
    sampling: voxy_render::TextureSampling,
    use_mips: bool,
    sidecar: Option<&voxy_model::ModelImportConfig>,
) -> Option<(usize, voxy_render::TextureSampling, bool)> {
    let image = image?;
    let texture = voxy_model::ModelTexture {
        image,
        sampling,
        use_mips,
    };
    let texture = sidecar.map_or(texture, |cfg| cfg.resolve_texture(material, texture));
    Some((texture.image, texture.sampling, texture.use_mips))
}

fn resolved_static_texture(
    node: &voxy_model::ImportedNode,
    sidecar: Option<&voxy_model::ModelImportConfig>,
) -> Option<(usize, voxy_render::TextureSampling, bool)> {
    resolved_texture_binding(
        &node.material,
        node.image,
        node.sampling,
        node.use_mips,
        sidecar,
    )
}

fn resolved_animated_texture(
    primitive: &voxy_model::ModelPrimitive,
    sidecar: Option<&voxy_model::ModelImportConfig>,
) -> Option<(usize, voxy_render::TextureSampling, bool)> {
    let texture = primitive.base_color_texture?;
    resolved_texture_binding(
        &primitive.material,
        Some(texture.image),
        texture.sampling,
        texture.use_mips,
        sidecar,
    )
}

/// Applies the model sidecar to a static glTF node exactly like the editor:
/// uniform scale on the offset, then the optional Y/Z swap.
fn sidecar_node_local(
    node: &voxy_model::ImportedNode,
    cfg: super::loader::StandaloneModelImport,
) -> Result<Mat4, String> {
    let mut local = node.local;
    local.translation = cfg.translation(local.translation);
    local.matrix().map_err(|e| e.to_string())
}

/// Both native and offscreen presentation use integer viewports and apply the
/// global overlay exactly once, independently of the number of world cameras.
pub(super) fn scene_views<'a>(
    primary: &'a [SceneDraw<'a>],
    secondary: &'a [SceneDraw<'a>],
    split: Option<[u32; 4]>,
    [width, height]: [u32; 2],
) -> Vec<voxy_render::SceneView<'a>> {
    let mut views = vec![voxy_render::SceneView {
        viewport: [0, 0, split.map_or(width, |rect| rect[0]), height],
        draws: primary,
    }];
    if let Some(viewport) = split {
        views.push(voxy_render::SceneView {
            viewport,
            draws: secondary,
        });
    }
    views
}

fn create_offscreen_tex(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
    sample_count: u32,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("voxy_player offscreen"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_part_selection_preserves_mesh_and_uses_scene_node_transform_once() {
        let mut nodes = [voxy_model::ImportedNode {
            name: "nested".into(),
            parent: Some(2),
            local: voxy_scene::Transform {
                translation: Vec3::Y,
                ..Default::default()
            },
            mesh: None,
            image: Some(7),
            sampling: Default::default(),
            use_mips: true,
            geometry_key: None,
            material: voxy_model::DEFAULT_MATERIAL_KEY.into(),
        }];
        assert!(select_model_part(&mut nodes, 1).is_err());
        // An in-range non-mesh node is a no-op/container part: it draws nothing
        // and still uses the scene object transform once when a mesh is added.
        let empty = select_model_part(&mut nodes, 0).unwrap();
        assert!(empty.mesh.is_none());
        assert_eq!(empty.parent, None);
        assert_eq!(empty.local.matrix().unwrap(), Mat4::IDENTITY);
        nodes[0].mesh = Some(
            SceneMesh::new(
                [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]
                    .into_iter()
                    .map(|position| SceneVertex {
                        position,
                        uv: [0.; 2],
                        color: [1.; 4],
                    })
                    .collect(),
                vec![0, 1, 2],
            )
            .unwrap(),
        );
        let selected = select_model_part(&mut nodes, 0).unwrap();
        assert_eq!(selected.parent, None);
        assert_eq!(selected.local.matrix().unwrap(), Mat4::IDENTITY);
        assert_eq!(selected.image, Some(7));
        assert!(selected.mesh.is_some());
    }

    #[test]
    fn sidecar_scales_and_swaps_static_gltf_node_offsets_like_the_editor() {
        let node = voxy_model::ImportedNode {
            name: "part".into(),
            parent: None,
            local: voxy_scene::Transform {
                translation: Vec3::new(1.0, 2.0, 3.0),
                ..voxy_scene::Transform::default()
            },
            mesh: None,
            image: None,
            sampling: voxy_render::TextureSampling::default(),
            use_mips: true,
            geometry_key: None,
            material: voxy_model::DEFAULT_MATERIAL_KEY.into(),
        };
        let cfg = crate::loader::StandaloneModelImport {
            uniform_scale: 2.0,
            swap_yz: true,
            ..crate::loader::StandaloneModelImport::default()
        };
        let local = sidecar_node_local(&node, cfg).unwrap();
        assert_eq!(local.w_axis.truncate(), Vec3::new(2.0, 6.0, -4.0));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one table verifies static and animated resolution for listed, unlisted, authored and untextured bindings"
    )]
    fn upload_texture_bindings_resolve_per_material_like_editor_and_native_loader() {
        let mut cfg = voxy_model::ModelImportConfig {
            texture_linear: true,
            texture_mips: true,
            texture_wrap: voxy_render::TextureWrap::Repeat,
            texture_anisotropy: 1,
            ..Default::default()
        };
        cfg.materials
            .insert(
                "Bark",
                voxy_model::MaterialTextureSettings {
                    texture_linear: Some(true),
                    texture_mips: Some(true),
                    texture_wrap: Some(voxy_render::TextureWrap::Mirror),
                    texture_anisotropy: Some(4),
                },
            )
            .unwrap();
        cfg.materials
            .insert(
                "material#1",
                voxy_model::MaterialTextureSettings {
                    texture_linear: Some(false),
                    texture_mips: Some(false),
                    texture_wrap: None,
                    texture_anisotropy: None,
                },
            )
            .unwrap();
        let authored = voxy_render::TextureSampling {
            wrap_u: voxy_render::TextureWrap::Mirror,
            wrap_v: voxy_render::TextureWrap::Mirror,
            min_filter: voxy_render::TextureFilter::Nearest,
            mag_filter: voxy_render::TextureFilter::Nearest,
            mipmap_filter: None,
            anisotropy: 1,
        };
        let node = |name: &str, material: &str, image: Option<usize>| voxy_model::ImportedNode {
            name: name.into(),
            parent: None,
            local: voxy_scene::Transform::default(),
            mesh: None,
            image,
            sampling: authored,
            use_mips: true,
            geometry_key: None,
            material: material.into(),
        };
        let nodes = [
            node("bark", "Bark", Some(0)),
            node("unnamed", "material#1", Some(0)),
            node("trunk", "Trunk", Some(0)),
            node("plain", "material#default", None),
        ];
        let listed_mirror = voxy_render::TextureSampling {
            wrap_u: voxy_render::TextureWrap::Mirror,
            wrap_v: voxy_render::TextureWrap::Mirror,
            min_filter: voxy_render::TextureFilter::Linear,
            mag_filter: voxy_render::TextureFilter::Linear,
            mipmap_filter: Some(voxy_render::TextureFilter::Linear),
            anisotropy: 4,
        };
        let model_wide = voxy_render::TextureSampling {
            wrap_u: voxy_render::TextureWrap::Repeat,
            wrap_v: voxy_render::TextureWrap::Repeat,
            min_filter: voxy_render::TextureFilter::Linear,
            mag_filter: voxy_render::TextureFilter::Linear,
            mipmap_filter: Some(voxy_render::TextureFilter::Linear),
            anisotropy: 1,
        };
        let nearest_repeat = voxy_render::TextureSampling {
            wrap_u: voxy_render::TextureWrap::Repeat,
            wrap_v: voxy_render::TextureWrap::Repeat,
            min_filter: voxy_render::TextureFilter::Nearest,
            mag_filter: voxy_render::TextureFilter::Nearest,
            mipmap_filter: Some(voxy_render::TextureFilter::Nearest),
            anisotropy: 1,
        };
        assert_eq!(
            resolved_static_texture(&nodes[0], Some(&cfg)),
            Some((0, listed_mirror, true))
        );
        assert_eq!(
            resolved_static_texture(&nodes[1], Some(&cfg)),
            Some((0, nearest_repeat, false))
        );
        assert_eq!(
            resolved_static_texture(&nodes[2], Some(&cfg)),
            Some((0, model_wide, true))
        );
        assert_eq!(resolved_static_texture(&nodes[3], Some(&cfg)), None);
        // No sidecar keeps the glTF-authored sampling and mip usage.
        assert_eq!(
            resolved_static_texture(&nodes[0], None),
            Some((0, authored, true))
        );
        let mesh = SceneMesh::new(
            [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]
                .into_iter()
                .map(|position| SceneVertex {
                    position,
                    uv: [0.; 2],
                    color: [1.; 4],
                })
                .collect(),
            vec![0, 1, 2],
        )
        .unwrap();
        let primitive = |material: &str, textured: bool| voxy_model::ModelPrimitive {
            geometry: ModelGeometry::Static(mesh.clone()),
            color: [1.; 4],
            base_color_texture: textured.then_some(voxy_model::ModelTexture {
                image: 0,
                sampling: authored,
                use_mips: false,
            }),
            material: material.into(),
        };
        let primitives = [
            primitive("Bark", true),
            primitive("material#1", true),
            primitive("Trunk", true),
            primitive("Trunk", false),
        ];
        assert_eq!(
            resolved_animated_texture(&primitives[0], Some(&cfg)),
            Some((0, listed_mirror, true))
        );
        assert_eq!(
            resolved_animated_texture(&primitives[1], Some(&cfg)),
            Some((0, nearest_repeat, false))
        );
        assert_eq!(
            resolved_animated_texture(&primitives[2], Some(&cfg)),
            Some((0, model_wide, true))
        );
        assert_eq!(resolved_animated_texture(&primitives[3], Some(&cfg)), None);
        // Without a sidecar, primitive bindings keep glTF-authored values.
        assert_eq!(
            resolved_animated_texture(&primitives[0], None),
            Some((0, authored, false))
        );
    }
}

#[cfg(test)]
mod lod_tests {
    use super::lod::{mesh_bounds, reconcile_lod_residency};
    use super::*;
    use crate::loader::lod::LOD_ARCHIVE_LIMITS;
    use crate::loader::lod::test_support::{SQUARE_OBJ, encode_two_level_archive};
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use voxy_render::{CertifiedLodIndexSet, SceneLodGeometry, SceneProjection};

    const VIEWPORT: [u32; 2] = [960, 540];
    const COARSE_INDEX_BYTES: u64 = 3 * 4;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let unique = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "voxy-player-render-lod-{name}-{}-{unique}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn fixture_archive() -> (SceneMesh, Vec<u8>) {
        let base = ObjAsset::parse(SQUARE_OBJ, ObjLimits::default()).unwrap();
        let mesh = base.mesh;
        let positions: Vec<_> = mesh
            .vertices()
            .iter()
            .map(|vertex| vertex.position)
            .collect();
        let coarse = &mesh.indices()[..3];
        let archive = encode_two_level_archive(&positions, mesh.indices(), coarse);
        (mesh, archive)
    }

    fn decode_archive(archive: &[u8]) -> Arc<CertifiedLodIndexSet> {
        Arc::new(voxy_render::decode_lod_archive(archive, LOD_ARCHIVE_LIMITS).unwrap())
    }

    fn lod_bundle(model: &UploadedModel) -> &SceneLodGeometry {
        let UploadedGeometry::Lod { bundle, .. } = &model.parts[0].geometry else {
            panic!("expected a streaming LOD part");
        };
        bundle
    }

    fn level_selected(history: &SceneLodHistory) -> Option<usize> {
        history.previous()
    }

    fn lod_model(
        renderer: &SceneRenderer,
        device: &wgpu::Device,
        mesh: &SceneMesh,
        artifact: Arc<CertifiedLodIndexSet>,
    ) -> UploadedModel {
        let bundle = renderer
            .upload_streaming_certified_lod_mesh(device, mesh, artifact)
            .unwrap();
        let (min, max) = mesh_bounds(mesh);
        UploadedModel {
            parts: vec![UploadedPart {
                local: Mat4::IDENTITY,
                geometry: UploadedGeometry::Lod { bundle, min, max },
                texture: None,
            }],
            animated: None,
            animated_textures: Vec::new(),
            skinned_lod: None,
        }
    }

    fn camera_at(distance: f32, near: f32) -> SceneCamera {
        SceneCamera {
            eye: Vec3::new(0.5, 0.5, distance),
            target: Vec3::new(0.5, 0.5, 0.0),
            up: Vec3::Y,
            projection: SceneProjection::Perspective {
                vertical_fov: std::f32::consts::FRAC_PI_3,
                aspect: 960.0 / 540.0,
                near,
                far: 100_000.0,
            },
        }
    }

    fn error_pixels(geometry: &UploadedGeometry, distance: f32) -> f64 {
        let UploadedGeometry::Lod { bundle, min, max } = geometry else {
            panic!("expected LOD geometry");
        };
        let camera = camera_at(distance, 0.1);
        let bounds = camera.lod_bounds(Mat4::IDENTITY, *min, *max).unwrap();
        let pixels = camera
            .lod_pixel_scale(bounds.view_min, bounds.view_max, VIEWPORT)
            .unwrap()
            .unwrap();
        bundle.level_metadata(1).unwrap().object_error * bounds.error_scale * pixels
    }

    fn distance_for_pixels(geometry: &UploadedGeometry, pixels: f64) -> f32 {
        let (mut low, mut high) = (0.1_f32, 100_000.0_f32);
        for _ in 0..80 {
            let middle = (low + high) * 0.5;
            if error_pixels(geometry, middle) > pixels {
                low = middle;
            } else {
                high = middle;
            }
        }
        (low + high) * 0.5
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one sequential selection, hysteresis, near-plane and fallback scenario"
    )]
    fn selection_uses_policy_hysteresis_near_plane_and_resident_fallback() {
        let (mesh, archive) = fixture_archive();
        let artifact = decode_archive(&archive);
        let (device, _queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let bundle = renderer
            .upload_streaming_certified_lod_mesh(&device, &mesh, artifact)
            .unwrap();
        let (min, max) = mesh_bounds(&mesh);
        let mut geometry = UploadedGeometry::Lod { bundle, min, max };
        assert_eq!(
            geometry.desired_for_view(Some(camera_at(1000.0, 0.1)), Mat4::IDENTITY, VIEWPORT, None),
            Some(1)
        );
        assert_eq!(
            geometry.desired_for_view(Some(camera_at(1.0, 0.1)), Mat4::IDENTITY, VIEWPORT, None),
            Some(0)
        );
        let single =
            UploadedGeometry::Single(Arc::new(renderer.upload_mesh(&device, &mesh).unwrap()));
        assert_eq!(
            single.desired_for_view(Some(camera_at(1000.0, 0.1)), Mat4::IDENTITY, VIEWPORT, None),
            None
        );

        // A desired level that is not resident falls back to the base and
        // records that actual selection for the next frame's hysteresis.
        let far = distance_for_pixels(&geometry, 0.5);
        let mut fallback = SceneLodHistory::default();
        let selected = geometry.for_view(
            Some(camera_at(far, 0.1)),
            Mat4::IDENTITY,
            VIEWPORT,
            Some(&mut fallback),
        );
        assert_eq!(level_selected(&fallback), Some(0));
        assert_eq!(selected.index_count(), 6);
        assert!(
            geometry
                .ensure_level(&renderer, &device, 1, u64::MAX)
                .unwrap()
        );

        let mut history = SceneLodHistory::default();
        let selected = geometry.for_view(
            Some(camera_at(far, 0.1)),
            Mat4::IDENTITY,
            VIEWPORT,
            Some(&mut history),
        );
        assert_eq!(level_selected(&history), Some(1));
        assert_eq!(selected.index_count(), 3);

        // At 1.05 px coarse error stays selected because it is within the
        // +15% hysteresis dead band of the previous selection.
        let dead_band = distance_for_pixels(&geometry, 1.05);
        geometry.for_view(
            Some(camera_at(dead_band, 0.1)),
            Mat4::IDENTITY,
            VIEWPORT,
            Some(&mut history),
        );
        assert_eq!(level_selected(&history), Some(1));
        // Above 1.15 px the view refines to exact base geometry.
        let refine = distance_for_pixels(&geometry, 1.2);
        geometry.for_view(
            Some(camera_at(refine, 0.1)),
            Mat4::IDENTITY,
            VIEWPORT,
            Some(&mut history),
        );
        assert_eq!(level_selected(&history), Some(0));
        // Returning to 0.9 px does not coarsen while previous is base.
        let dead_band_from_base = distance_for_pixels(&geometry, 0.9);
        geometry.for_view(
            Some(camera_at(dead_band_from_base, 0.1)),
            Mat4::IDENTITY,
            VIEWPORT,
            Some(&mut history),
        );
        assert_eq!(level_selected(&history), Some(0));

        // Near-plane crossing selects base geometry and records it.
        let mut near_history = SceneLodHistory::default();
        geometry.for_view(
            Some(camera_at(far, 0.1)),
            Mat4::IDENTITY,
            VIEWPORT,
            Some(&mut near_history),
        );
        let selected = geometry.for_view(
            Some(camera_at(0.05, 0.1)),
            Mat4::IDENTITY,
            VIEWPORT,
            Some(&mut near_history),
        );
        assert_eq!(level_selected(&near_history), Some(0));
        assert_eq!(selected.index_count(), 6);

        // An invalid camera query resets history and returns base geometry.
        let mut failed_history = SceneLodHistory::default();
        geometry.for_view(
            Some(camera_at(far, 0.1)),
            Mat4::IDENTITY,
            VIEWPORT,
            Some(&mut failed_history),
        );
        let mut invalid = camera_at(far, 0.1);
        invalid.projection = SceneProjection::Perspective {
            vertical_fov: std::f32::consts::FRAC_PI_3,
            aspect: 960.0 / 540.0,
            near: 0.0,
            far: 100_000.0,
        };
        let selected = geometry.for_view(
            Some(invalid),
            Mat4::IDENTITY,
            VIEWPORT,
            Some(&mut failed_history),
        );
        assert_eq!(level_selected(&failed_history), None);
        assert_eq!(selected.index_count(), 6);
    }

    #[test]
    fn residency_admits_within_budget_evicts_unrequested_and_retries_on_pressure() {
        let (mesh, archive) = fixture_archive();
        let artifact = decode_archive(&archive);
        let (device, _queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
        let renderer = SceneRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
        let key_a = ("a".to_owned(), None);
        let key_b = ("b".to_owned(), None);
        let mut models = BTreeMap::new();
        models.insert(
            key_a.clone(),
            lod_model(&renderer, &device, &mesh, Arc::clone(&artifact)),
        );
        models.insert(
            key_b.clone(),
            lod_model(&renderer, &device, &mesh, Arc::clone(&artifact)),
        );
        let base_bytes = lod_bundle(&models[&key_a])
            .level(0)
            .unwrap()
            .allocation_bytes();
        assert_eq!(
            lod_bundle(&models[&key_b])
                .level(0)
                .unwrap()
                .allocation_bytes(),
            base_bytes
        );
        let mut requested = BTreeMap::new();
        requested.insert(key_a.clone(), BTreeSet::from([1]));
        requested.insert(key_b.clone(), BTreeSet::from([1]));

        // Only one optional level fits: deterministic admission picks A and B
        // remains base-only with a pending request.
        let budget = 2 * base_bytes + COARSE_INDEX_BYTES;
        let (live, pending) =
            reconcile_lod_residency(&renderer, &device, &mut models, &requested, 0, budget);
        assert_eq!(live, budget);
        assert_eq!(pending, BTreeSet::from([(key_b.clone(), 1)]));
        assert!(lod_bundle(&models[&key_a]).level(1).is_some());
        assert!(lod_bundle(&models[&key_b]).level(1).is_none());

        // Moving the request to B evicts A's stale optional level before loading B.
        requested.clear();
        requested.insert(key_b.clone(), BTreeSet::from([1]));
        let (live, pending) =
            reconcile_lod_residency(&renderer, &device, &mut models, &requested, 0, budget);
        assert_eq!(live, budget);
        assert!(pending.is_empty());
        assert!(lod_bundle(&models[&key_a]).level(1).is_none());
        assert!(lod_bundle(&models[&key_b]).level(1).is_some());

        // One byte short rejects admission, evicts the old optional level and
        // keeps both models drawable at their base geometry.
        requested.clear();
        requested.insert(key_a.clone(), BTreeSet::from([1]));
        requested.insert(key_b.clone(), BTreeSet::from([1]));
        let (live, pending) =
            reconcile_lod_residency(&renderer, &device, &mut models, &requested, 0, budget - 1);
        assert_eq!(live, 2 * base_bytes);
        assert_eq!(
            pending,
            BTreeSet::from([(key_a.clone(), 1), (key_b.clone(), 1)])
        );
        assert!(lod_bundle(&models[&key_a]).level(1).is_none());
        assert!(lod_bundle(&models[&key_b]).level(1).is_none());

        // Restoring the budget loads both optional levels again.
        let (live, pending) = reconcile_lod_residency(
            &renderer,
            &device,
            &mut models,
            &requested,
            0,
            budget + COARSE_INDEX_BYTES,
        );
        assert_eq!(live, budget + COARSE_INDEX_BYTES);
        assert!(pending.is_empty());
        assert!(lod_bundle(&models[&key_a]).level(1).is_some());
        assert!(lod_bundle(&models[&key_b]).level(1).is_some());

        // No request evicts every optional level and returns to mandatory bytes.
        let (live, pending) =
            reconcile_lod_residency(&renderer, &device, &mut models, &BTreeMap::new(), 0, budget);
        assert_eq!(live, 2 * base_bytes);
        assert!(pending.is_empty());
        assert!(lod_bundle(&models[&key_a]).level(1).is_none());
        assert!(lod_bundle(&models[&key_b]).level(1).is_none());
    }

    fn write_lod_project(root: &Path) {
        let (_, archive) = fixture_archive();
        std::fs::write(root.join("base.obj"), SQUARE_OBJ).unwrap();
        std::fs::write(root.join("proof.lod"), archive).unwrap();
        std::fs::write(
            root.join("mesh.vmodel"),
            br#"{"version":1,"base":"base.obj","certificate":"proof.lod"}"#,
        )
        .unwrap();
        std::fs::write(
            root.join("assets.json"),
            br#"{"version":1,"assets":[{"asset":"mesh","source":"mesh.vmodel"}]}"#,
        )
        .unwrap();
        let camera = |distance: f32| {
            serde_json::json!({
                "legacy": false,
                "perspective": true,
                "target": [0.5, 0.5, 0.0],
                "distance": distance,
                "yaw": 0.0,
                "pitch": 0.0
            })
        };
        let object = |id: &str, components: serde_json::Value| {
            serde_json::json!({
                "id": id,
                "parent": null,
                "name": id,
                "active": true,
                "translation": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0],
                "components": components
            })
        };
        let scene = serde_json::json!({
            "version": 1,
            "objects": [
                object("mesh-object", serde_json::json!({"editor.model.v1": "mesh"})),
                object(
                    "primary-camera",
                    serde_json::json!({
                        "editor.camera.v1": camera(1000.0),
                        "game.follow-camera.v1": {
                            "target": "mesh-object",
                            "offset": [0.0, 0.0, 0.0],
                            "half_life": 0.1
                        },
                        "game.active-camera.v1": null
                    })
                ),
                object(
                    "secondary-camera",
                    serde_json::json!({
                        "editor.camera.v1": camera(1.0),
                        "game.follow-camera.v1": {
                            "target": "mesh-object",
                            "offset": [0.0, 0.0, 0.0],
                            "half_life": 0.1
                        },
                        "game.secondary-camera.v1": null
                    })
                )
            ]
        });
        std::fs::write(
            root.join("main.scene.json"),
            serde_json::to_vec(&scene).unwrap(),
        )
        .unwrap();
        std::fs::write(
            root.join("project.voxy"),
            br#"{"version":1,"name":"LodPlayer","asset_manifest":"assets.json","startup_scene":"main.scene.json"}"#,
        )
        .unwrap();
    }

    fn part_project(root: &Path, assets: &str, objects: serde_json::Value) {
        std::fs::write(root.join("assets.json"), assets.as_bytes()).unwrap();
        std::fs::write(
            root.join("main.scene.json"),
            serde_json::to_vec(&serde_json::json!({"version": 1, "objects": objects})).unwrap(),
        )
        .unwrap();
        std::fs::write(
            root.join("project.voxy"),
            br#"{"version":1,"name":"PartsPlayer","asset_manifest":"assets.json","startup_scene":"main.scene.json"}"#,
        )
        .unwrap();
    }

    fn start_project(root: &Path) -> Result<crate::runtime::StandaloneRuntime, String> {
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(root, &registry)?;
        crate::runtime::StandaloneRuntime::start(registry, project, false)
    }

    fn part_object(id: &str, parent: Option<&str>, node: u32) -> serde_json::Value {
        serde_json::json!({
            "id": id,
            "parent": parent,
            "name": id,
            "active": true,
            "translation": [0.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, 0.0, 1.0],
            "scale": [1.0, 1.0, 1.0],
            "components": {
                "editor.model.v1": "mesh",
                "editor.model-part.v1": {"node": node},
            }
        })
    }

    fn copy_project_files(source: &Path, target: &Path) {
        std::fs::create_dir_all(target).unwrap();
        for name in [
            "base.glb",
            "base.obj",
            "proof.lod",
            "model.vmodel",
            "assets.json",
            "project.voxy",
            "main.scene.json",
        ] {
            let path = source.join(name);
            if path.is_file() {
                std::fs::copy(path, target.join(name)).unwrap();
            }
        }
    }

    #[test]
    fn model_part_projects_validate_static_nodes_and_reject_unsupported_bases() {
        let dir = TempDir::new("parts");
        std::fs::copy(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../voxy_editor/examples/scene3d/assembly.glb"),
            dir.0.join("assembly.glb"),
        )
        .unwrap();
        let assets = r#"{"version":1,"assets":[{"asset":"mesh","source":"assembly.glb"}]}"#;
        part_project(
            &dir.0,
            assets,
            serde_json::json!([
                {"id": "whole", "parent": null, "name": "whole", "active": true,
                 "translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 1.0],
                 "scale": [1.0, 1.0, 1.0], "components": {"editor.model.v1": "mesh"}},
                part_object("direct", None, 1),
                part_object("root-container", None, 0),
                part_object("container", None, u32::MAX),
                part_object("child", Some("container"), 2),
            ]),
        );
        // Whole models, direct parts and expanded-hierarchy containers/children
        // all validate; node 0 is a non-mesh root and node 1/2 are mesh nodes.
        let runtime = start_project(&dir.0).expect("valid part project must start");
        drop(runtime);

        part_project(
            &dir.0,
            assets,
            serde_json::json!([part_object("bad", None, 99)]),
        );
        let Err(error) = start_project(&dir.0) else {
            panic!("invalid model part must reject");
        };
        assert!(error.contains("missing model part 99"), "{error}");

        // Animated `.vmodel` bases require whole-model owners.
        let docs = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/engine-status-2026-12-12/vmodel");
        let skinned = TempDir::new("parts-skinned");
        copy_project_files(&docs.join("skinned/project"), &skinned.0);
        let mut scene: serde_json::Value =
            serde_json::from_slice(&std::fs::read(skinned.0.join("main.scene.json")).unwrap())
                .unwrap();
        scene["objects"][0]["components"]["editor.model-part.v1"] = serde_json::json!({"node": 0});
        std::fs::write(
            skinned.0.join("main.scene.json"),
            serde_json::to_vec(&scene).unwrap(),
        )
        .unwrap();
        let Err(error) = start_project(&skinned.0) else {
            panic!("animated model part must reject");
        };
        assert!(
            error.contains("animated models require a whole-model owner"),
            "{error}"
        );

        // OBJ bases have no glTF node hierarchy.
        let obj = TempDir::new("parts-obj");
        copy_project_files(&docs.join("project"), &obj.0);
        let mut scene: serde_json::Value =
            serde_json::from_slice(&std::fs::read(obj.0.join("main.scene.json")).unwrap()).unwrap();
        scene["objects"][0]["components"]["editor.model-part.v1"] = serde_json::json!({"node": 0});
        std::fs::write(
            obj.0.join("main.scene.json"),
            serde_json::to_vec(&scene).unwrap(),
        )
        .unwrap();
        let Err(error) = start_project(&obj.0) else {
            panic!("OBJ model part must reject");
        };
        assert!(
            error.contains("model part selection requires a glTF hierarchy"),
            "{error}"
        );
    }

    #[test]
    #[ignore = "requires a real GPU adapter"]
    #[expect(
        clippy::too_many_lines,
        reason = "one offscreen frame sequence checks selection, eviction, budget and recovery"
    )]
    fn offscreen_lod_selects_evicts_falls_back_and_recovers() {
        let dir = TempDir::new("offscreen");
        write_lod_project(&dir.0);
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(&dir.0, &registry).unwrap();
        let mut runtime =
            crate::runtime::StandaloneRuntime::start(registry, project, false).unwrap();
        let mut target = OffscreenRenderer::create_for_test(&mut runtime, VIEWPORT).unwrap();
        let key = ("mesh".to_owned(), None);
        let owner = runtime
            .project
            .loaded
            .graph
            .components::<String>()
            .find_map(|(owner, id)| (id == "mesh").then_some(owner))
            .unwrap();

        // Primary camera is far (coarse), secondary is near (base); both
        // views share one bundle and keep both requested levels resident.
        target.submit(&mut runtime, false).unwrap();
        let base_bytes;
        {
            let gfx = target.graphics();
            assert_eq!(
                gfx.lod_history
                    .get(&(PRIMARY_VIEW, owner))
                    .and_then(SceneLodHistory::previous),
                Some(1)
            );
            assert_eq!(
                gfx.lod_history
                    .get(&(SECONDARY_VIEW, owner))
                    .and_then(SceneLodHistory::previous),
                Some(0)
            );
            let bundle = lod_bundle(&gfx.models[&key]);
            assert!(bundle.has_certified_geometric_errors());
            assert_eq!(bundle.level_count(), 2);
            assert!(bundle.level(1).is_some());
            base_bytes = bundle.level(0).unwrap().allocation_bytes();
            assert_eq!(bundle.allocation_bytes(), base_bytes + COARSE_INDEX_BYTES);
        }

        // A budget that admits base geometry only rejects the optional level;
        // the far view falls back to base without an error.
        target.graphics_mut().geometry_budget = Some(base_bytes);
        target.submit(&mut runtime, false).unwrap();
        {
            let gfx = target.graphics();
            assert_eq!(
                gfx.lod_history
                    .get(&(PRIMARY_VIEW, owner))
                    .and_then(SceneLodHistory::previous),
                Some(0)
            );
            assert_eq!(
                gfx.lod_history
                    .get(&(SECONDARY_VIEW, owner))
                    .and_then(SceneLodHistory::previous),
                Some(0)
            );
            let bundle = lod_bundle(&gfx.models[&key]);
            assert!(bundle.level(1).is_none());
            assert_eq!(bundle.allocation_bytes(), base_bytes);
        }

        // Restoring the budget re-admits the far view, then moving the primary
        // camera near evicts the unrequested coarse level again.
        target.graphics_mut().geometry_budget = Some(DEFAULT_GEOMETRY_BUDGET_BYTES);
        target.submit(&mut runtime, false).unwrap();
        {
            let gfx = target.graphics();
            assert_eq!(
                gfx.lod_history
                    .get(&(PRIMARY_VIEW, owner))
                    .and_then(SceneLodHistory::previous),
                Some(1)
            );
            assert!(lod_bundle(&gfx.models[&key]).level(1).is_some());
        }
        runtime.zoom_camera(0.001);
        target.submit(&mut runtime, false).unwrap();
        {
            let gfx = target.graphics();
            assert_eq!(
                gfx.lod_history
                    .get(&(PRIMARY_VIEW, owner))
                    .and_then(SceneLodHistory::previous),
                Some(0)
            );
            assert_eq!(
                gfx.lod_history
                    .get(&(SECONDARY_VIEW, owner))
                    .and_then(SceneLodHistory::previous),
                Some(0)
            );
            let bundle = lod_bundle(&gfx.models[&key]);
            assert!(bundle.level(1).is_none());
            assert_eq!(bundle.allocation_bytes(), base_bytes);
        }
        runtime.zoom_camera(1000.0);
        target.submit(&mut runtime, false).unwrap();
        {
            let gfx = target.graphics();
            assert_eq!(
                gfx.lod_history
                    .get(&(PRIMARY_VIEW, owner))
                    .and_then(SceneLodHistory::previous),
                Some(1)
            );
            assert!(lod_bundle(&gfx.models[&key]).level(1).is_some());
        }
        let png = target.png().unwrap();
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[test]
    #[ignore = "requires a real GPU adapter"]
    fn offscreen_selected_model_parts_render_only_selected_nodes() {
        // Reuses the checked-in part fixture package: whole certified static
        // LOD instances (near/far), direct vmodel/raw GLB parts, an expanded
        // hierarchy container with two children and an empty container.
        let viewport = [960_u32, 540_u32];
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/engine-status-2026-12-12/vmodel/parts/browser-model-parts.vpak");
        let registry = crate::loader::build_player_registry().unwrap();
        let project = crate::loader::LoadedPlayerProject::open(&fixture, &registry).unwrap();
        let mut runtime =
            crate::runtime::StandaloneRuntime::start(registry, project, false).unwrap();
        let mut target = OffscreenRenderer::create_for_test(&mut runtime, viewport).unwrap();
        target.submit(&mut runtime, false).unwrap();
        let png = target.png().unwrap();
        let image = image::load_from_memory(&png).unwrap().to_rgba8();
        let (width, height) = image.dimensions();
        assert_eq!((width, height), (viewport[0], viewport[1]));
        let pixels_per_unit = (height as f32 / 2.0) / (8.0 * 0.577_350_269_189_625_7);
        let classify = |x: u32, y: u32| -> (u32, u32) {
            let pixel = image.get_pixel(x, y).0;
            let (r, g, b) = (
                f32::from(pixel[0]),
                f32::from(pixel[1]),
                f32::from(pixel[2]),
            );
            (
                u32::from(r >= 70.0 && r >= 1.4 * g && r >= 1.4 * b),
                u32::from(g >= 70.0 && g >= 1.4 * r && g >= 1.4 * b),
            )
        };
        let count = |center: [f32; 2], half_width: f32, half_height: f32| -> (u32, u32) {
            let left =
                ((width as f32 / 2.0) + (center[0] - half_width) * pixels_per_unit).max(0.0) as u32;
            let right = ((width as f32 / 2.0) + (center[0] + half_width) * pixels_per_unit)
                .min(width as f32 - 1.0) as u32;
            let top = ((height as f32 / 2.0) - (center[1] + half_height) * pixels_per_unit).max(0.0)
                as u32;
            let bottom = ((height as f32 / 2.0) - (center[1] - half_height) * pixels_per_unit)
                .min(height as f32 - 1.0) as u32;
            let mut red = 0;
            let mut green = 0;
            for y in top..=bottom {
                for x in left..=right {
                    let (is_red, is_green) = classify(x, y);
                    red += is_red;
                    green += is_green;
                }
            }
            (red, green)
        };
        // Direct node 2 (green) and raw GLB node 1 (red) must not leak the
        // other node's color (whole-model rendering would show both).
        let (red, green) = count([5.8, 0.9], 0.75, 0.75);
        assert_eq!(red, 0, "part-direct leaked red: {red}");
        assert!(green >= 60, "part-direct missing green: {green}");
        let (red, green) = count([-5.8, -2.6], 0.75, 0.75);
        assert!(red >= 60, "part-raw missing red: {red}");
        assert_eq!(green, 0, "part-raw leaked green: {green}");
        // Expanded-hierarchy container draws nothing; its children draw parts.
        let (red, green) = count([-0.3, -3.2], 0.75, 0.75);
        assert!(red >= 60, "hier-left missing red: {red}");
        assert_eq!(green, 0, "hier-left leaked green: {green}");
        let (red, green) = count([3.3, -3.2], 0.75, 0.75);
        assert_eq!(red, 0, "hier-right leaked red: {red}");
        assert!(green >= 60, "hier-right missing green: {green}");
        let (red, green) = count([2.4, 2.4], 1.1, 0.6);
        assert_eq!((red, green), (0, 0), "empty container drew geometry");
        // Whole certified-LOD instances still render both nodes.
        let (red, green) = count([-3.6, 1.2], 3.6, 2.0);
        assert!(
            red >= 100 && green >= 100,
            "whole-near missing colors: {red}/{green}"
        );
        let (red, green) = count([5.8, 2.6], 0.65, 0.35);
        assert!(
            red >= 10 && green >= 10,
            "whole-far missing colors: {red}/{green}"
        );
    }

    #[test]
    #[ignore = "requires a real GPU adapter"]
    #[expect(
        clippy::too_many_lines,
        reason = "single Metal offscreen fixture checks whole and per-part textured LOD bindings"
    )]
    fn offscreen_textured_certified_lod_and_per_part_lod_keep_bindings() {
        let viewport = [960_u32, 540_u32];
        let render = |relative: &str| {
            let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/engine-status-2026-12-12/vmodel")
                .join(relative);
            let registry = crate::loader::build_player_registry().unwrap();
            let project = crate::loader::LoadedPlayerProject::open(&fixture, &registry).unwrap();
            let mut runtime =
                crate::runtime::StandaloneRuntime::start(registry, project, false).unwrap();
            let mut target = OffscreenRenderer::create_for_test(&mut runtime, viewport).unwrap();
            target.submit(&mut runtime, false).unwrap();
            let png = target.png().unwrap();
            let image = image::load_from_memory(&png).unwrap().to_rgba8();
            let gfx = target.graphics();
            let mut histories: Vec<_> = gfx
                .lod_history
                .values()
                .map(voxy_render::SceneLodHistory::previous)
                .collect();
            histories.sort();
            let mut models: Vec<_> = gfx
                .models
                .iter()
                .map(|(key, model)| {
                    let (lod, coarse) = match model.parts.first().map(|part| &part.geometry) {
                        Some(super::lod::UploadedGeometry::Lod { bundle, .. }) => {
                            (true, bundle.level(1).is_some())
                        }
                        _ => (false, false),
                    };
                    (key.0.clone(), key.1, lod, coarse)
                })
                .collect();
            models.sort();
            (image, histories, models)
        };
        let count = |image: &image::RgbaImage,
                     center: [f32; 2],
                     half_width: f32,
                     half_height: f32|
         -> (u32, u32) {
            let (width, height) = image.dimensions();
            let pixels_per_unit = (height as f32 / 2.0) / (8.0 * 0.577_350_269_189_625_7);
            let left =
                ((width as f32 / 2.0) + (center[0] - half_width) * pixels_per_unit).max(0.0) as u32;
            let right = ((width as f32 / 2.0) + (center[0] + half_width) * pixels_per_unit)
                .min(width as f32 - 1.0) as u32;
            let top = ((height as f32 / 2.0) - (center[1] + half_height) * pixels_per_unit).max(0.0)
                as u32;
            let bottom = ((height as f32 / 2.0) - (center[1] - half_height) * pixels_per_unit)
                .min(height as f32 - 1.0) as u32;
            let mut red = 0;
            let mut green = 0;
            for y in top..=bottom {
                for x in left..=right {
                    let pixel = image.get_pixel(x, y).0;
                    let (r, g, b) = (
                        f32::from(pixel[0]),
                        f32::from(pixel[1]),
                        f32::from(pixel[2]),
                    );
                    red += u32::from(r >= 70.0 && r >= 1.4 * g && r >= 1.4 * b);
                    green += u32::from(g >= 70.0 && g >= 1.4 * r && g >= 1.4 * b);
                }
            }
            (red, green)
        };
        // Textured certified fixtures: embedded GLB texture (auto whole binding)
        // and explicit OBJ recipe texture keep left-red/right-green on base and
        // coarse levels alike.
        let (image, histories, _) = render("textured/browser-textured-vmodel.vpak");
        assert_eq!(
            histories,
            vec![Some(0), Some(0), Some(1), Some(1)],
            "textured LOD selections"
        );
        for (name, _center, half_red, half_green, minimum) in [
            ("gltf-near", [-3.6, 0.5], [-4.6, 0.5], [-2.6, 0.5], 300),
            ("obj-near", [3.6, 0.5], [2.6, 0.5], [4.6, 0.5], 300),
            ("gltf-far", [-5.0, -3.6], [-5.125, -3.6], [-4.875, -3.6], 20),
            ("obj-far", [5.0, -3.6], [4.875, -3.6], [5.125, -3.6], 20),
        ] {
            let (half_width, half_height) = if minimum > 100 {
                (0.8, 1.8)
            } else {
                (0.1, 0.18)
            };
            let (red, green) = count(&image, half_red, half_width, half_height);
            assert!(red >= minimum, "{name} left red: {red}");
            assert_eq!(green, 0, "{name} left leaked green: {green}");
            let (red, green) = count(&image, half_green, half_width, half_height);
            assert!(green >= minimum, "{name} right green: {green}");
            assert_eq!(red, 0, "{name} right leaked red: {red}");
        }
        // Per-part static LOD: near part keeps LOD0 (coarse evicted, separate
        // bundle), far part streams LOD1; raw-GLB part stays base geometry.
        let (image, histories, models) = render("parts-lod/browser-parts-lod.vpak");
        assert_eq!(histories, vec![Some(0), Some(1)], "per-part LOD selections");
        assert_eq!(
            models,
            vec![
                ("mesh".into(), Some(1), true, true),
                ("mesh".into(), Some(2), true, false),
                ("raw".into(), Some(2), false, false),
            ]
        );
        let (red, green) = count(&image, [3.6, 0.5], 2.0, 2.0);
        assert_eq!(red, 0, "part-near leaked red: {red}");
        assert!(green >= 200, "part-near missing green: {green}");
        let (red, green) = count(&image, [-3.6, 0.5], 2.0, 2.0);
        assert_eq!(red, 0, "part-fallback leaked red: {red}");
        assert!(green >= 200, "part-fallback missing green: {green}");
        let (red, green) = count(&image, [-5.5, -3.7], 0.4, 0.4);
        assert!(red >= 20, "part-far missing red: {red}");
        assert_eq!(green, 0, "part-far leaked green: {green}");
    }
}

#[cfg(test)]
mod control_tests {
    use super::*;

    fn checkbox(checked: bool) -> UiControl {
        UiControl::checkbox(checked)
    }

    #[test]
    fn control_overlays_draw_checked_box_and_slider_knob() {
        let mut rects = Vec::new();
        append_control_rects(
            &mut rects,
            &checkbox(true),
            (1.0, true),
            [0.0, 0.0, 100.0, 40.0],
            true,
        );
        assert_eq!(rects.len(), 1);
        assert!(rects[0].0[0] > 0.0 && rects[0].0[2] < 100.0);

        rects.clear();
        let slider = UiControl::slider(5.0, 0.0, 10.0, 0.0).unwrap();
        append_control_rects(
            &mut rects,
            &slider,
            (5.0, false),
            [0.0, 0.0, 200.0, 40.0],
            true,
        );
        assert_eq!(rects.len(), 2);
        assert!((rects[0].0[0] - 0.0).abs() < f32::EPSILON);
        assert!((rects[0].0[2] - 100.0).abs() < f32::EPSILON);
        assert!((rects[1].0[0] - 91.0).abs() < f32::EPSILON);
        assert!((rects[1].0[2] - 18.0).abs() < f32::EPSILON);

        rects.clear();
        append_control_rects(
            &mut rects,
            &checkbox(false),
            (0.0, false),
            [0.0, 0.0, 100.0, 40.0],
            false,
        );
        assert_eq!(rects.len(), 1);
        assert!(rects[0].1[3] < 0.35);
    }

    #[test]
    fn slider_direction_moves_native_overlay_fill_and_knob() {
        let mut rects = Vec::new();
        let rtl = UiControl::slider(2.5, 0.0, 10.0, 0.0)
            .unwrap()
            .with_direction(voxy_gameplay::UiControlDirection::RightToLeft);
        append_control_rects(
            &mut rects,
            &rtl,
            (2.5, false),
            [0.0, 0.0, 200.0, 40.0],
            true,
        );
        assert_eq!(rects.len(), 2);
        assert!((rects[0].0[0] - 150.0).abs() < f32::EPSILON);
        assert!((rects[0].0[2] - 50.0).abs() < f32::EPSILON);
        assert!((rects[1].0[0] - 141.0).abs() < f32::EPSILON);

        rects.clear();
        let btt = UiControl::slider(2.5, 0.0, 10.0, 0.0)
            .unwrap()
            .with_direction(voxy_gameplay::UiControlDirection::BottomToTop);
        append_control_rects(
            &mut rects,
            &btt,
            (2.5, false),
            [0.0, 0.0, 40.0, 200.0],
            true,
        );
        assert_eq!(rects.len(), 2);
        assert!((rects[0].0[0] - 16.0).abs() < f32::EPSILON);
        assert!((rects[0].0[1] - 150.0).abs() < f32::EPSILON);
        assert!((rects[0].0[3] - 50.0).abs() < f32::EPSILON);
        assert!((rects[1].0[1] - 141.0).abs() < f32::EPSILON);
    }

    #[test]
    fn focus_ring_emits_four_border_rects() {
        let mut rects = Vec::new();
        append_focus_ring(&mut rects, [10.0, 20.0, 100.0, 40.0]);
        assert_eq!(rects.len(), 4);
        assert_eq!(rects[0].0, [10.0, 20.0, 100.0, 2.0]);
        assert_eq!(rects[1].0, [10.0, 58.0, 100.0, 2.0]);
        assert_eq!(rects[2].0, [10.0, 22.0, 2.0, 36.0]);
        assert_eq!(rects[3].0, [108.0, 22.0, 2.0, 36.0]);
        rects.clear();
        append_focus_ring(&mut rects, [0.0, 0.0, 0.0, 10.0]);
        assert!(rects.is_empty());
    }
    #[test]
    fn particle_sprites_project_fade_and_sort_far_to_near() {
        let particle = |x: f32, z: f32, age: f32| voxy_gameplay::Particle3D {
            position: [x, 0.0, z],
            velocity: [0.0; 3],
            age,
            lifetime: 1.0,
            color: [1.0, 1.0, 1.0, 1.0],
            end_color: [1.0, 1.0, 1.0, 1.0],
            size: 10.0,
            end_size: 10.0,
            damping: 0.0,
            rotation: 0.0,
            angular_velocity: 0.0,
        };
        let sprites = particle_sprites(
            &[
                particle(0.0, 0.2, 0.5),
                particle(2.0, 0.5, 0.0),
                particle(0.0, 0.8, 0.0),
            ],
            Mat4::IDENTITY,
            Vec2::new(100.0, 100.0),
        );
        assert_eq!(sprites.len(), 2);
        assert_eq!(sprites[0].rect, [45.0, 45.0, 10.0, 10.0]);
        assert_eq!(sprites[0].color[3], 1.0);
        assert_eq!(sprites[1].rect, [45.0, 45.0, 10.0, 10.0]);
        assert!((sprites[1].color[3] - 0.5).abs() < 1e-6);
        assert_eq!(sprites[0].rotation, 0.0);
    }
    #[test]
    fn particle_sprites_interpolate_color_and_size() {
        let particle = voxy_gameplay::Particle3D {
            position: [0.0, 0.0, 0.5],
            velocity: [0.0; 3],
            age: 0.5,
            lifetime: 1.0,
            color: [1.0, 0.0, 0.0, 1.0],
            end_color: [0.0, 0.0, 1.0, 1.0],
            size: 10.0,
            end_size: 20.0,
            damping: 0.0,
            rotation: 0.0,
            angular_velocity: 0.0,
        };
        let sprites = particle_sprites(&[particle], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(sprites.len(), 1);
        assert_eq!(sprites[0].rect, [42.5, 42.5, 15.0, 15.0]);
        assert!((sprites[0].color[0] - 0.5).abs() < 1e-6);
        assert!((sprites[0].color[2] - 0.5).abs() < 1e-6);
        assert!((sprites[0].color[3] - 0.5).abs() < 1e-6);
    }
    #[test]
    fn particle_sprites_preserve_billboard_rotation() {
        let particle = voxy_gameplay::Particle3D {
            position: [0.0, 0.0, 0.5],
            velocity: [0.0; 3],
            age: 0.0,
            lifetime: 1.0,
            color: [1.0; 4],
            end_color: [1.0; 4],
            size: 10.0,
            end_size: 10.0,
            damping: 0.0,
            rotation: 1.25,
            angular_velocity: 2.5,
        };
        let sprites = particle_sprites(&[particle], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(sprites.len(), 1);
        assert_eq!(sprites[0].rect, [45.0, 45.0, 10.0, 10.0]);
        assert_eq!(sprites[0].rotation, 1.25);
    }
    #[test]
    fn particle_trail_quads_project_tapered_rotated_ribbons() {
        let vertex = |position, color, width| voxy_gameplay::ParticleTrailVertex3D {
            position,
            color,
            width,
        };
        let strip = voxy_gameplay::ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.5, 0.0, 0.5], [1.0, 0.0, 0.0, 0.0], 0.0),
                vertex([0.5, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0], 4.0),
            ],
        };
        let quads = particle_trail_quads(&[strip], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(quads.len(), 1);
        for (actual, expected) in quads[0].rect.iter().zip([25.0, 49.0, 50.0, 2.0]) {
            assert!((actual - expected).abs() < 1.0e-4, "{actual} vs {expected}");
        }
        assert_eq!(quads[0].color, [0.5, 0.0, 0.5, 0.5]);
        assert_eq!(quads[0].rotation, 0.0);

        // Screen points (40, 50) -> (50, 40): up-and-right is a positive angle
        // in the sprite's clip-space (y up) rotation convention.
        let diagonal = voxy_gameplay::ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.2, 0.0, 0.5], [1.0; 4], 2.0),
                vertex([0.0, 0.2, 0.5], [1.0; 4], 2.0),
            ],
        };
        let quads = particle_trail_quads(&[diagonal], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(quads.len(), 1);
        assert!((quads[0].rotation - std::f32::consts::FRAC_PI_4).abs() < 1.0e-5);
        assert!((quads[0].rect[0] - (45.0 - 200.0_f32.sqrt() * 0.5)).abs() < 1.0e-4);
        assert!((quads[0].rect[1] - (45.0 - 1.0)).abs() < 1.0e-4);
    }
    #[test]
    fn particle_trail_quads_sort_far_to_near_and_cull_offscreen() {
        let vertex = |position, color, width| voxy_gameplay::ParticleTrailVertex3D {
            position,
            color,
            width,
        };
        let strip = |z: f32, half_x: f32| voxy_gameplay::ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-half_x, 0.0, z], [1.0; 4], 2.0),
                vertex([half_x, 0.0, z], [1.0; 4], 2.0),
            ],
        };
        let quads = particle_trail_quads(
            &[strip(0.2, 0.5), strip(0.8, 0.25)],
            Mat4::IDENTITY,
            Vec2::new(100.0, 100.0),
        );
        assert_eq!(quads.len(), 2);
        assert!(quads[0].rect[2] < quads[1].rect[2], "far strip is first");
        assert!((quads[0].rect[2] - 25.0).abs() < 1.0e-4);
        assert!((quads[1].rect[2] - 50.0).abs() < 1.0e-4);

        let offscreen = voxy_gameplay::ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([2.0, 0.0, 0.5], [1.0; 4], 2.0),
                vertex([3.0, 0.0, 0.5], [1.0; 4], 2.0),
            ],
        };
        let behind = voxy_gameplay::ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([0.0, 0.0, -1.0], [1.0; 4], 2.0),
                vertex([0.0, 0.0, -2.0], [1.0; 4], 2.0),
            ],
        };
        let zero_width = voxy_gameplay::ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.5, 0.0, 0.5], [1.0; 4], 0.0),
                vertex([0.5, 0.0, 0.5], [1.0; 4], 0.0),
            ],
        };
        let single = voxy_gameplay::ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![vertex([0.0, 0.0, 0.5], [1.0; 4], 2.0)],
        };
        assert!(
            particle_trail_quads(
                &[offscreen, behind, zero_width, single],
                Mat4::IDENTITY,
                Vec2::new(100.0, 100.0),
            )
            .is_empty()
        );
    }
    #[test]
    fn particle_trail_quads_keep_the_legacy_untextured_bits() {
        let vertex = |position, color, width| voxy_gameplay::ParticleTrailVertex3D {
            position,
            color,
            width,
        };
        // Horizontal strip: screen (25, 50) -> (75, 50), mean width 2, averaged
        // endpoint colour and average depth 0.5. These are the exact bit values
        // the pre-shared legacy implementation produced.
        let strip = voxy_gameplay::ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.5, 0.0, 0.5], [1.0, 0.0, 0.0, 0.0], 0.0),
                vertex([0.5, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0], 4.0),
            ],
        };
        let quads = particle_trail_quads(&[strip], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(quads.len(), 1);
        assert_eq!(
            quads[0].rect.map(f32::to_bits),
            [25.0_f32, 49.0, 50.0, 2.0].map(f32::to_bits)
        );
        assert_eq!(
            quads[0].color.map(f32::to_bits),
            [0.5_f32, 0.0, 0.5, 0.5].map(f32::to_bits)
        );
        // The legacy vertical sign flip yields -0.0 for a horizontal ribbon.
        assert_eq!(quads[0].rotation.to_bits(), (-0.0_f32).to_bits());
    }
    #[test]
    fn tooltip_rect_clamps_inside_the_viewport() {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        let tooltip = voxy_gameplay::UiTooltipView {
            owner,
            text: "Open settings".into(),
            font: "interface".into(),
            anchor: [90.0, 90.0, 10.0, 10.0],
        };
        let font = crate::runtime::load_controls_font().unwrap();
        let (snapshot, label) = tooltip.prepare([100., 100.], &font).unwrap().unwrap();
        let plate = &snapshot.elements[0];
        assert!(plate.descriptor.color[3] > 0.9);
        let rect = plate.rect;
        for glyph in label.run.glyphs() {
            for axis in 0..2 {
                let start = label.origin[axis] + glyph.origin[axis];
                let end = start + glyph.region.size[axis] as f32;
                assert!(start >= rect[axis] + 4. && end <= rect[axis] + rect[axis + 2] - 4.);
            }
        }
        assert!(rect[0] + rect[2] <= 100.0);
        assert!(rect[1] + rect[3] <= 100.0);
        assert!(rect[2] > 0.0 && rect[3] > 0.0);
        assert!(
            rect[1] + rect[3] < tooltip.anchor[1],
            "bottom tip covers its button"
        );
    }
    #[test]
    fn tooltip_shrinking_to_one_pixel_hides_the_overlay() {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let tooltip = voxy_gameplay::UiTooltipView {
            owner: scene.spawn(None, voxy_scene::Transform::default()).unwrap(),
            text: "Restart".into(),
            font: "interface".into(),
            anchor: [0., 0., 1., 1.],
        };
        let font = crate::runtime::load_controls_font().unwrap();
        for size in [[1., 1.], [39., 1280.], [800., 2.], [f32::NAN, 30.]] {
            assert!(tooltip.prepare(size, &font).unwrap().is_none());
        }
    }
    #[test]
    fn decal_mesh_builds_world_quad() {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                voxy_gameplay::Decal3D {
                    texture: None,
                    size: [2.0, 4.0],
                    color: [1.0, 0.5, 0.25, 1.0],
                    lifetime: None,
                    fade: true,
                },
            )
            .unwrap();
        let decals = voxy_gameplay::SceneDecals::build(&scene).unwrap();
        let mesh = decal::build_decal_mesh(&scene, &decals, None)
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        assert_eq!(mesh.indices().len(), 6);
        assert!(mesh.vertices()[0].position[2] > 0.0);
        assert_eq!(mesh.authored_normals().unwrap()[0], [0.0, 0.0, 1.0]);
    }
    #[test]
    fn decal_mesh_sorts_far_to_near_for_primary_eye() {
        let mut scene = voxy_scene::SceneGraph::new(2);
        for z in [1.0_f32, 5.0] {
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: Vec3::new(0.0, 0.0, z),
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
        let decals = voxy_gameplay::SceneDecals::build(&scene).unwrap();
        let mesh = decal::build_decal_mesh(&scene, &decals, Some(Vec3::new(0.0, 0.0, 10.0)))
            .unwrap()
            .unwrap();
        assert!((mesh.vertices()[0].position[2] - 1.001).abs() < 1e-4);
        assert!((mesh.vertices()[4].position[2] - 5.001).abs() < 1e-4);
    }
    #[test]
    fn animated_model_cpu_poses_differ_between_times() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../voxy_render/examples/assets/fox/Fox.glb");
        let raw = std::fs::read(path).unwrap();
        let asset = ModelAsset::parse_animated(
            &raw,
            &[],
            voxy_model::ModelLimits {
                bytes: 32 * 1024 * 1024,
                vertices: 65_536,
                indices: 196_608,
                keys: 65_536,
            },
        )
        .unwrap();
        let first = asset.sample_pose(Some(0), 0.0).unwrap();
        let second = asset.sample_pose(Some(0), 0.5).unwrap();
        let first_meshes = asset.scene_meshes(&first).unwrap();
        let second_meshes = asset.scene_meshes(&second).unwrap();
        assert_eq!(first_meshes.len(), second_meshes.len());
        assert!(first_meshes.iter().zip(&second_meshes).any(|(a, b)| {
            a.vertices()
                .iter()
                .zip(b.vertices())
                .any(|(a, b)| a.position != b.position)
        }));
    }
}

#[cfg(test)]
mod text_effect_tests {
    use super::*;
    use voxy_gameplay::{
        UiCanvasGroup, UiElement, UiRichText, UiText, UiTextBestFit, UiTextOutline, UiTextShadow,
    };

    fn effect_scene(with_outline: bool) -> voxy_scene::SceneGraph {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: "PLAY".into(),
                        size: 20.0,
                        color: [1.0, 0.9, 0.8, 1.0],
                    }),
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiCanvasGroup {
                    alpha: 0.5,
                    interactable: true,
                    blocks_raycasts: true,
                    ignore_parent_groups: false,
                },
            )
            .unwrap();
        if with_outline {
            scene
                .insert_component(
                    owner,
                    UiTextShadow {
                        offset: [2.0, 3.0],
                        color: [0.25, 0.5, 0.75, 0.8],
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    owner,
                    UiTextOutline {
                        color: [0.0, 0.0, 0.0, 1.0],
                        distance: 1.5,
                    },
                )
                .unwrap();
        }
        scene
    }

    #[test]
    fn native_text_passes_follow_shadow_outline_main_order_offsets_alpha_and_clip() {
        let font = crate::runtime::load_controls_font().unwrap();
        let scene = effect_scene(true);
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let element = &snapshot.elements[0];
        assert_eq!(label.clip, element.text_clip().unwrap());
        let layouts = ui_text_pass_layouts(label, element);
        assert_eq!(layouts.len(), 6);
        let offsets = [
            [2.0, 3.0],
            [-1.5, 0.0],
            [1.5, 0.0],
            [0.0, -1.5],
            [0.0, 1.5],
            [0.0, 0.0],
        ];
        for (layout, offset) in layouts.iter().zip(offsets) {
            assert!((layout.0[0] - (label.origin[0] + offset[0])).abs() < 1e-6);
            assert!((layout.0[1] - (label.origin[1] + offset[1])).abs() < 1e-6);
        }
        // CanvasGroup alpha multiplies shadow (0.8 * 0.5), outline (1.0 * 0.5)
        // and main text (1.0 * 0.5), but not the element fill which is zero.
        assert!((layouts[0].1[3] - 0.4).abs() < 1e-6, "{:?}", layouts[0].1);
        for layout in &layouts[1..5] {
            assert!((layout.1[3] - 0.5).abs() < 1e-6, "{:?}", layout.1);
            assert_eq!(layout.1, [0.0, 0.0, 0.0, 0.5]);
        }
        assert_eq!(layouts[5].1, [1.0, 0.9, 0.8, 0.5]);
        assert_eq!(layouts[0].1, [0.25, 0.5, 0.75, 0.4]);
    }

    #[test]
    fn native_legacy_label_keeps_one_main_pass_without_effect_fields() {
        let font = crate::runtime::load_controls_font().unwrap();
        let scene = effect_scene(false);
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let element = &snapshot.elements[0];
        assert!(element.text_shadow.is_none());
        assert!(element.text_outline.is_none());
        let layouts = ui_text_pass_layouts(&labels[0], element);
        assert_eq!(layouts.len(), 1);
        assert_eq!(layouts[0].0, labels[0].origin);
        assert_eq!(
            layouts[0].1,
            element.descriptor.text.as_ref().unwrap().color
        );
    }

    fn unicode_test_font() -> Option<voxy_text::TextFont> {
        let bytes = [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "C:/Windows/Fonts/arial.ttf",
        ]
        .iter()
        .find_map(|path| std::fs::read(path).ok())?;
        voxy_text::TextFont::parse(
            &bytes,
            voxy_text::FontLimits {
                max_font_bytes: 4 * 1024 * 1024,
                max_glyph_pixels: 16384,
                max_size: 128.0,
            },
        )
        .ok()
    }

    fn rich_effect_scene() -> (voxy_scene::SceneGraph, voxy_scene::NodeId) {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: "A <color=#ff0000>B</color>".into(),
                        size: 20.0,
                        color: [1.0, 0.9, 0.8, 0.6],
                    }),
                },
            )
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene
            .insert_component(
                owner,
                UiTextShadow {
                    offset: [2.0, 3.0],
                    color: [0.25, 0.5, 0.75, 0.8],
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextOutline {
                    color: [0.1, 0.2, 0.3, 1.0],
                    distance: 1.5,
                },
            )
            .unwrap();
        (scene, owner)
    }

    #[test]
    fn native_rich_text_tints_only_main_glyphs_by_source_cluster_byte_offset() {
        let Some(font) = unicode_test_font() else {
            eprintln!("skipping native rich text test: no Unicode system font");
            return;
        };
        let (mut scene, owner) = rich_effect_scene();
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let element = &snapshot.elements[0];
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "A B");
        assert_eq!(element.rich_text.as_deref().unwrap().len(), 1);
        // `cluster` is a source byte offset, not a glyph index: the space at
        // byte 1 is omitted and "B" carries cluster byte 2.
        let clusters = label
            .run
            .glyphs()
            .iter()
            .map(|glyph| glyph.cluster as usize)
            .collect::<Vec<_>>();
        assert_eq!(clusters, [0, 2]);
        let layouts = ui_text_pass_layouts(label, element);
        assert_eq!(layouts.len(), 6);
        // Shadow and four outline passes keep their uniform pass colours.
        for pass_index in 0..5 {
            let glyphs = ui_text_pass_glyphs(label, element, pass_index, 6).collect::<Vec<_>>();
            assert_eq!(glyphs.len(), label.run.glyphs().len());
            assert!(glyphs.iter().all(|glyph| glyph.color.is_none()));
        }
        assert_eq!(layouts[0].1, [0.25, 0.5, 0.75, 0.8]);
        for layout in &layouts[1..5] {
            assert_eq!(layout.1, [0.1, 0.2, 0.3, 1.0]);
        }
        let main = ui_text_pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
        for (glyph, shaped) in main.iter().zip(label.run.glyphs()) {
            if shaped.cluster == 2 {
                let color = glyph.color.expect("rich span glyph colour");
                assert_eq!([color[0], color[1], color[2]], [1.0, 0.0, 0.0]);
                assert!((color[3] - 0.6).abs() < f32::EPSILON);
            } else {
                assert!(glyph.color.is_none());
            }
        }
        // A legacy label leaves every glyph uncoloured so the main pass keeps
        // `UiText.color` exactly as before.
        scene.remove_component::<UiRichText>(owner).unwrap();
        let legacy = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let legacy_labels = prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
        let legacy_element = &legacy.elements[0];
        assert!(legacy_element.rich_text.is_none());
        assert!(
            ui_text_pass_glyphs(&legacy_labels[0], legacy_element, 5, 6)
                .all(|glyph| glyph.color.is_none())
        );
    }

    fn style_effect_scene(content: &str) -> (voxy_scene::SceneGraph, voxy_scene::NodeId) {
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                UiElement {
                    origin: [0.0; 2],
                    size: [1.0; 2],
                    color: [0.0; 4],
                    layer: 0,
                    enabled: true,
                    action: None,
                    text: Some(UiText {
                        font: "interface".into(),
                        content: content.into(),
                        size: 20.0,
                        color: [1.0, 0.9, 0.8, 0.6],
                    }),
                },
            )
            .unwrap();
        scene.insert_component(owner, UiRichText {}).unwrap();
        scene
            .insert_component(
                owner,
                UiTextShadow {
                    offset: [2.0, 3.0],
                    color: [0.25, 0.5, 0.75, 0.8],
                },
            )
            .unwrap();
        scene
            .insert_component(
                owner,
                UiTextOutline {
                    color: [0.1, 0.2, 0.3, 1.0],
                    distance: 1.5,
                },
            )
            .unwrap();
        (scene, owner)
    }

    #[test]
    fn native_rich_text_bold_adds_a_main_pass_copy_only() {
        let Some(font) = unicode_test_font() else {
            return;
        };
        let (scene, _) = style_effect_scene("<b>A</b> B");
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let element = &snapshot.elements[0];
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "A B");
        let shaped = label.run.glyphs();
        assert_eq!(shaped.len(), 2);
        assert_eq!((shaped[0].cluster, shaped[1].cluster), (0, 2));
        let layouts = ui_text_pass_layouts(label, element);
        assert_eq!(layouts.len(), 6);
        // Shadow and outline passes keep exactly one copy of each glyph.
        for pass_index in 0..5 {
            let glyphs = ui_text_pass_glyphs(label, element, pass_index, 6).collect::<Vec<_>>();
            assert_eq!(glyphs.len(), shaped.len());
            assert!(glyphs.iter().all(|glyph| glyph.color.is_none()));
        }
        let main = ui_text_pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
        assert_eq!(main.len(), 3, "two base glyphs plus one bold copy");
        assert_eq!(main[0].origin, shaped[0].origin);
        assert_eq!(
            main[1].origin,
            [
                shaped[0].origin[0] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[0],
                shaped[0].origin[1] + voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET[1],
            ]
        );
        assert_eq!(main[1].offset, shaped[0].region.origin);
        assert_eq!(main[1].size, shaped[0].region.size);
        assert_eq!(main[2].origin, shaped[1].origin);
        assert!(main.iter().all(|glyph| glyph.color.is_none()));

        // Legacy: no UiRichText, no bold copy and no colour.
        let (mut legacy, owner) = style_effect_scene("AB");
        legacy.remove_component::<UiRichText>(owner).unwrap();
        let legacy = voxy_gameplay::extract_scene_ui(&legacy, [128.0; 2], 1).unwrap();
        let legacy_labels = prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
        let legacy_main =
            ui_text_pass_glyphs(&legacy_labels[0], &legacy.elements[0], 5, 6).collect::<Vec<_>>();
        assert_eq!(legacy_main.len(), 2);
        assert!(legacy_main.iter().all(|glyph| glyph.color.is_none()));
        assert!(legacy.elements[0].rich_text.is_none());
    }

    #[test]
    fn native_rich_text_italic_shears_main_pass_only_and_bold_copies_shear_too() {
        let Some(font) = unicode_test_font() else {
            return;
        };
        let (scene, _) = style_effect_scene("<i>A</i> B");
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let element = &snapshot.elements[0];
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "A B");
        assert_eq!(label.run.glyphs().len(), 2);
        let slant = voxy_gameplay::UI_RICH_TEXT_ITALIC_SLANT;
        // Shadow and outline passes never shear, have no bold copy and keep
        // their un-styled glyph counts.
        for pass_index in 0..5 {
            let glyphs = ui_text_pass_glyphs(label, element, pass_index, 6).collect::<Vec<_>>();
            assert_eq!(glyphs.len(), label.run.glyphs().len());
            assert!(glyphs.iter().all(|glyph| glyph.shear == 0.0));
        }
        let main = ui_text_pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
        assert_eq!(main.len(), 2);
        assert_eq!(main[0].shear, slant);
        assert_eq!(main[1].shear, 0.0);
        assert_eq!(main[0].origin, label.run.glyphs()[0].origin);
        assert_eq!(main[1].origin, label.run.glyphs()[1].origin);

        // `<b><i>` composes: the bold copy is offset by the shared bold vector
        // and is sheared by the same slope as its base glyph.
        let (scene, _) = style_effect_scene("<b><i>A</i></b>");
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let element = &snapshot.elements[0];
        let shaped = label.run.glyphs();
        assert_eq!(shaped.len(), 1);
        let main = ui_text_pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
        assert_eq!(main.len(), 2, "italic base plus sheared bold copy");
        assert_eq!(main[0].shear, slant);
        assert_eq!(main[1].shear, slant);
        assert_eq!(main[1].origin[0], shaped[0].origin[0] + 0.5);
        assert_eq!(main[1].origin[1], shaped[0].origin[1]);
        assert_eq!(main[1].size, shaped[0].region.size);
        assert_eq!(main[1].offset, shaped[0].region.origin);
        for pass_index in 0..5 {
            assert!(
                ui_text_pass_glyphs(label, element, pass_index, 6).all(|glyph| glyph.shear == 0.0)
            );
        }

        // Legacy and style-free labels keep zero shear and no extra copies.
        let (mut legacy, owner) = style_effect_scene("AB");
        legacy.remove_component::<UiRichText>(owner).unwrap();
        let legacy = voxy_gameplay::extract_scene_ui(&legacy, [128.0; 2], 1).unwrap();
        let legacy_labels = prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
        let legacy_main =
            ui_text_pass_glyphs(&legacy_labels[0], &legacy.elements[0], 5, 6).collect::<Vec<_>>();
        assert_eq!(legacy_main.len(), 2);
        assert!(legacy_main.iter().all(|glyph| glyph.shear == 0.0));
    }

    #[test]
    fn native_rich_text_decorations_map_to_rects_and_clip_like_the_shared_geometry() {
        let Some(font) = unicode_test_font() else {
            return;
        };
        let (scene, _) = style_effect_scene("<color=#ff0000><u>A</u></color> <s>B</s>");
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let element = &snapshot.elements[0];
        let decorations = element.rich_text_decorations(label);
        assert_eq!(decorations.len(), 2);
        let rects = ui_text_decoration_rects(label, element);
        assert_eq!(rects.len(), decorations.len());
        for ((rect, color), decoration) in rects.iter().zip(&decorations) {
            assert_eq!(*rect, decoration.rect);
            assert_eq!(*color, decoration.color);
        }
        assert_eq!(rects[0].1, element.main_text_glyph_color(0).unwrap());
        assert_eq!(rects[1].1, element.descriptor.text.as_ref().unwrap().color);

        // Style-free rich text and legacy labels add no quad layer.
        let (plain_scene, _) = style_effect_scene("AB");
        let plain = voxy_gameplay::extract_scene_ui(&plain_scene, [128.0; 2], 1).unwrap();
        let plain_labels = prepare_ui_text(&plain, |_| Some(&font)).unwrap();
        assert!(ui_text_decoration_rects(&plain_labels[0], &plain.elements[0]).is_empty());
        let (legacy_scene, _) = style_effect_scene("AB");
        let mut legacy = legacy_scene;
        let legacy_owner = legacy
            .components::<UiRichText>()
            .next()
            .map(|(owner, _)| owner)
            .unwrap();
        legacy.remove_component::<UiRichText>(legacy_owner).unwrap();
        let legacy = voxy_gameplay::extract_scene_ui(&legacy, [128.0; 2], 1).unwrap();
        let legacy_labels = prepare_ui_text(&legacy, |_| Some(&font)).unwrap();
        assert!(ui_text_decoration_rects(&legacy_labels[0], &legacy.elements[0]).is_empty());

        // The decoration quad is cut by the label's text clip.
        let (scene, _) = style_effect_scene("<u>A</u>");
        let mut clipped = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        clipped.elements[0].clip = Some([0.0, 0.0, 128.0, 23.0]);
        let labels = prepare_ui_text(&clipped, |_| Some(&font)).unwrap();
        let rects = ui_text_decoration_rects(&labels[0], &clipped.elements[0]);
        assert_eq!(rects.len(), 1);
        assert!((rects[0].0[1] - 22.0).abs() < 1e-4, "{:?}", rects[0].0);
        assert!((rects[0].0[3] - 1.0).abs() < 1e-4, "{:?}", rects[0].0);
    }

    #[test]
    fn native_best_fit_chosen_size_drives_pass_layouts_glyphs_and_decorations() {
        let Some(font) = unicode_test_font() else {
            return;
        };
        let best_fit = UiTextBestFit {
            min_size: 8.0,
            max_size: 32.0,
        };
        let (mut scene, owner) = style_effect_scene("<u>A B C D</u>");
        scene
            .component_mut::<UiElement>(owner)
            .unwrap()
            .unwrap()
            .size = [0.08, 1.0];
        scene.insert_component(owner, best_fit).unwrap();
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let element = &snapshot.elements[0];
        let chosen = label.font_size;
        assert!(chosen < 32.0, "the narrow label must shrink: {chosen}");
        assert_eq!(label.source.size, 20.0);
        assert_eq!(element.text_best_fit, Some(best_fit));

        let layouts = ui_text_pass_layouts(label, element);
        assert_eq!(layouts.len(), 6, "shadow + outline + main passes");
        assert_eq!(layouts[5].0, label.origin);
        let main = ui_text_pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
        assert!(!main.is_empty());
        assert_eq!(main.len(), label.run.glyphs().len());

        // Native decoration rect mapping and baseline agree with the shared
        // chosen-size geometry rather than the 20 px authored descriptor.
        let decorations = element.rich_text_decorations(label);
        let underline = decorations
            .iter()
            .find(|decoration| {
                decoration.kind == voxy_gameplay::UiRichTextDecorationKind::Underline
            })
            .expect("best-fit underline");
        let expected_y =
            label.origin[1] + chosen + voxy_gameplay::ui_rich_text_underline_offset(chosen);
        assert!((underline.rect[1] - expected_y).abs() < 1e-3);
        assert!(
            (underline.rect[1]
                - (label.origin[1] + 20.0 + voxy_gameplay::ui_rich_text_underline_offset(20.0)))
            .abs()
                > 1e-3
        );
        let rects = ui_text_decoration_rects(label, element);
        assert_eq!(rects.len(), decorations.len());
        for ((rect, color), decoration) in rects.iter().zip(&decorations) {
            assert_eq!(*rect, decoration.rect);
            assert_eq!(*color, decoration.color);
        }

        // A legacy label authored at the chosen size shapes the same run and
        // produces the same pass layouts.
        let (mut legacy, legacy_owner) = style_effect_scene("<u>A B C D</u>");
        legacy
            .component_mut::<UiElement>(legacy_owner)
            .unwrap()
            .unwrap()
            .size = [0.08, 1.0];
        legacy
            .component_mut::<UiElement>(legacy_owner)
            .unwrap()
            .unwrap()
            .text
            .as_mut()
            .unwrap()
            .size = chosen;
        let legacy_snapshot = voxy_gameplay::extract_scene_ui(&legacy, [128.0; 2], 1).unwrap();
        let legacy_labels = prepare_ui_text(&legacy_snapshot, |_| Some(&font)).unwrap();
        assert_eq!(legacy_labels[0].font_size, chosen);
        assert_eq!(legacy_labels[0].run.checkpoint(), label.run.checkpoint());
        assert_eq!(
            ui_text_pass_layouts(&legacy_labels[0], &legacy_snapshot.elements[0]),
            layouts
        );
    }
    #[test]
    fn native_mixed_size_glyphs_keep_per_glyph_geometry_and_sized_decorations() {
        let Some(font) = unicode_test_font() else {
            return;
        };
        let (scene, _) = style_effect_scene("<u><size=40><b><i>B</i></b></size></u><u>a</u>");
        let snapshot = voxy_gameplay::extract_scene_ui(&scene, [128.0; 2], 1).unwrap();
        let labels = prepare_ui_text(&snapshot, |_| Some(&font)).unwrap();
        let label = &labels[0];
        let element = &snapshot.elements[0];
        assert_eq!(element.descriptor.text.as_ref().unwrap().content, "Ba");
        assert_eq!(label.run.lines().len(), 1);
        assert_eq!(label.run.lines()[0].size.to_bits(), 40.0_f32.to_bits());
        let big = &label.run.glyphs()[0];
        let small = &label.run.glyphs()[1];
        assert_eq!((big.cluster, small.cluster), (0, 1));
        assert!(big.region.size[1] > small.region.size[1]);
        assert!(big.region.size[0] > small.region.size[0]);
        let layouts = ui_text_pass_layouts(label, element);
        assert_eq!(layouts.len(), 6);
        // Shadow and outline passes carry the same mixed-size geometry, one
        // copy per glyph, without shear or rich colours.
        for pass_index in 0..5 {
            let glyphs = ui_text_pass_glyphs(label, element, pass_index, 6).collect::<Vec<_>>();
            assert_eq!(glyphs.len(), 2);
            assert_eq!(glyphs[0].size, big.region.size);
            assert_eq!(glyphs[1].size, small.region.size);
            assert!(glyphs[0].size[1] > glyphs[1].size[1]);
            assert!(
                glyphs
                    .iter()
                    .all(|glyph| glyph.shear == 0.0 && glyph.color.is_none())
            );
        }
        let slant = voxy_gameplay::UI_RICH_TEXT_ITALIC_SLANT;
        let offset = voxy_gameplay::UI_RICH_TEXT_BOLD_OFFSET;
        let main = ui_text_pass_glyphs(label, element, 5, 6).collect::<Vec<_>>();
        assert_eq!(main.len(), 3, "the 40 px B, its bold copy, then a");
        assert_eq!(main[0].origin, big.origin);
        assert_eq!(main[0].size, big.region.size);
        assert_eq!(main[0].shear, slant);
        assert_eq!(
            main[1].origin,
            [big.origin[0] + offset[0], big.origin[1] + offset[1]]
        );
        assert_eq!(main[1].size, big.region.size);
        assert_eq!(main[1].shear, slant);
        assert_eq!(main[2].origin, small.origin);
        assert_eq!(main[2].size, small.region.size);
        assert_eq!(main[2].shear, 0.0);

        // Decoration quads follow the shared per-glyph metrics: one underline
        // segment per glyph size on the shared baseline.
        let rects = ui_text_decoration_rects(label, element);
        let expected = element.rich_text_decorations(label);
        assert_eq!(rects.len(), 2);
        assert_eq!(rects.len(), expected.len());
        for (rect, decoration) in rects.iter().zip(&expected) {
            assert_eq!(*rect, (decoration.rect, decoration.color));
        }
        assert!((rects[0].0[3] - voxy_gameplay::ui_rich_text_thickness(40.0)).abs() < 1e-2);
        assert!((rects[1].0[3] - voxy_gameplay::ui_rich_text_thickness(20.0)).abs() < 1e-2);
        assert!(rects[0].0[1] > rects[1].0[1]);
    }
}

#[cfg(test)]
mod particle_render_mode_tests {
    use super::*;
    use glam::camera::rh::{proj::directx, view::look_at_mat4};
    use voxy_gameplay::{ParticleRenderMode3D, ParticleRenderer3D};
    use voxy_scene::{SceneGraph, Transform};

    fn perspective() -> Mat4 {
        directx::perspective(55_f32.to_radians(), 1.0, 0.1, 100.0)
    }

    fn front_vp() -> Mat4 {
        perspective() * look_at_mat4(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Vec3::Y)
    }

    fn top_down_vp() -> Mat4 {
        perspective()
            * look_at_mat4(
                Vec3::new(0.0, 5.0, 0.0),
                Vec3::ZERO,
                Vec3::new(0.0, 0.0, -1.0),
            )
    }

    fn mode_system(renderers: &[Option<ParticleRenderer3D>]) -> voxy_gameplay::ParticleSystem {
        let mut scene = SceneGraph::new(8);
        for (index, renderer) in renderers.iter().enumerate() {
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new((index as f32 - 1.0) * 1.5, 0.0, 0.0),
                        ..Default::default()
                    },
                )
                .unwrap();
            let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
                r#"{"rate":0.0,"lifetime":10.0,"speed":1.0,"direction":[1.0,0.0,0.0],
                    "gravity":0.0,"size":10.0,"initial_burst":1}"#,
            )
            .unwrap();
            scene.insert_component(owner, emitter).unwrap();
            if let Some(renderer) = renderer {
                scene.insert_component(owner, *renderer).unwrap();
            }
        }
        voxy_gameplay::ParticleSystem::build(&scene, 64).unwrap()
    }

    fn centered_system(renderer: ParticleRenderer3D) -> voxy_gameplay::ParticleSystem {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
            r#"{"rate":0.0,"lifetime":10.0,"speed":1.0,"direction":[1.0,0.0,0.0],
                "gravity":0.0,"size":10.0,"initial_burst":1}"#,
        )
        .unwrap();
        scene.insert_component(owner, emitter).unwrap();
        scene.insert_component(owner, renderer).unwrap();
        voxy_gameplay::ParticleSystem::build(&scene, 8).unwrap()
    }

    fn particle_at(position: [f32; 3], velocity: [f32; 3]) -> voxy_gameplay::Particle3D {
        voxy_gameplay::Particle3D {
            position,
            velocity,
            age: 0.0,
            lifetime: 1.0,
            color: [1.0; 4],
            end_color: [1.0; 4],
            size: 10.0,
            end_size: 10.0,
            damping: 0.0,
            rotation: 0.5,
            angular_velocity: 0.0,
        }
    }

    fn renderer(mode: ParticleRenderMode3D) -> ParticleRenderer3D {
        ParticleRenderer3D {
            render_mode: mode,
            ..ParticleRenderer3D::default()
        }
    }

    #[test]
    fn native_particle_sprites_follow_per_particle_render_modes() {
        let viewport = Vec2::new(100.0, 100.0);
        let system = mode_system(&[
            None,
            Some(renderer(ParticleRenderMode3D::VerticalBillboard)),
            Some(renderer(ParticleRenderMode3D::StretchedBillboard)),
        ]);
        let sprites = particle_sprites_for_system(&system, front_vp(), viewport);
        assert_eq!(sprites.len(), 3);
        // Same depth: painter order is particle order. The upright vertical
        // quad is centered; the stretched +X quad is 20 px wide.
        assert!(
            (sprites[0].rect[2] - 10.0).abs() < 0.05,
            "{:?}",
            sprites[0].rect
        );
        assert!(
            (sprites[1].rect[2] - 10.0).abs() < 0.05,
            "{:?}",
            sprites[1].rect
        );
        assert!(sprites[1].rotation.abs() < 1e-4);
        assert!(
            (sprites[2].rect[2] - 20.0).abs() < 0.05,
            "{:?}",
            sprites[2].rect
        );
        assert!(
            (sprites[2].rect[3] - 10.0).abs() < 0.05,
            "{:?}",
            sprites[2].rect
        );
        assert_eq!(sprites[2].rotation, 0.0);
        // Screen centers follow the emitter translations.
        assert!((sprites[0].rect[0] + sprites[0].rect[2] * 0.5 - 21.19).abs() < 0.05);
        assert!((sprites[1].rect[0] + sprites[1].rect[2] * 0.5 - 50.0).abs() < 0.05);
        assert!((sprites[2].rect[0] + sprites[2].rect[2] * 0.5 - 78.81).abs() < 0.05);
    }

    #[test]
    fn native_particle_sprites_project_horizontal_billboards_and_cull_clipped_quads() {
        let viewport = Vec2::new(100.0, 100.0);
        // Top-down: the XZ quad is a 10 px screen square with camera_scale 1.
        let system = centered_system(renderer(ParticleRenderMode3D::HorizontalBillboard));
        let sprites = particle_sprites_for_system(&system, top_down_vp(), viewport);
        assert_eq!(sprites.len(), 1);
        assert!(
            (sprites[0].rect[2] - 10.0).abs() < 0.05,
            "{:?}",
            sprites[0].rect
        );
        assert!(
            (sprites[0].rect[3] - 10.0).abs() < 0.05,
            "{:?}",
            sprites[0].rect
        );
        // Front view: the XZ plane is edge-on and the quad is culled.
        assert!(particle_sprites_for_system(&system, front_vp(), viewport).is_empty());

        let horizontal = renderer(ParticleRenderMode3D::HorizontalBillboard);
        // A particle behind the camera is culled; a corner leaving the clip
        // volume also culls the whole world-aligned quad.
        assert!(
            particle_billboard_for(
                &particle_at([0.0, 0.0, 6.0], [0.0; 3]),
                horizontal,
                front_vp(),
                Vec2::new(100.0, 100.0),
            )
            .is_none()
        );
        let mut edge = particle_at([2.3, 0.0, 0.0], [0.0; 3]);
        edge.size = 20.0;
        edge.end_size = 20.0;
        assert!(
            particle_billboard_for(&edge, horizontal, top_down_vp(), Vec2::new(100.0, 100.0))
                .is_none()
        );
    }

    #[test]
    fn native_stretched_billboards_fall_back_without_velocity_and_keep_legacy_parity() {
        let viewport = Vec2::new(100.0, 100.0);
        let stretched = renderer(ParticleRenderMode3D::StretchedBillboard);
        let zero = particle_at([0.0, 0.0, 0.0], [0.0; 3]);
        let billboard =
            particle_billboard_for(&zero, ParticleRenderer3D::default(), front_vp(), viewport)
                .unwrap();
        assert_eq!(
            particle_billboard_for(&zero, stretched, front_vp(), viewport).unwrap(),
            billboard
        );

        // All-billboard systems keep the untextured legacy sprite list exactly.
        let plain = mode_system(&[None, None]);
        let explicit = mode_system(&[
            Some(ParticleRenderer3D::default()),
            Some(ParticleRenderer3D::default()),
        ]);
        assert_eq!(
            particle_sprites_for_system(&plain, front_vp(), viewport),
            particle_sprites(plain.particles(), front_vp(), viewport)
        );
        assert_eq!(
            particle_sprites_for_system(&plain, front_vp(), viewport),
            particle_sprites_for_system(&explicit, front_vp(), viewport)
        );
    }

    /// Builds one-burst emitters at `(x, z)` with an optional renderer JSON
    /// and `simulation_speed`, then advances one `step` second (0 = no step).
    /// With the identity projection, world `z` is the `ndc.z` sort depth and
    /// `x` maps to screen center `(x * 0.5 + 0.5) * 100`.
    fn sort_system(
        emitters: &[(f32, f32, Option<&str>, f32)],
        step: f32,
    ) -> voxy_gameplay::ParticleSystem {
        let mut scene = SceneGraph::new(16);
        for (x, z, renderer_json, speed) in emitters {
            let owner = scene
                .spawn(
                    None,
                    Transform {
                        translation: Vec3::new(*x, 0.0, *z),
                        ..Default::default()
                    },
                )
                .unwrap();
            let emitter = voxy_gameplay::ParticleEmitter3D {
                initial_burst: 1,
                lifetime: 10.0,
                speed: 0.0,
                gravity: 0.0,
                size: 10.0,
                simulation_speed: *speed,
                ..voxy_gameplay::ParticleEmitter3D::default()
            };
            scene.insert_component(owner, emitter).unwrap();
            if let Some(json) = renderer_json {
                scene
                    .insert_component(
                        owner,
                        serde_json::from_str::<ParticleRenderer3D>(json).unwrap(),
                    )
                    .unwrap();
            }
        }
        let mut system = voxy_gameplay::ParticleSystem::build(&scene, 16).unwrap();
        if step > 0.0 {
            system.step(&scene, step).unwrap();
        }
        system
    }

    fn sprite_centers_x(sprites: &[voxy_render::UiQuad]) -> Vec<f32> {
        sprites
            .iter()
            .map(|quad| ((quad.rect[0] + quad.rect[2] * 0.5) * 100.0).round() / 100.0)
            .collect()
    }

    fn sort_sprites(system: &voxy_gameplay::ParticleSystem) -> Vec<voxy_render::UiQuad> {
        particle_sprites_for_system(system, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
    }

    #[test]
    fn native_particle_sprites_follow_sort_modes_fudge_ties_and_mixed_renderers() {
        // Emitter 0 is near (x = -0.5 -> 25 px, z = 0.2); emitter 1 is far
        // (x = 0.5 -> 75 px, z = 0.8).
        let default = sort_system(&[(-0.5, 0.2, None, 1.0), (0.5, 0.8, None, 1.0)], 0.0);
        assert_eq!(sprite_centers_x(&sort_sprites(&default)), vec![75.0, 25.0]);

        let fudged = sort_system(
            &[
                (-0.5, 0.2, Some(r#"{"sorting_fudge":1.0}"#), 1.0),
                (0.5, 0.8, None, 1.0),
            ],
            0.0,
        );
        assert_eq!(sprite_centers_x(&sort_sprites(&fudged)), vec![25.0, 75.0]);
        let pulled = sort_system(
            &[
                (-0.5, 0.2, None, 1.0),
                (0.5, 0.8, Some(r#"{"sorting_fudge":-1.0}"#), 1.0),
            ],
            0.0,
        );
        assert_eq!(sprite_centers_x(&sort_sprites(&pulled)), vec![25.0, 75.0]);

        let unsorted = sort_system(
            &[
                (-0.5, 0.2, Some(r#"{"sort_mode":"none"}"#), 1.0),
                (0.5, 0.8, Some(r#"{"sort_mode":"none"}"#), 1.0),
            ],
            0.0,
        );
        assert_eq!(sprite_centers_x(&sort_sprites(&unsorted)), vec![25.0, 75.0]);

        // Mixed modes sort globally by mode group: the near by_distance
        // emitter paints before the far none emitter.
        let mixed = sort_system(
            &[
                (-0.5, 0.2, Some("{}"), 1.0),
                (0.5, 0.8, Some(r#"{"sort_mode":"none"}"#), 1.0),
            ],
            0.0,
        );
        assert_eq!(sprite_centers_x(&sort_sprites(&mixed)), vec![25.0, 75.0]);
        let mixed_again = sort_system(
            &[
                (-0.5, 0.2, Some("{}"), 1.0),
                (0.5, 0.8, Some(r#"{"sort_mode":"none"}"#), 1.0),
            ],
            0.0,
        );
        assert_eq!(
            sort_sprites(&mixed),
            sort_sprites(&mixed_again),
            "mixed renderer order is deterministic"
        );
        let mixed_reverse = sort_system(
            &[
                (-0.5, 0.2, Some(r#"{"sort_mode":"none"}"#), 1.0),
                (0.5, 0.8, Some("{}"), 1.0),
            ],
            0.0,
        );
        assert_eq!(
            sprite_centers_x(&sort_sprites(&mixed_reverse)),
            vec![75.0, 25.0]
        );

        // 0.25 + 0.5 == 0.75 exactly, so the fudged near emitter ties the far
        // emitter's raw depth; the live index breaks the tie deterministically.
        let tied = sort_system(
            &[
                (-0.5, 0.25, Some(r#"{"sorting_fudge":0.5}"#), 1.0),
                (0.5, 0.75, None, 1.0),
            ],
            0.0,
        );
        assert_eq!(sprite_centers_x(&sort_sprites(&tied)), vec![25.0, 75.0]);
        let same_depth = sort_system(&[(-0.5, 0.5, None, 1.0), (0.5, 0.5, None, 1.0)], 0.0);
        assert_eq!(
            sprite_centers_x(&sort_sprites(&same_depth)),
            vec![25.0, 75.0]
        );
    }

    fn age_sort_sprites(mode: &str) -> Vec<voxy_render::UiQuad> {
        let json = format!(r#"{{"sort_mode":"{mode}"}}"#);
        let system = sort_system(
            &[
                (-0.6, 0.5, Some(json.as_str()), 1.0),
                (0.0, 0.5, Some(json.as_str()), 5.0),
                (0.6, 0.5, Some(json.as_str()), 0.5),
            ],
            0.2,
        );
        sort_sprites(&system)
    }

    #[test]
    fn native_particle_sprites_order_age_sort_modes_globally() {
        // Ages: index 0 = 0.2 s, index 1 = 1.0 s, index 2 = 0.1 s.
        assert_eq!(
            sprite_centers_x(&age_sort_sprites("none")),
            vec![20.0, 50.0, 80.0]
        );
        assert_eq!(
            sprite_centers_x(&age_sort_sprites("by_distance")),
            vec![20.0, 50.0, 80.0]
        );
        assert_eq!(
            sprite_centers_x(&age_sort_sprites("oldest_in_front")),
            vec![80.0, 20.0, 50.0]
        );
        assert_eq!(
            sprite_centers_x(&age_sort_sprites("youngest_in_front")),
            vec![50.0, 20.0, 80.0]
        );
    }

    #[test]
    fn native_particle_sprites_apply_per_emitter_size_clamps() {
        let system = sort_system(
            &[
                (-0.5, 0.5, Some(r#"{"min_particle_size":24.0}"#), 1.0),
                (0.5, 0.5, Some(r#"{"max_particle_size":4.0}"#), 1.0),
            ],
            0.0,
        );
        let sprites = sort_sprites(&system);
        assert_eq!(sprites.len(), 2);
        assert!((sprites[0].rect[2] - 24.0).abs() < 1.0e-3);
        assert!((sprites[1].rect[2] - 4.0).abs() < 1.0e-3);
    }

    fn mesh_template() -> voxy_gameplay::ParticleMeshRenderer3D {
        voxy_gameplay::ParticleMeshRenderer3D {
            vertices: vec![[0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, 0.5, 0.0]],
            triangles: vec![[0, 1, 2]],
            uvs: None,
        }
    }

    #[test]
    fn native_particle_sprites_skip_mesh_renderer_emitters() {
        let viewport = Vec2::new(100.0, 100.0);
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
            r#"{"rate":0.0,"lifetime":10.0,"speed":0.0,"gravity":0.0,"size":10.0,"initial_burst":1}"#,
        )
        .unwrap();
        let mut scene = SceneGraph::new(8);
        let mesh_owner = scene.spawn(None, Transform::default()).unwrap();
        scene.insert_component(mesh_owner, emitter.clone()).unwrap();
        scene.insert_component(mesh_owner, mesh_template()).unwrap();
        let mesh_only = voxy_gameplay::ParticleSystem::build(&scene, 8).unwrap();
        assert!(mesh_only.has_mesh_particles());
        assert!(
            particle_sprites_for_system(&mesh_only, front_vp(), viewport).is_empty(),
            "mesh particles never take the native billboard path"
        );
        // The legacy slice-only helper is untouched and still projects a quad.
        assert_eq!(
            particle_sprites(mesh_only.particles(), front_vp(), viewport).len(),
            1
        );

        // A billboard emitter in the same system keeps rendering normally.
        let billboard_owner = scene
            .spawn(
                None,
                Transform {
                    translation: Vec3::new(1.5, 0.0, 0.0),
                    ..Default::default()
                },
            )
            .unwrap();
        scene.insert_component(billboard_owner, emitter).unwrap();
        let mixed = voxy_gameplay::ParticleSystem::build(&scene, 8).unwrap();
        let sprites = particle_sprites_for_system(&mixed, front_vp(), viewport);
        assert_eq!(sprites.len(), 1);
        assert!(
            (sprites[0].rect[2] - 10.0).abs() < 0.05,
            "{:?}",
            sprites[0].rect
        );
    }
}
