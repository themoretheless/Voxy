//! The two edges of a camera-facing ribbon differ only in the sign of
//! two material coordinates. Send each solved station once. Keep the
//! ordinary triangle indices and vertex layout for all render passes.
use super::{SceneError, SceneGeometry, SceneMesh, SceneRenderer, SceneVertex};
use std::sync::Arc;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SceneRibbonSample {
    pub centre: SceneVertex,
    pub tangent: [f32; 3],
    pub profile: [f32; 3],
}

#[derive(Debug)]
pub struct SceneRibbonTransfer {
    geometry_id: u64,
    upload: Arc<crate::ComputeStorage>,
    group: wgpu::BindGroup,
    pipeline: wgpu::ComputePipeline,
    groups: u32,
}

const WORKGROUP: u32 = 64;
const SAMPLE_SIZE: u64 = std::mem::size_of::<SceneRibbonSample>() as u64;

fn input_size(limits: &wgpu::Limits, vertices: usize) -> Option<u64> {
    if !vertices.is_multiple_of(2)
        || vertices == 0
        || limits.max_storage_buffers_per_shader_stage < 4
        || limits.max_compute_invocations_per_workgroup < WORKGROUP
        || limits.max_compute_workgroup_size_x < WORKGROUP
    {
        return None;
    }
    let pairs = u32::try_from(vertices / 2).ok()?;
    let input = 4 + u64::from(pairs) * SAMPLE_SIZE;
    let largest = input.max(u64::from(pairs) * 72);
    (pairs.div_ceil(WORKGROUP) <= limits.max_compute_workgroups_per_dimension
        && largest <= limits.max_storage_buffer_binding_size
        && largest <= limits.max_buffer_size)
        .then_some(input)
}

impl SceneRenderer {
    /// Admit storage for a paired surface and its compute input as one batch.
    /// A constrained device can keep using the ordinary CPU mesh path.
    /// # Errors
    /// Returns an error if neither allocation fits or geometry is invalid.
    pub async fn upload_paired_ribbons(
        &self,
        device: &wgpu::Device,
        mesh: &SceneMesh,
    ) -> Result<(SceneGeometry, Option<SceneRibbonTransfer>), SceneError> {
        let fallback = || self.upload_mesh(device, mesh).map(|g| (g, None));
        let Some(size) = input_size(&device.limits(), mesh.vertices().len()) else {
            return fallback();
        };
        let input = crate::ManagedBufferDescriptor {
            label: "ribbon centreline",
            size,
            contents: None,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        };
        let mut batch = match self.upload_mesh_buffer_batch(
            device,
            mesh,
            &[mesh.indices()],
            [
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                wgpu::BufferUsages::empty(),
            ],
            &[input],
        ) {
            Ok(batch) => batch,
            Err(SceneError::MemoryBudget) => return fallback(),
            Err(error) => return Err(error),
        };
        let geometry = batch.geometries.remove(0);
        let upload = batch.additional_buffers.remove(0);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ribbon pairs"),
            source: wgpu::ShaderSource::Wgsl(include_str!("ribbon.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("ribbon pairs"),
            layout: None,
            module: &shader,
            entry_point: Some("expand"),
            compilation_options: Default::default(),
            cache: None,
        });
        if let Some(error) = scope.pop().await {
            eprintln!("Voxy ribbon upload fallback: {error}");
            return Ok((geometry, None));
        }
        let entries = [
            &upload,
            &geometry.vertices,
            &geometry.normals,
            &geometry.material_coordinates,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, b)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: b.as_entire_binding(),
        })
        .collect::<Vec<_>>();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ribbon streams"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let transfer = SceneRibbonTransfer {
            geometry_id: geometry.identity,
            upload,
            group,
            pipeline,
            groups: 0,
        };
        Ok((geometry, Some(transfer)))
    }
}
impl SceneRibbonTransfer {
    /// Write only solved positions and optical attributes for a fixed topology.
    /// # Errors
    /// Rejects a stale allocation, a changed vertex count or nonfinite samples
    /// before modifying any GPU input.
    pub fn update(
        &mut self,
        queue: &wgpu::Queue,
        geometry: &mut SceneGeometry,
        samples: &[SceneRibbonSample],
    ) -> Result<(), SceneError> {
        self.write(queue, geometry, samples, None)
    }

    /// Change the active topology within the original paired allocation.
    /// All indices must address this level's stations, including when the
    /// backing buffers have additional capacity from a finer view.
    /// # Errors
    /// Rejects invalid indices, capacity overflow, nonfinite samples and
    /// stale or partitioned geometry before writing either stream.
    pub fn update_level(
        &mut self,
        queue: &wgpu::Queue,
        geometry: &mut SceneGeometry,
        samples: &[SceneRibbonSample],
        indices: Vec<u32>,
    ) -> Result<(), SceneError> {
        self.write(queue, geometry, samples, Some(indices))
    }

    fn write(
        &mut self,
        queue: &wgpu::Queue,
        geometry: &mut SceneGeometry,
        samples: &[SceneRibbonSample],
        indices: Option<Vec<u32>>,
    ) -> Result<(), SceneError> {
        self.groups = 0;
        let vertices = samples
            .len()
            .checked_mul(2)
            .ok_or(SceneError::InvalidGeometry)?;
        if geometry.identity != self.geometry_id
            || geometry.partitioned_indices
            || vertices > geometry.vertex_capacity
            || (indices.is_none() && vertices != geometry.normal_cache.vertex_count)
            || samples.is_empty()
        {
            return Err(SceneError::InvalidGeometry);
        }
        if !super::geometry::finite_stream(bytemuck::cast_slice(samples)) {
            return Err(SceneError::NonFiniteVertex);
        }
        if let Some(indices) = indices {
            if indices.is_empty()
                || !indices.len().is_multiple_of(3)
                || indices.len() > geometry.index_capacity
                || indices.iter().any(|&i| i as usize >= vertices)
            {
                return Err(SceneError::InvalidGeometry);
            }
            let len = u32::try_from(indices.len()).map_err(|_| SceneError::InvalidGeometry)?;
            queue.write_buffer(&geometry.indices, 0, bytemuck::cast_slice(&indices));
            geometry.normal_cache.indices = indices;
            geometry.normal_cache.vertex_count = vertices;
            geometry.index_count = len;
        }
        let count = samples.len() as u32;
        queue.write_buffer(&self.upload, 0, bytemuck::bytes_of(&count));
        queue.write_buffer(&self.upload, 4, bytemuck::cast_slice(samples));
        self.groups = count.div_ceil(WORKGROUP);
        geometry.mark_shadow_dirty();
        geometry.coordinate_cache = Vec::new();
        geometry.normal_cache.positions = Vec::new();
        geometry.normal_cache.normals = Vec::new();
        geometry.normal_cache.authored = true;
        geometry.normal_cache.gpu_prefix_dirty = true;
        Ok(())
    }
    pub fn encode(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.groups == 0 {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("expand ribbon pairs"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups(self.groups, 1, 1);
    }
}

#[cfg(test)]
#[path = "ribbon_tests.rs"]
mod tests;
