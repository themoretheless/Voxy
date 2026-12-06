//! Editor-free GPU scene/UI renderer and PNG offscreen capture for `voxy_player`.

use super::loader::{
    StandaloneLight, StandaloneMaterial, apply_mesh_import_sidecar, load_optional_model_sidecar,
};
use super::runtime::StandaloneRuntime;
use glam::{Mat4, Vec2, Vec3};
use image::ImageEncoder as _;
use std::collections::BTreeMap;
use std::sync::Arc;
use voxy_assets::{AssetId, AssetLocations, AssetSourceProvider, SourcePath};
use voxy_gameplay::{UiControl, control_overlay_rects};
use voxy_model::{ImportedGltf, ModelAsset, ModelGeometry, ModelLimits, import_project_gltf};
use voxy_render::{
    ObjAsset, ObjLimits, SceneCamera, SceneDraw, SceneGeometry, SceneProjection, SceneRenderer,
    SceneTexture, SceneTransform, Sprite, SpriteBatch, TextureFilter, TextureSampling,
};

pub const STANDALONE_MATERIAL_WGSL: &str = r"
struct Transform {
    mvp: mat4x4<f32>, previous_mvp: mat4x4<f32>, view: vec4<f32>,
    world: mat4x4<f32>, tint: vec4<f32>, light: vec4<f32>, flags: vec4<f32>,
}
@group(0) @binding(0) var<uniform> transform: Transform;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>, @location(1) color: vec4<f32>,
    @location(2) world_position: vec3<f32>,
    @location(6) world_normal: vec3<f32>,
    @location(3) tint: vec4<f32>, @location(4) light: vec4<f32>, @location(5) flags: vec4<f32>,
}
@vertex fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) normal: vec3<f32>,
) -> Output {
    var out: Output;
    out.position = transform.mvp * vec4<f32>(position, 1.0);
    out.world_position = (transform.world * vec4<f32>(position, 1.0)).xyz;
    let a = transform.world[0].xyz;
    let b = transform.world[1].xyz;
    let c = transform.world[2].xyz;
    let scale = max(max(max(abs(a.x), abs(a.y)), abs(a.z)),
        max(max(max(abs(b.x), abs(b.y)), abs(b.z)), max(max(abs(c.x), abs(c.y)), abs(c.z))));
    let divisor = max(scale, 1e-30);
    let x = a / divisor; let y = b / divisor; let z = c / divisor;
    let det = dot(x, cross(y, z));
    let transported = mat3x3<f32>(cross(y, z), cross(z, x), cross(x, y)) * normal * sign(det);
    let mag = max(max(abs(transported.x), abs(transported.y)), abs(transported.z));
    out.world_normal = transported / max(mag, 1e-30);
    out.uv = uv; out.color = color; out.tint = transform.tint; out.light = transform.light; out.flags = transform.flags;
    return out;
}
@fragment fn fs_main(in: Output) -> @location(0) vec4<f32> {
    var color = textureSample(image, image_sampler, in.uv) * in.color * in.tint;
    if in.flags.x > 0.0 { color.a = 1.0; }
    if color.a <= 0.0 { discard; }
    let normal_cross = cross(dpdx(in.world_position), dpdy(in.world_position));
    var normal = normal_cross / max(length(normal_cross), 0.000001);
    if dot(in.world_normal, in.world_normal) > 0.0 {
        normal = normalize(in.world_normal);
    }
    let direction = in.light.xyz / max(length(in.light.xyz), 0.000001);
    let illumination = 0.2 + abs(dot(normal, direction)) * in.light.w;
    color = vec4<f32>(color.rgb * select(1.0, illumination, in.light.w > 0.0), color.a);
    return color;
}
";

use voxy_scene::NodeId;

#[derive(Debug)]
struct UploadedPart {
    local: Mat4,
    geometry: Arc<SceneGeometry>,
    texture: Option<Arc<SceneTexture>>,
}

#[derive(Debug)]
struct UploadedModel {
    parts: Vec<UploadedPart>,
}

#[derive(Debug)]
struct DrawSlot {
    owner: NodeId,
    asset: String,
    transforms: Vec<SceneTransform>,
}

#[derive(Debug)]
pub struct StandaloneGraphics {
    pub renderer: SceneRenderer,
    white_texture: SceneTexture,
    models: BTreeMap<String, UploadedModel>,
    slots: Vec<DrawSlot>,
    ui_geometry: Option<SceneGeometry>,
    ui_transform: SceneTransform,
    loaded_scene_path: String,
}

impl StandaloneGraphics {
    pub fn build(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        runtime: &StandaloneRuntime,
    ) -> Result<Self, String> {
        let mut renderer = SceneRenderer::new(device, format);
        pollster::block_on(renderer.reload_shader(device, STANDALONE_MATERIAL_WGSL))
            .map_err(|e| e.to_string())?;
        let white_texture = renderer
            .upload_texture(device, queue, 1, 1, &[255; 4])
            .map_err(|e| e.to_string())?;
        let ui_transform = renderer
            .create_transform(device, Mat4::IDENTITY)
            .map_err(|e| e.to_string())?;
        let mut gfx = Self {
            renderer,
            white_texture,
            models: BTreeMap::new(),
            slots: Vec::new(),
            ui_geometry: None,
            ui_transform,
            loaded_scene_path: String::new(),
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
        if self.loaded_scene_path == runtime.project.active_scene_path && !self.slots.is_empty() {
            return Ok(());
        }
        self.models.clear();
        self.slots.clear();
        let graph = &runtime.project.loaded.graph;
        for (owner, model_id) in graph.components::<String>() {
            if !self.models.contains_key(model_id) {
                let uploaded = upload_project_model(
                    &runtime.project.provider,
                    &runtime.project.assets,
                    model_id,
                    &self.renderer,
                    device,
                    queue,
                )?;
                self.models.insert(model_id.clone(), uploaded);
            }
            let part_count = self.models[model_id].parts.len();
            let mut transforms = Vec::with_capacity(part_count);
            for _ in 0..part_count {
                transforms.push(
                    self.renderer
                        .create_transform(device, Mat4::IDENTITY)
                        .map_err(|e| e.to_string())?,
                );
            }
            self.slots.push(DrawSlot {
                owner,
                asset: model_id.clone(),
                transforms,
            });
        }
        self.loaded_scene_path
            .clone_from(&runtime.project.active_scene_path);
        Ok(())
    }

    pub fn prepare_draws<'a>(
        &'a mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        runtime: &mut StandaloneRuntime,
        size: [u32; 2],
    ) -> Result<(&'a SceneRenderer, Vec<SceneDraw<'a>>, Vec<SceneDraw<'a>>), String> {
        self.sync_scene(device, queue, runtime)?;
        let viewport = Vec2::new(size[0].max(1) as f32, size[1].max(1) as f32);
        let vp = compute_view_projection(runtime, viewport)?;
        let light = resolve_scene_light(&runtime.project.loaded.graph);
        self.ui_geometry = build_ui_overlay_geometry(&self.renderer, device, runtime, viewport)?;
        let mut world_draws = Vec::new();
        runtime.render_worlds.clear();
        let graph = &runtime.project.loaded.graph;
        for slot in &self.slots {
            if !graph
                .active_in_hierarchy(slot.owner)
                .map_err(|e| e.to_string())?
            {
                continue;
            }
            let node_world = runtime
                .simulation
                .render_world_cached(graph, &mut runtime.render_worlds, slot.owner)
                .map_err(|e| e.to_string())?;
            let mat = graph
                .component::<StandaloneMaterial>(slot.owner)
                .ok()
                .flatten()
                .copied()
                .unwrap_or_default();
            let light_vec = if mat.lit {
                [
                    light.direction[0],
                    light.direction[1],
                    light.direction[2],
                    light.intensity.max(0.0),
                ]
            } else {
                [0.0, 1.0, 0.0, 0.0]
            };
            let model = &self.models[&slot.asset];
            for (part, tf) in model.parts.iter().zip(&slot.transforms) {
                let world = node_world * part.local;
                tf.update(queue, vp * world).map_err(|e| e.to_string())?;
                tf.update_scene_material(queue, world, mat.tint, light_vec)
                    .map_err(|e| e.to_string())?;
                world_draws.push(SceneDraw {
                    geometry: &part.geometry,
                    texture: part.texture.as_deref().unwrap_or(&self.white_texture),
                    transform: tf,
                    overlay: false,
                });
            }
        }
        let mut overlays = Vec::new();
        if let Some(ui_geom) = &self.ui_geometry {
            self.ui_transform
                .update(queue, Mat4::IDENTITY)
                .map_err(|e| e.to_string())?;
            overlays.push(SceneDraw {
                geometry: ui_geom,
                texture: &self.white_texture,
                transform: &self.ui_transform,
                overlay: true,
            });
        }
        Ok((&self.renderer, world_draws, overlays))
    }
}

fn compute_view_projection(runtime: &StandaloneRuntime, size: Vec2) -> Result<Mat4, String> {
    if let Some(view) = runtime.active_view()
        && let Ok(Some(cam)) = view.scene_camera(size)
    {
        return cam.view_projection().map_err(|e| e.to_string());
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
    .view_projection()
    .map_err(|e| e.to_string())
}

fn resolve_scene_light(graph: &voxy_scene::SceneGraph) -> StandaloneLight {
    graph
        .active_components::<StandaloneLight>()
        .next()
        .map(|(_, l)| *l)
        .unwrap_or_default()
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

fn build_ui_overlay_geometry(
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    runtime: &StandaloneRuntime,
    viewport: Vec2,
) -> Result<Option<SceneGeometry>, String> {
    let Some(snap) = runtime.ui.snapshot() else {
        return Ok(None);
    };
    let graph = &runtime.project.loaded.graph;
    let mut rects = Vec::new();
    for elem in &snap.elements {
        if let Some(clip) = elem.clip {
            if elem.descriptor.color[3] > 0.0 {
                rects.push((clip, elem.descriptor.color));
            }
            if let Ok(Some(control)) = graph.component::<UiControl>(elem.owner) {
                let state = runtime
                    .ui
                    .control_value(elem.owner)
                    .unwrap_or((control.value, control.checked));
                append_control_rects(&mut rects, control, state, clip, elem.enabled);
            }
        }
    }
    if rects.is_empty() {
        return Ok(None);
    }
    let mut batch = SpriteBatch::new(rects.len());
    for (clip, color) in rects {
        let sprite = Sprite::from_logical_rect(
            Vec2::new(clip[0], clip[1]),
            Vec2::new(clip[2], clip[3]),
            viewport,
            color,
        )
        .map_err(|e| e.to_string())?;
        batch.push(sprite).map_err(|e| e.to_string())?;
    }
    let mesh = batch.mesh().map_err(|e| e.to_string())?;
    renderer
        .upload_mesh(device, &mesh)
        .map(Some)
        .map_err(|e| e.to_string())
}

fn upload_project_model(
    provider: &AssetSourceProvider,
    assets: &AssetLocations,
    model_id: &str,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    let source = assets
        .source(&AssetId(model_id.to_owned()))
        .ok_or_else(|| format!("unresolved model asset {model_id}"))?;
    let sidecar = load_optional_model_sidecar(provider, source)?;
    let ext = std::path::Path::new(source.as_str())
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "obj" {
        let limits = ObjLimits::default();
        let raw = provider.read(&source.observation_id(), limits.source_bytes)?;
        let text = std::str::from_utf8(&raw).map_err(|e| e.to_string())?;
        let obj = ObjAsset::parse(text, limits).map_err(|e| e.to_string())?;
        let mesh = match sidecar {
            Some(cfg) => apply_mesh_import_sidecar(&obj.mesh, cfg)?,
            None => obj.mesh,
        };
        let geometry = renderer
            .upload_mesh(device, &mesh)
            .map(Arc::new)
            .map_err(|e| e.to_string())?;
        return Ok(UploadedModel {
            parts: vec![UploadedPart {
                local: Mat4::IDENTITY,
                geometry,
                texture: None,
            }],
        });
    }
    upload_gltf_model(provider, source, sidecar, renderer, device, queue)
}

fn upload_gltf_model(
    provider: &AssetSourceProvider,
    source: &SourcePath,
    sidecar: Option<super::loader::StandaloneModelImport>,
    renderer: &SceneRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<UploadedModel, String> {
    let raw = provider.read(&source.observation_id(), 16 * 1024 * 1024)?;
    let imported = import_project_gltf::<Box<dyn std::error::Error>>(&raw, |uri| {
        let sibling = source.sibling(uri)?;
        Ok(provider.read(&sibling.observation_id(), 16 * 1024 * 1024)?)
    })
    .map_err(|e| e.to_string())?;
    match imported {
        ImportedGltf::Static { nodes, images, .. } => {
            upload_static_gltf_nodes(&nodes, &images, sidecar, renderer, device, queue)
        }
        ImportedGltf::Animated { buffers, .. } => {
            let refs: Vec<&[u8]> = buffers.iter().map(Vec::as_slice).collect();
            let parsed = ModelAsset::parse_animated(
                &raw,
                &refs,
                ModelLimits {
                    bytes: 32 * 1024 * 1024,
                    vertices: 65_536,
                    indices: 196_608,
                    keys: 65_536,
                },
            )
            .map_err(|e| e.to_string())?;
            let mut parts = Vec::new();
            let mut skinned = 0_usize;
            for prim in &parsed.primitives {
                if let ModelGeometry::Static(mesh) = &prim.geometry {
                    // Static primitives honour the same import sidecar as the editor;
                    // skinned primitives cannot be placed without skinning.
                    let uploaded = match sidecar {
                        Some(cfg) => {
                            renderer.upload_mesh(device, &apply_mesh_import_sidecar(mesh, cfg)?)
                        }
                        None => renderer.upload_mesh(device, mesh),
                    };
                    parts.push(UploadedPart {
                        local: Mat4::IDENTITY,
                        geometry: Arc::new(uploaded.map_err(|e| e.to_string())?),
                        texture: None,
                    });
                } else {
                    skinned = skinned.saturating_add(1);
                }
            }
            if skinned > 0 {
                eprintln!(
                    "voxy_player: {}: {skinned} skinned primitive(s) are not rendered; \
                     the standalone player has no skeletal skinning yet",
                    source.as_str()
                );
            }
            Ok(UploadedModel { parts })
        }
    }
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
            Some(cfg) => apply_mesh_import_sidecar(raw_mesh, cfg)?,
            None => raw_mesh.clone(),
        };
        let geometry = renderer
            .upload_mesh(device, &mesh)
            .map(Arc::new)
            .map_err(|e| e.to_string())?;
        let texture = if let Some(img_idx) = node.image
            && let Some(img) = images.get(img_idx)
        {
            let filter = if sidecar.is_none_or(|c| c.texture_linear) {
                TextureFilter::Linear
            } else {
                TextureFilter::Nearest
            };
            let sampling = TextureSampling {
                min_filter: filter,
                mag_filter: filter,
                ..node.sampling
            };
            // The editor honours both the sidecar override and the authored flag;
            // the standalone renderer must do the same for static glTF nodes.
            let use_mips = sidecar.map_or(node.use_mips, |cfg| cfg.texture_mips);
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
            geometry,
            texture,
        });
    }
    Ok(UploadedModel { parts })
}

/// Applies the model sidecar to a static glTF node exactly like the editor:
/// uniform scale on the offset, then the optional Y/Z swap.
fn sidecar_node_local(
    node: &voxy_model::ImportedNode,
    cfg: super::loader::StandaloneModelImport,
) -> Result<Mat4, String> {
    let mut local = node.local;
    local.translation *= cfg.uniform_scale;
    if cfg.swap_yz {
        local.translation = Vec3::new(
            local.translation.x,
            local.translation.z,
            -local.translation.y,
        );
    }
    local.matrix().map_err(|e| e.to_string())
}

pub fn capture_offscreen_png(
    runtime: &mut StandaloneRuntime,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let width = width.clamp(64, 2048);
    let height = height.clamp(64, 2048);
    let instance = voxy_render::GraphicsOptions::default().create_instance();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .map_err(|e| format!("no GPU adapter: {e}"))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .map_err(|e| format!("GPU device request failed: {e}"))?;
    let mut gfx =
        StandaloneGraphics::build(&device, &queue, wgpu::TextureFormat::Rgba8Unorm, runtime)?;
    let (renderer, mut world_draws, overlays) =
        gfx.prepare_draws(&device, &queue, runtime, [width, height])?;
    world_draws.extend(overlays);
    let color = create_offscreen_tex(
        &device,
        width,
        height,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let depth = create_offscreen_tex(
        &device,
        width,
        height,
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let color_view = color.create_view(&Default::default());
    let depth_view = depth.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.encode(
        &mut encoder,
        &color_view,
        &depth_view,
        wgpu::Color {
            r: 0.06,
            g: 0.08,
            b: 0.12,
            a: 1.0,
        },
        &world_draws,
    );
    readback_rgba8_png(&device, &queue, encoder, &color, [width, height])
}

fn create_offscreen_tex(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("voxy_player offscreen"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn readback_rgba8_png(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    mut encoder: wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    size: [u32; 2],
) -> Result<Vec<u8>, String> {
    let [width, height] = size;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = width * 4;
    let padded = unpadded.div_ceil(align) * align;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("voxy_player png readback"),
        size: u64::from(padded) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| e.to_string())?;
    rx.recv()
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let view = buffer
        .slice(..)
        .get_mapped_range()
        .map_err(|e| e.to_string())?;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height as usize {
        let start = row * padded as usize;
        rgba.extend_from_slice(&view[start..start + unpadded as usize]);
    }
    drop(view);
    buffer.unmap();
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(&rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| e.to_string())?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use super::*;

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
            sampling: TextureSampling::default(),
            use_mips: true,
            geometry_key: None,
        };
        let cfg = crate::loader::StandaloneModelImport {
            uniform_scale: 2.0,
            swap_yz: true,
            ..crate::loader::StandaloneModelImport::default()
        };
        let local = sidecar_node_local(&node, cfg).unwrap();
        assert_eq!(local.w_axis.truncate(), Vec3::new(2.0, 6.0, -4.0));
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
}
