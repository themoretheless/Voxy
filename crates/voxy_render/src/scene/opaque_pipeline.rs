//! Custom opaque pipeline construction for geometry-specific hair materials.
use super::*;

impl SceneRenderer {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn create_single_opaque_pipeline(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        transform_layout: &wgpu::BindGroupLayout,
        texture_layout: &wgpu::BindGroupLayout,
        shader: &wgpu::ShaderModule,
        sample_count: u32,
        shadow_layout: Option<&wgpu::BindGroupLayout>,
        environment_layout: Option<&wgpu::BindGroupLayout>,
        has_tangents: bool,
        reverse_z: bool,
    ) -> wgpu::RenderPipeline {
        let mut layouts = vec![Some(transform_layout), Some(texture_layout)];
        if shadow_layout.is_some() || environment_layout.is_some() {
            layouts.push(shadow_layout);
        }
        if let Some(environment) = environment_layout {
            layouts.push(Some(environment));
        }
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene custom opaque layout"),
            bind_group_layouts: &layouts,
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x4];
        let normal_attributes = wgpu::vertex_attr_array![3 => Float32x3];
        let coordinate_attributes = wgpu::vertex_attr_array![5 => Float32x3];
        let material_attributes = wgpu::vertex_attr_array![4 => Float32x4];
        let tangent_attributes = wgpu::vertex_attr_array![6 => Float32x4];
        let mut vertex_buffers = vec![
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<SceneVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &attributes,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: 12,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &normal_attributes,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &material_attributes,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: 12,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &coordinate_attributes,
            }),
        ];
        if has_tangents {
            vertex_buffers.push(Some(wgpu::VertexBufferLayout {
                array_stride: 16,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &tangent_attributes,
            }));
        }
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("geometry opaque pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &vertex_buffers,
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(if reverse_z {
                    wgpu::CompareFunction::GreaterEqual
                } else {
                    wgpu::CompareFunction::LessEqual
                }),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: sample_count,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}
