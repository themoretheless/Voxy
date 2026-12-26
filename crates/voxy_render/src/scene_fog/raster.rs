//! One homogeneous volume on fragment-only devices. Camera, optical integration
//! and direction/energy checks are shared with the compute/readback paths.
#[cfg(test)]
#[path = "raster_tests.rs"]
mod tests;

use super::{
    DirectionalScatteringOptions, DropletExtinctionSceneInput, ExtinctionGridView, MAX_CELL_VISITS,
    MAX_OUTPUT_BYTES, RendererError, SceneCamera, SceneDraw, SceneRenderer, error,
    validate_volume_view,
};
use crate::{
    ShadowMap, ShadowSettings, depth_sample,
    droplet_extinction::directional_shadow_direction,
    shadow_visibility::{ShadowBindings, directional_shader},
};
use voxy_gpu_core::{BindGroupBuilder, BindGroupLayoutBuilder, WGSL_FULLSCREEN};
use wgpu::util::DeviceExt;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const BYTES: usize = 176;
const LABEL: Option<&str> = Some("single volume fragment integration");

#[derive(Debug)]
pub struct RasterFogView<'a> {
    pub camera: SceneCamera,
    pub draws: &'a [SceneDraw<'a>],
    pub grid: ExtinctionGridView<'a>,
    pub scattering: Option<DirectionalScatteringOptions>,
}

#[derive(Debug)]
pub struct RasterFogPass {
    device: wgpu::Device,
    world: SceneRenderer,
    // Keep the same half-float storage boundary as the compute path.
    // An in-shader pack/unpack pair can disappear during optimization.
    hdr: Option<[wgpu::TextureView; 2]>,
    display: crate::TextureBlit,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    shadow: Option<ShadowBindings>,
    direction: Option<[f32; 3]>,
}

fn source(backend: wgpu::Backend, shadows: bool) -> String {
    let raster = depth_sample::shader_for_backend(backend, include_str!("raster.wgsl"));
    let mut shader = [
        WGSL_FULLSCREEN,
        include_str!("../medium_transport.wgsl"),
        include_str!("optics.wgsl"),
        &raster,
    ]
    .join("\n");
    if backend != wgpu::Backend::Gl {
        shader = shader.replace(
            "textureSampleLevel(depth, depth_sampler, uv, 0)",
            "textureLoad(depth, vec2i(pixel), 0)",
        );
    }
    if shadows {
        shader = shader.replace(
            "fn solid_visibility(world:vec3<f32>)->f32 {return 1.0;}",
            "fn solid_visibility(world:vec3<f32>)->f32 {return shadow_visibility(world);}",
        );
        shader.push_str(&directional_shader(backend).replace("@group(2)", "@group(1)"));
    }
    shader
}

impl RasterFogPass {
    /// Build the HDR source renderer and the associated display pipeline.
    /// # Errors
    /// Rejects a foreign shadow map or invalid directional projection.
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        shadow: Option<(&ShadowMap, ShadowSettings)>,
    ) -> Result<Self, RendererError> {
        let (world, shadow, direction) = if let Some((map, settings)) = shadow {
            let direction = directional_shadow_direction(settings).map_err(error)?;
            let binding = ShadowBindings::new(device, map, settings).map_err(error)?;
            let world =
                SceneRenderer::new_shadowed_lambert(device, HDR, map, settings).map_err(error)?;
            (world, Some(binding), direction)
        } else {
            (SceneRenderer::new_lambert(device, HDR), None, None)
        };
        let stage = wgpu::ShaderStages::FRAGMENT;
        let layout = BindGroupLayoutBuilder::new(LABEL)
            .uniform_buffer_sized(0, stage, Some(BYTES as u64))
            .texture_2d(
                1,
                stage,
                wgpu::TextureSampleType::Float { filterable: false },
            )
            .texture_2d(2, stage, wgpu::TextureSampleType::Depth)
            .sampler(3, stage, depth_sample::sampler_binding_type(device))
            .build(device);
        let mut groups = vec![Some(&layout)];
        if let Some(binding) = &shadow {
            groups.push(Some(&binding.layout));
        }
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: LABEL,
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: LABEL,
            source: wgpu::ShaderSource::Wgsl(
                source(device.adapter_info().backend, shadow.is_some()).into(),
            ),
        });
        crate::pipeline_count::note();
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: LABEL,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(HDR.into())],
            }),
            depth_stencil: None,
            primitive: Default::default(),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Ok(Self {
            device: device.clone(),
            world,
            display: crate::TextureBlit::tone_mapped(device, format, 1.)
                .ok_or_else(|| error("invalid display exposure"))?,
            hdr: None,
            pipeline,
            layout,
            sampler: depth_sample::sampler(device),
            shadow,
            direction,
        })
    }

    /// Move the shadow of both the surfaces and the scattering to another map
    /// or projection. Only bindings are created. Frames recorded earlier keep
    /// the snapshot they were recorded with.
    /// # Errors
    /// Rejects a pass built without a shadow, a foreign map and an invalid
    /// projection, keeping the current shadow everywhere.
    pub fn update_shadow(
        &mut self,
        map: &ShadowMap,
        settings: ShadowSettings,
    ) -> Result<(), RendererError> {
        let current = self
            .shadow
            .as_ref()
            .ok_or_else(|| error("fog was built without a shadow"))?;
        let direction = directional_shadow_direction(settings).map_err(error)?;
        let next = current
            .rebind(&self.device, [map], settings)
            .map_err(error)?;
        self.world
            .update_lambert_shadow(map, settings)
            .map_err(error)?;
        if next.is_some() {
            self.shadow = next;
            self.direction = direction;
        }
        Ok(())
    }

    fn targets(&mut self, extent: wgpu::Extent3d) -> &[wgpu::TextureView; 2] {
        if self
            .hdr
            .as_ref()
            .is_some_and(|t| t[0].texture().size() != extent)
        {
            self.hdr = None;
        }
        self.hdr.get_or_insert_with(|| {
            std::array::from_fn(|_| {
                self.device
                    .create_texture(&wgpu::TextureDescriptor {
                        label: LABEL,
                        size: extent,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: HDR,
                        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                            | wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    })
                    .create_view(&Default::default())
            })
        })
    }

    /// Render only the opaque world. The caller draws overlays after composition.
    /// # Errors
    /// Rejects multi-cell grids, mismatched inputs and excess storage or work.
    pub fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: RasterFogView<'_>,
    ) -> Result<(), RendererError> {
        let extent = output.texture().size();
        let size = [extent.width, extent.height];
        if view.grid.shape != [1; 3]
            || extent.depth_or_array_layers != 1
            || output.texture().sample_count() != 1
            || depth.texture().size() != extent
            || depth.texture().format() != wgpu::TextureFormat::Depth32Float
            || view.draws.iter().any(|d| d.overlay)
        {
            return Err(error(
                "fog expects one cell, matching targets and world-only draws",
            ));
        }
        validate_volume_view(size, BYTES as u64, view.scattering.map(|s| s.samples))
            .map_err(error)?;
        let input = DropletExtinctionSceneInput::for_display(
            view.grid,
            view.camera,
            size,
            view.scattering,
            BYTES,
            MAX_CELL_VISITS,
        )
        .map_err(error)?;
        let [color, composed] = self.targets(extent).clone();
        input
            .validate_scene(
                self.shadow.is_some(),
                self.direction,
                color.texture(),
                depth.texture(),
                MAX_OUTPUT_BYTES,
            )
            .map_err(error)?;
        let mut bytes = [0; BYTES];
        bytes[..input.bytes().len()].copy_from_slice(input.bytes());
        // Never overwrite a previous view's uniforms in the same submission.
        let params = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: LABEL,
                contents: &bytes,
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let group = BindGroupBuilder::new(LABEL, &self.layout)
            .buffer(0, &params)
            .texture_view(1, &color)
            .texture_view(2, depth)
            .sampler(3, &self.sampler)
            .build(&self.device);
        self.world
            .encode(encoder, &color, depth, wgpu::Color::BLACK, view.draws);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: LABEL,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &composed,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        if let Some(binding) = &self.shadow {
            pass.set_bind_group(1, &binding.group, &[]);
        }
        pass.draw(0..3, 0..1);
        drop(pass);
        self.display
            .encode(&self.device, encoder, &composed, output);
        Ok(())
    }
}

#[test]
fn single_volume_translates_to_gles_300_with_and_without_shadows() {
    for shadows in [false, true] {
        let shader = source(wgpu::Backend::Gl, shadows);
        assert!(!shader.contains("textureLoad(shadow_depth"));
        assert_eq!(shader.contains("return shadow_visibility(world)"), shadows);
        depth_sample::assert_glsl_shadow_fragment(&shader);
    }
}
