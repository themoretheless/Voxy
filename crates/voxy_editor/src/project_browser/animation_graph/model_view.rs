//! Offscreen model viewport. It shares the graph window's GPU and exposes
//! the sRGB result as a native egui texture, without CPU readback. Poses go
//! through the same skinning and residency owner as an editor scene.
use crate::{
    EditorError,
    animated_models::{AnimatedModels, Request},
    import::EditorAsset,
};
use egui_wgpu::RenderState;
use glam::{Mat4, Vec3};
use std::sync::Arc;
use voxy_animation::{AnimatorFrame, GraphFrame};
use voxy_model::ModelAsset;
use voxy_render::{SceneDraw, SceneRenderer, SceneTexture, SceneTransform};

type Result<T> = std::result::Result<T, EditorError>;
const BUDGET: u64 = 128 * 1024 * 1024;
const WIDTH: u32 = 556;
const HEIGHT: u32 = 390;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const SAMPLE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub(super) struct ModelView {
    gpu: RenderState,
    renderer: SceneRenderer,
    owner: voxy_scene::NodeId,
    geometry: AnimatedModels,
    textures: Vec<Option<Arc<SceneTexture>>>,
    white: SceneTexture,
    transform: SceneTransform,
    fit: Mat4,
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    image: egui::TextureId,
    last_angle: Option<f32>,
}

impl Drop for ModelView {
    fn drop(&mut self) {
        self.gpu.renderer.write().free_texture(&self.image);
    }
}

fn target(device: &wgpu::Device, color: bool) -> wgpu::Texture {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if color {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
    }
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("animation graph model view"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if color {
            COLOR
        } else {
            wgpu::TextureFormat::Depth32Float
        },
        usage,
        view_formats: if color { &[SAMPLE] } else { &[] },
    })
}

fn textures(
    gpu: &RenderState,
    renderer: &SceneRenderer,
    model: &ModelAsset,
    asset: &EditorAsset,
) -> Result<Vec<Option<Arc<SceneTexture>>>> {
    let mut bindings = Vec::new();
    let mut live = 0;
    for (i, prim) in model.primitives.iter().enumerate() {
        let Some(tex) = prim.base_color_texture else {
            bindings.push(None);
            continue;
        };
        if let Some(index) = model.primitives[..i].iter().position(|p| {
            p.base_color_texture.is_some_and(|other| {
                other.image == tex.image
                    && other.use_mips == tex.use_mips
                    && other.sampling == tex.sampling
            })
        }) {
            bindings.push(bindings[index].clone());
            continue;
        }
        let image = asset
            .images
            .get(tex.image)
            .ok_or("Missing preview texture")?;
        let levels = if tex.use_mips {
            image.mip_chain()
        } else {
            vec![]
        };
        let bytes = |im: &voxy_render::ImageAsset| im.rgba().len() as u64;
        live += if tex.use_mips {
            levels.iter().map(bytes).sum()
        } else {
            bytes(image)
        };
        if live > BUDGET {
            return Err("Preview textures exceed 128 MiB".into());
        }
        let image = if tex.use_mips {
            renderer.upload_image_mips(&gpu.device, &gpu.queue, &levels, tex.sampling)?
        } else {
            renderer.upload_image(&gpu.device, &gpu.queue, image, tex.sampling)?
        };
        bindings.push(Some(Arc::new(image)));
    }
    Ok(bindings)
}

fn framing(asset: &EditorAsset) -> Result<Mat4> {
    let (min, max) = asset
        .mesh
        .vertices()
        .iter()
        .map(|v| Vec3::from_array(v.position))
        .fold(
            (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
            |(min, max), v| (min.min(v), max.max(v)),
        );
    let radius = (max - min).length() * 0.5;
    if !radius.is_finite() || radius <= 1e-8 {
        return Err("Empty animation bounds".into());
    }
    Ok(Mat4::from_scale(Vec3::splat(1.12 / radius)) * Mat4::from_translation(-(min + max) * 0.5))
}

impl ModelView {
    pub(super) fn new(gpu: RenderState, asset: &EditorAsset, model: &ModelAsset) -> Result<Self> {
        let renderer = SceneRenderer::new(&gpu.device, COLOR);
        let owner = voxy_scene::SceneGraph::new(1).spawn(None, voxy_scene::Transform::default())?;
        let geometry = AnimatedModels::new(&renderer)?;
        let textures = textures(&gpu, &renderer, model, asset)?;
        let white = renderer.upload_texture(&gpu.device, &gpu.queue, 1, 1, &[255; 4])?;
        let transform = renderer.create_transform(&gpu.device, Mat4::IDENTITY)?;
        let fit = framing(asset)?;
        let output = target(&gpu.device, true);
        let color = output.create_view(&wgpu::TextureViewDescriptor {
            usage: Some(wgpu::TextureUsages::RENDER_ATTACHMENT),
            ..Default::default()
        });
        let depth = target(&gpu.device, false).create_view(&wgpu::TextureViewDescriptor::default());
        let view = output.create_view(&wgpu::TextureViewDescriptor {
            format: Some(SAMPLE),
            usage: Some(wgpu::TextureUsages::TEXTURE_BINDING),
            ..Default::default()
        });
        let image = gpu.renderer.write().register_native_texture(
            &gpu.device,
            &view,
            wgpu::FilterMode::Linear,
        );
        Ok(Self {
            gpu,
            renderer,
            owner,
            geometry,
            textures,
            white,
            transform,
            fit,
            color,
            depth,
            image,
            last_angle: None,
        })
    }

    pub(super) fn publish(
        &mut self,
        model: &Arc<ModelAsset>,
        frame: GraphFrame,
        tick: u64,
        weight: f32,
    ) -> Result<()> {
        let frame = AnimatorFrame {
            properties: voxy_animation::PropertySet::default(),
            pose: frame.pose,
            skin_matrices: frame.skin_matrices,
            root_motion: frame.root_motion,
            root_motion_joint: 0,
            transition_weight: weight,
        };
        let task = Request {
            publication: None,
            owner: self.owner,
            model: Arc::clone(model),
            settings: voxy_model::ModelAnimation::default(),
            frame: Some(Arc::new(frame)),
            lod: None,
            textures: self.textures.clone(),
            texture_storage: Vec::new(),
        };
        let errors = self.geometry.synchronize(
            &self.renderer,
            &self.gpu.device,
            &self.gpu.queue,
            vec![task],
            tick,
            0,
            BUDGET,
        );
        if let Some((_, error)) = errors.into_iter().next() {
            return Err(error);
        }
        self.last_angle = None;
        Ok(())
    }

    pub(super) fn draw(&mut self, angle: f32) -> Result<egui::TextureId> {
        if self.last_angle == Some(angle) {
            return Ok(self.image);
        }
        let (s, c) = angle.sin_cos();
        let aspect = WIDTH as f32 / HEIGHT as f32;
        let projection =
            glam::camera::rh::proj::directx::orthographic(-aspect, aspect, -1., 1., 0.01, 12.);
        let view =
            glam::camera::rh::view::look_at_mat4(4. * Vec3::new(s, 0.15, c), Vec3::ZERO, Vec3::Y);
        self.transform
            .update(&self.gpu.queue, projection * view * self.fit)?;
        let primitives = self
            .geometry
            .geometries(self.owner)
            .ok_or("Waiting for the first graph frame")?;
        let draws: Vec<_> = primitives
            .enumerate()
            .map(|(i, geometry)| SceneDraw {
                geometry,
                texture: self.geometry.texture(self.owner, i).unwrap_or(&self.white),
                transform: &self.transform,
                overlay: false,
            })
            .collect();
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.renderer.encode(
            &mut encoder,
            &self.color,
            &self.depth,
            wgpu::Color {
                r: 0.0065,
                g: 0.008,
                b: 0.0105,
                a: 1.,
            },
            &draws,
        );
        self.gpu.queue.submit([encoder.finish()]);
        self.last_angle = Some(angle);
        Ok(self.image)
    }
}
