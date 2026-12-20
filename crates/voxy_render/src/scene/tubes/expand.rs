//! One record per retained link, expanded directly into the resident index
//! stream. Preserve guide/fibre/link/side order (including depth ties).
use super::{Guide, SceneGeometry};
use std::sync::Arc;

#[derive(Debug)]
pub(super) struct Expansion {
    upload: Arc<crate::ComputeStorage>,
    group: wgpu::BindGroup,
    pipeline: wgpu::ComputePipeline,
    active: Vec<[u32; 4]>,
    next: Vec<[u32; 4]>,
    pending: bool,
    pub(super) tolerance: f32,
    followers: u32,
}

pub(super) fn matches_source(
    guides: &[Guide],
    followers: u32,
    base: u32,
    mut indices: &[u32],
) -> bool {
    let stride = 4 * followers;
    for guide in guides {
        for fibre in 0..followers {
            for j in guide.stations.start..guide.stations.end - 1 {
                let vertex = base + (j as u32) * stride + 4 * fibre;
                for side in 0..4 {
                    let a = vertex + side;
                    let b = vertex + (side + 1) % 4;
                    let Some((quad, rest)) = indices.split_at_checked(6) else {
                        return false;
                    };
                    if quad != [a, b, b + stride, a, b + stride, a + stride] {
                        return false;
                    }
                    indices = rest;
                }
            }
        }
    }
    indices.is_empty()
}

impl Expansion {
    pub(super) async fn new(
        device: &wgpu::Device,
        geometry: &SceneGeometry,
        followers: u32,
        links: usize,
    ) -> Option<Self> {
        let limits = device.limits();
        let size = 4 + 16 * links as u64;
        let usage = wgpu::BufferUsages::STORAGE;
        if links == 0
            || links > limits.max_compute_workgroups_per_dimension as usize
            || followers > 64
            || limits.max_compute_invocations_per_workgroup < 64
            || limits.max_compute_workgroup_size_x < 64
            || limits.max_storage_buffers_per_shader_stage < 2
            || !geometry.indices.usage().contains(usage)
            || size.max(geometry.indices.size()) > limits.max_storage_buffer_binding_size
            || size > limits.max_buffer_size
        {
            return None;
        }
        let allocation = crate::ManagedBufferDescriptor {
            label: "fibre links",
            size,
            contents: None,
            usage: usage | wgpu::BufferUsages::COPY_DST,
        };
        let upload = Arc::new(
            crate::ComputeMemoryBudget::for_device(device)
                .allocate_buffer_batch(&[allocation])
                .ok()?
                .pop()?,
        );
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("fibre indices"),
            source: wgpu::ShaderSource::Wgsl(include_str!("expand.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("fibre indices"),
            layout: None,
            module: &shader,
            entry_point: Some("expand"),
            compilation_options: Default::default(),
            cache: None,
        });
        if let Some(error) = scope.pop().await {
            eprintln!("Voxy fibre indices fallback: {error}");
            return None;
        }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fibre links"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: upload.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: geometry.indices.as_entire_binding(),
                },
            ],
        });
        Some(Self {
            upload,
            group,
            pipeline,
            active: Vec::with_capacity(links),
            next: Vec::with_capacity(links),
            pending: false,
            tolerance: 0.,
            followers,
        })
    }

    pub(super) fn begin(&mut self, tolerance: f32) {
        // Hold the previous scale through subpixel zoom changes, but never
        // keep a coarser chord when the camera moves too close.
        if self.tolerance > tolerance || self.tolerance < 0.85 * tolerance {
            self.tolerance = 0.93 * tolerance;
        }
        self.next.clear();
    }

    pub(super) fn append(&mut self, base: u32, selected: &[usize]) {
        let start = self.next.len() as u32 * self.followers;
        let count = selected.len() as u32 - 1;
        let vertex = |i: usize| base + i as u32 * self.followers * 4;
        for (k, pair) in selected.windows(2).enumerate() {
            self.next
                .push([vertex(pair[0]), vertex(pair[1]), start + k as u32, count]);
        }
    }

    pub(super) fn publish(&mut self, queue: &wgpu::Queue, geometry: &mut SceneGeometry) -> bool {
        if self.next.is_empty() {
            return false;
        }
        if self.active != self.next {
            let count = self.next.len() as u32 * self.followers * 24;
            queue.write_buffer(&self.upload, 0, bytemuck::bytes_of(&self.followers));
            queue.write_buffer(&self.upload, 4, bytemuck::cast_slice(&self.next));
            geometry.index_count = count;
            geometry.mark_shadow_dirty();
            std::mem::swap(&mut self.active, &mut self.next);
            self.pending = true;
        }
        true
    }

    pub(super) fn encode(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if !self.pending {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("fibre indices"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups(self.active.len() as u32, 1, 1);
        self.pending = false;
    }
}
