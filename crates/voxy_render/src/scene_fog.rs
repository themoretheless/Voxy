//! Render a camera's linear HDR world and integrate physical fog up to its
//! opaque depth. The caller draws view-local and global UI after tone mapping.

mod raster;
mod transport;
pub use raster::{RasterFogPass, RasterFogView};

const MAX_OUTPUT_BYTES: u64 = 64 * 1024 * 1024;
const MAX_CELL_VISITS: u64 = 1_000_000_000;

/// Admit one full resolution HDR output and the single-cell scene uniform
/// before hosts allocate any color or depth attachments. The grid binding
/// includes the optional light. General grids are checked by the encoder.
/// # Errors
/// Rejects empty or oversized views, insufficient storage and excessive scattering work.
pub fn validate_volume_view(
    [w, h]: [u32; 2],
    max_binding: u64,
    samples: Option<u32>,
) -> Result<(), crate::ComputeError> {
    let pixels = u64::from(w) * u64::from(h);
    if pixels == 0 || pixels > MAX_OUTPUT_BYTES / 8 || max_binding < 176 {
        return Err(crate::ComputeError::MemoryBudget);
    }
    if samples
        .is_some_and(|n| !(1..=128).contains(&n) || pixels > MAX_CELL_VISITS / one_cell_visits(n))
    {
        return Err(crate::ComputeError::WorkBudget);
    }
    Ok(())
}

pub(crate) fn one_cell_visits(samples: u32) -> u64 {
    2 + 2 * u64::from(samples)
}

use transport::FogProgram;
pub use transport::{FogFrame, FogTransport};

use crate::{
    DirectionalScatteringOptions, DropletExtinctionSceneInput, ExtinctionGridView,
    ProcessedColorTarget, RendererError, SceneCamera, SceneDraw, SceneRenderer, SceneView,
    SceneViewTargets, TextureBlit,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FogSampling {
    pub msaa4: bool,
    pub xray: bool,
}

impl FogSampling {
    /// RGBA16Float + Depth32Float, independent X-ray depth when requested,
    /// and single-sample resolve textures for both world channels under MSAA.
    #[must_use]
    pub const fn bytes_per_pixel(self) -> u64 {
        let attachments = if self.xray { 16 } else { 12 };
        if self.msaa4 {
            attachments * 4 + 12
        } else {
            attachments
        }
    }
}

#[derive(Debug)]
struct Multisample {
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    read_depth: wgpu::BindGroup,
}

#[derive(Debug)]
pub struct FogTargets {
    color: ProcessedColorTarget,
    depth: wgpu::TextureView,
    xray: Option<wgpu::TextureView>,
    msaa: Option<Multisample>,
}

impl FogTargets {
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        [self.depth.texture().width(), self.depth.texture().height()]
    }

    #[must_use]
    pub fn sampling(&self) -> FogSampling {
        FogSampling {
            msaa4: self.msaa.is_some(),
            xray: self.xray.is_some(),
        }
    }

    #[must_use]
    pub fn allocation_bytes(&self) -> u64 {
        let [w, h] = self.size();
        u64::from(w) * u64::from(h) * self.sampling().bytes_per_pixel()
    }
}

#[derive(Debug)]
pub struct FogView<'a> {
    pub region: [u32; 4],
    pub camera: SceneCamera,
    pub draws: &'a [SceneDraw<'a>],
    pub grid: ExtinctionGridView<'a>,
    pub scattering: Option<DirectionalScatteringOptions>,
    pub shadow_transport: Option<&'a FogTransport>,
}

#[derive(Debug)]
pub struct SceneFogPass {
    renderer: SceneRenderer,
    transport: FogTransport,
    display: TextureBlit,
    depth_resolve: Option<wgpu::RenderPipeline>,
    shadowed: Option<FogProgram>,
}

fn error(e: impl ToString) -> RendererError {
    RendererError::TemporalConsumer(e.to_string())
}

impl SceneFogPass {
    /// Use the same material shader as the host's ordinary scene renderer.
    pub async fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        material: &str,
    ) -> Result<Self, RendererError> {
        let hdr = wgpu::TextureFormat::Rgba16Float;
        // The built-in material needs no throwaway default pipelines first.
        let renderer = if material == crate::LAMBERT_SCENE_SHADER {
            SceneRenderer::new_lambert(device, hdr)
        } else {
            let mut renderer = SceneRenderer::new(device, hdr);
            renderer
                .reload_shader(device, material)
                .await
                .map_err(error)?;
            renderer
        };
        Ok(Self {
            renderer,
            transport: FogTransport::unshadowed(device).await.map_err(error)?,
            display: TextureBlit::tone_mapped(device, format, 1.)
                .ok_or_else(|| error("invalid fog display exposure"))?,
            depth_resolve: None,
            shadowed: None,
        })
    }

    /// Compile every variant a scene can later ask for: four-sample output,
    /// surface shadows and shadowed scattering. Afterwards this pass only
    /// allocates targets and bindings.
    /// # Errors
    /// Fails on an incompatible material or shader validation.
    pub async fn prepare_variants(
        &mut self,
        device: &wgpu::Device,
        material: &str,
        msaa4: bool,
    ) -> Result<(), RendererError> {
        if msaa4 {
            self.renderer.enable_msaa4(device).await.map_err(error)?;
            self.depth_resolve
                .get_or_insert_with(|| depth_pipeline(device));
        }
        self.renderer
            .prepare_lambert_shadows(material)
            .await
            .map_err(error)?;
        self.shadowed_program(device).await?;
        Ok(())
    }

    async fn shadowed_program(
        &mut self,
        device: &wgpu::Device,
    ) -> Result<&FogProgram, RendererError> {
        if self.shadowed.is_none() {
            let layout = crate::shadow_visibility::ShadowBindings::layout(
                device,
                wgpu::ShaderStages::COMPUTE,
            );
            self.shadowed = Some(
                FogProgram::compile(device, Some(layout))
                    .await
                    .map_err(error)?,
            );
        }
        self.shadowed
            .as_ref()
            .ok_or_else(|| error("missing shadowed fog program"))
    }

    /// Scattering visibility from one directional map, reusing the compiled program.
    /// # Errors
    /// Rejects foreign maps, invalid projections and failed compilation.
    pub async fn directional_transport(
        &mut self,
        device: &wgpu::Device,
        map: &crate::ShadowMap,
        settings: crate::ShadowSettings,
    ) -> Result<FogTransport, RendererError> {
        let program = self.shadowed_program(device).await?;
        FogTransport::from_shadowed_program(device, program, map, settings).map_err(error)
    }

    /// Keep the opaque HDR source and scattering on the same directional map.
    /// # Errors
    /// Fails atomically on incompatible material, projection or device.
    pub async fn set_lambert_shadow(
        &mut self,
        material: &str,
        shadow: Option<(&std::sync::Arc<crate::ShadowMap>, crate::ShadowSettings)>,
    ) -> Result<(), RendererError> {
        self.renderer
            .set_lambert_shadows(
                material,
                shadow.map(|(map, settings)| (std::slice::from_ref(map), settings)),
            )
            .await
            .map_err(error)
    }

    /// Create reusable sources after the host admits their memory cost.
    pub async fn targets(
        &mut self,
        device: &wgpu::Device,
        [w, h]: [u32; 2],
        sampling: FogSampling,
    ) -> Result<FogTargets, RendererError> {
        let color = ProcessedColorTarget::new(device, w, h, true)?;
        let attachment = |format, sample_count, sampled| {
            let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
            if sampled {
                usage |= wgpu::TextureUsages::TEXTURE_BINDING;
            }
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("fog world attachment"),
                    size: color.texture().size(),
                    mip_level_count: 1,
                    sample_count,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let depth_format = wgpu::TextureFormat::Depth32Float;
        let msaa = if sampling.msaa4 {
            self.renderer.enable_msaa4(device).await.map_err(error)?;
            let resolve = self
                .depth_resolve
                .get_or_insert_with(|| depth_pipeline(device));
            let depth = attachment(depth_format, 4, true);
            let read_depth = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("fog MSAA depth source"),
                layout: &resolve.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&depth),
                }],
            });
            Some(Multisample {
                color: attachment(wgpu::TextureFormat::Rgba16Float, 4, false),
                depth,
                read_depth,
            })
        } else {
            None
        };
        Ok(FogTargets {
            depth: attachment(depth_format, 1, true),
            xray: sampling
                .xray
                .then(|| attachment(depth_format, if sampling.msaa4 { 4 } else { 1 }, false)),
            color,
            msaa,
        })
    }

    /// Encode the world, extinction and final display transform. Keep the frame
    /// and its targets alive until the submission completing this encoder retires.
    pub async fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        targets: &FogTargets,
        view: FogView<'_>,
    ) -> Result<FogFrame, RendererError> {
        let [width, height] = targets.size();
        if view.region[2..] != [width, height] || view.draws.iter().any(|d| d.overlay) {
            return Err(error(
                "fog expects world-only draws and a matching viewport",
            ));
        }
        let msaa = targets.msaa.as_ref();
        self.renderer
            .encode_view_frame_targets(
                encoder,
                SceneViewTargets {
                    color: msaa.map_or(targets.color.view(), |m| &m.color),
                    depth: msaa.map_or(&targets.depth, |m| &m.depth),
                    xray_depth: targets.xray.as_ref(),
                    resolve: msaa.map(|_| targets.color.view()),
                    overlay_depth: &targets.depth,
                },
                wgpu::Color::BLACK,
                &[SceneView {
                    viewport: [0, 0, width, height],
                    draws: view.draws,
                }],
                &[],
            )
            .map_err(RendererError::Scene)?;
        if let Some(msaa) = msaa {
            let pipeline = self
                .depth_resolve
                .as_ref()
                .ok_or_else(|| error("missing fog depth pipeline"))?;
            resolve_depth(encoder, pipeline, &msaa.read_depth, &targets.depth);
        }
        let limit = device.limits().max_storage_buffer_binding_size as usize;
        let input = DropletExtinctionSceneInput::for_display(
            view.grid,
            view.camera,
            [width, height],
            view.scattering,
            limit,
            MAX_CELL_VISITS,
        )
        .map_err(error)?;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let frame = view
            .shadow_transport
            .unwrap_or(&self.transport)
            .encode(encoder, &input, targets);
        if let Some(e) = scope.pop().await {
            return Err(error(e));
        }
        let frame = frame.map_err(error)?;
        self.display
            .encode_viewport(device, encoder, frame.output.view(), output, view.region)
            .map_err(RendererError::Scene)?;
        Ok(frame)
    }
}

fn depth_pipeline(device: &wgpu::Device) -> wgpu::RenderPipeline {
    crate::pipeline_count::note();
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("nearest scene depth"),
        source: wgpu::ShaderSource::Wgsl(include_str!("scene_fog_depth.wgsl").into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("fog nearest depth resolve"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn resolve_depth(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    depth: &wgpu::TextureView,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("fog nearest opaque sample"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

/// Clear the shared display and its single-sample UI depth once before the first viewport.
pub fn clear_output(
    encoder: &mut wgpu::CommandEncoder,
    output: &wgpu::TextureView,
    depth: &wgpu::TextureView,
) {
    clear_output_timed(encoder, output, depth, None);
}

/// Begin a composed frame measured through the final overlay pass.
pub fn clear_output_timed(
    encoder: &mut wgpu::CommandEncoder,
    output: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    timing: Option<crate::FrameTimestamps<'_>>,
) {
    let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("fog display clear"),
        timestamp_writes: timing.and_then(|t| t.writes(true, false)),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: output,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ComputeError, OrbitView};

    #[test]
    fn compact_bindings_and_single_cell_work_are_admitted_independently_of_view_pixels() {
        let camera = OrbitView {
            legacy: false,
            ..OrbitView::default()
        }
        .scene_camera(glam::Vec2::new(3840., 2160.))
        .unwrap()
        .unwrap();
        let grid = ExtinctionGridView {
            shape: [1; 3],
            spacing: [1.; 3],
            origin: [0.; 3],
            extinction_m_inverse: &[0.08],
        };
        let light = DirectionalScatteringOptions {
            direction_to_light: [0.4, 0.7, 1.],
            irradiance_rgb: [1.; 3],
            albedo: 0.75,
            asymmetry: 0.15,
            samples: 24,
        };
        for size in [[1920, 1080], [2560, 1600], [3840, 2160]] {
            validate_volume_view(size, 176, Some(24)).unwrap();
            let visits = u64::from(size[0]) * u64::from(size[1]) * 50;
            let pack = |bytes, work| {
                DropletExtinctionSceneInput::for_display(
                    grid,
                    camera,
                    size,
                    Some(light),
                    bytes,
                    work,
                )
            };
            assert_eq!(pack(176, visits).unwrap().bytes().len(), 176);
            assert_eq!(pack(175, visits).unwrap_err(), ComputeError::MemoryBudget);
            assert_eq!(pack(176, visits - 1).unwrap_err(), ComputeError::WorkBudget);
            let unlimited = DropletExtinctionSceneInput::pack(
                grid,
                camera,
                size[0],
                size[1],
                usize::MAX,
                false,
            )
            .unwrap()
            .with_directional_scattering(light, usize::MAX, u64::MAX)
            .unwrap();
            assert_eq!(
                pack(176, MAX_CELL_VISITS).unwrap().bytes(),
                unlimited.bytes()
            );
        }
        assert_eq!(validate_volume_view([4096, 2048], 176, None), Ok(()));
        assert_eq!(
            validate_volume_view([4096, 2049], 176, None),
            Err(ComputeError::MemoryBudget)
        );
        assert!(validate_volume_view([u32::MAX; 2], 176, None).is_err());
        assert!(validate_volume_view([0, 1], 176, None).is_err());
        assert!(validate_volume_view([1, 1], 175, None).is_err());
        assert_eq!(
            validate_volume_view([3840, 2160], 176, Some(128)),
            Err(ComputeError::WorkBudget)
        );
        let dense = DirectionalScatteringOptions {
            samples: 128,
            ..light
        };
        assert_eq!(
            DropletExtinctionSceneInput::for_display(
                grid,
                camera,
                [3840, 2160],
                Some(dense),
                176,
                MAX_CELL_VISITS,
            )
            .unwrap_err(),
            ComputeError::WorkBudget
        );
        let grid = ExtinctionGridView {
            shape: [1, 2, 1],
            extinction_m_inverse: &[0.08; 2],
            ..grid
        };
        assert_eq!(
            DropletExtinctionSceneInput::for_display(
                grid,
                camera,
                [2560, 1600],
                Some(light),
                180,
                MAX_CELL_VISITS,
            )
            .unwrap_err(),
            ComputeError::WorkBudget
        );
    }
}
