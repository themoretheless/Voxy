//! Display-only output for the same extinction integral as diagnostic readback.
//! No ray/color storage scales with the viewport on the upload side.
use crate::{
    ComputeError, DropletExtinctionSceneInput, ProcessedColorTarget, ShadowMap, ShadowSettings,
    droplet_extinction::directional_shadow_direction,
    shadow_visibility::{SHADOW, ShadowBindings},
};
use voxy_gpu_core::{BindGroupBuilder, BindGroupLayoutBuilder};

const SOURCE: &str = concat!(
    include_str!("../medium_transport.wgsl"),
    include_str!("../droplet_extinction_common.wgsl"),
    include_str!("../droplet_extinction_scene.wgsl"),
    include_str!("../scene_fog/optics.wgsl"),
    include_str!("../scene_fog_output.wgsl"),
);

#[derive(Debug)]
pub struct FogTransport {
    device: wgpu::Device,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    shadow: Option<ShadowBindings>,
    direction: Option<[f32; 3]>,
}

/// Retain the immutable input and output snapshot until submission retires.
#[derive(Debug)]
pub struct FogFrame {
    parameters: crate::ComputeStorage,
    pub(super) output: ProcessedColorTarget,
    shadow: Option<wgpu::BindGroup>,
}

impl FogFrame {
    #[must_use]
    pub fn allocation_bytes(&self) -> u64 {
        let texture = self.output.texture();
        self.parameters.size()
            + u64::from(texture.width()) * u64::from(texture.height()) * 8
            + if self.shadow.is_some() { 80 } else { 0 }
    }
}

impl FogTransport {
    pub async fn with_directional_shadow(
        device: &wgpu::Device,
        map: &ShadowMap,
        settings: ShadowSettings,
    ) -> Result<Self, ComputeError> {
        let direction = directional_shadow_direction(settings)?;
        let bindings =
            ShadowBindings::with_visibility(device, map, settings, wgpu::ShaderStages::COMPUTE)
                .map_err(|e| ComputeError::Validation(e.to_string()))?;
        Self::create(device, Some(bindings), direction).await
    }

    pub fn update_directional_shadow(
        &mut self,
        map: &ShadowMap,
        settings: ShadowSettings,
    ) -> Result<(), ComputeError> {
        let old = self.shadow.as_ref().ok_or(ComputeError::Unsupported)?;
        let direction = directional_shadow_direction(settings)?;
        let next = old
            .snapshot(&self.device, map, settings)
            .map_err(|e| ComputeError::Validation(e.to_string()))?;
        self.shadow = Some(next);
        self.direction = direction;
        Ok(())
    }

    pub(super) async fn create(
        device: &wgpu::Device,
        shadow: Option<ShadowBindings>,
        direction: Option<[f32; 3]>,
    ) -> Result<Self, ComputeError> {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let stage = wgpu::ShaderStages::COMPUTE;
        let layout = BindGroupLayoutBuilder::new(Some("fog display"))
            .storage_buffer(0, stage, true)
            .texture_2d(
                1,
                stage,
                wgpu::TextureSampleType::Float { filterable: false },
            )
            .texture_2d(2, stage, wgpu::TextureSampleType::Depth)
            .entry(wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: stage,
                count: None,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::Rgba16Float,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
            })
            .build(device);
        let mut groups = vec![Some(&layout)];
        let mut source = SOURCE.replace("storage, read_write", "storage, read");
        if let Some(snapshot) = &shadow {
            groups.push(Some(&snapshot.layout));
            source = source.replace(
                "fn solid_visibility(world:vec3<f32>)->f32 {return 1.0;}",
                "fn solid_visibility(world:vec3<f32>)->f32 {return shadow_visibility(world);}",
            );
            source.push_str(&SHADOW.replace("@group(2)", "@group(1)"));
        }
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fog display"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fog display"),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("fog display"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("cs_main"),
            compilation_options: Default::default(),
            cache: None,
        });
        if let Some(e) = scope.pop().await {
            return Err(ComputeError::Validation(e.to_string()));
        }
        Ok(Self {
            device: device.clone(),
            pipeline,
            layout,
            shadow,
            direction,
        })
    }

    pub(super) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        input: &DropletExtinctionSceneInput,
        targets: &super::FogTargets,
    ) -> Result<FogFrame, ComputeError> {
        let [w, h] = targets.size();
        input.validate_scene(
            self.shadow.is_some(),
            self.direction,
            targets.color.texture(),
            targets.depth.texture(),
            super::MAX_OUTPUT_BYTES,
        )?;
        let [x, y, z] = input.workgroups();
        if x.max(y).max(z) > self.device.limits().max_compute_workgroups_per_dimension {
            return Err(ComputeError::InvalidDispatch);
        }
        let output = ProcessedColorTarget::new(&self.device, w, h, true)
            .map_err(|e| ComputeError::Validation(e.to_string()))?;
        let parameters = crate::ComputeMemoryBudget::for_device(&self.device)
            .allocate_storage("fog grid and camera", input.bytes())?;
        let bindings = BindGroupBuilder::with_capacity(Some("fog display"), 4)
            .buffer(0, &parameters)
            .texture_view(1, targets.color.view())
            .texture_view(2, &targets.depth)
            .texture_view(3, output.view())
            .build(&self.device, &self.layout);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("fog display"),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        if let Some(snapshot) = &self.shadow {
            pass.set_bind_group(1, &snapshot.group, &[]);
        }
        pass.dispatch_workgroups(x, y, z);
        Ok(FogFrame {
            parameters,
            output,
            shadow: self.shadow.as_ref().map(|s| s.group.clone()),
        })
    }
}
