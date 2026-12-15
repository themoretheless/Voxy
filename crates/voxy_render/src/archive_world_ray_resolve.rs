//! Prepared original-source query region, encoded before opaque lighting.
use crate::{ArchiveWorldRayProducer, ExactWorldNearest, RaySceneError, WorldRayKind};
use std::sync::Arc;
#[path = "world_consumer_pair.rs"]
mod consumer_pair;
#[path = "archive_world_consumer_profile.rs"]
mod consumer_profile;
#[path = "archive_world_ray_profile.rs"]
mod profile;
pub(crate) use consumer_profile::ConsumerWorkspace;
pub(crate) fn consumer_profile_workspace(
    device: &wgpu::Device,
    capacity: u32,
) -> Result<ConsumerWorkspace, RaySceneError> {
    consumer_profile::ConsumerStages::buffers(device, capacity)
}

pub(crate) fn consumer_sorted_workspace(
    device: &wgpu::Device,
    capacity: u32,
) -> Result<ConsumerWorkspace, RaySceneError> {
    consumer_profile::ConsumerStages::sorted_buffers(device, capacity)
}

/// Exact rectangular partition; tile dimensions bound memory, never ray coverage.
pub(crate) fn frame_tiles(
    size: [u32; 2],
    tile: [u32; 2],
    capacity: u32,
) -> Result<Vec<[u32; 4]>, RaySceneError> {
    if size.contains(&0) || tile.contains(&0) {
        return Err(RaySceneError::Capacity);
    }
    let extent = [tile[0].min(size[0]), tile[1].min(size[1])];
    if extent[0]
        .checked_mul(extent[1])
        .is_none_or(|count| count > capacity)
    {
        return Err(RaySceneError::Capacity);
    }
    let mut tiles = Vec::new();
    for y in (0..size[1]).step_by(extent[1] as usize) {
        for x in (0..size[0]).step_by(extent[0] as usize) {
            tiles.push([x, y, extent[0].min(size[0] - x), extent[1].min(size[1] - y)]);
        }
    }
    Ok(tiles)
}

#[derive(Debug)]
pub(crate) struct ArchiveWorldRayFrame {
    kinds: Vec<Vec<ArchiveWorldRayRegion>>,
    tiles: Vec<[u32; 4]>,
    audit_enabled: bool,
    encoded_frames: std::sync::atomic::AtomicU64,
    profile: Option<profile::WorldRayProfile>,
    consumer_pair: Option<consumer_pair::ConsumerPair>,
    device: wgpu::Device,
}
impl ArchiveWorldRayFrame {
    pub(crate) fn software_nearest_enabled(&self) -> bool {
        self.kinds[0][0].job.software_nearest_enabled()
    }

    pub(crate) fn new(
        device: &wgpu::Device,
        templates: Vec<ArchiveWorldRayRegion>,
        tiles: Vec<[u32; 4]>,
    ) -> Result<Self, RaySceneError> {
        if tiles.is_empty() || !(1..=2).contains(&templates.len()) {
            return Err(RaySceneError::InvalidGeometry);
        }
        let mode = templates[0]
            .consumer_stages
            .as_ref()
            .map(consumer_profile::ConsumerStages::is_sorted);
        if templates.iter().any(|r| {
            r.consumer_stages
                .as_ref()
                .map(consumer_profile::ConsumerStages::is_sorted)
                != mode
        }) {
            return Err(RaySceneError::Unsupported);
        }
        let profile = if std::env::var("VOXY_STREET_WORLD_RAY_STAGE_PROFILE").as_deref() == Ok("1")
        {
            if templates.iter().any(|r| !r.job.can_profile_nearest()) {
                return Err(RaySceneError::Unsupported);
            }
            Some(profile::WorldRayProfile::new(
                device,
                templates.len() * tiles.len(),
                templates[0].job.nearest_profile_stage_count(),
                templates[0].job.nearest_profile_has_native_hint(),
                templates[0].job.nearest_profile_has_native_witness(),
                templates.iter().all(|r| r.cache.is_some()),
                templates[0]
                    .consumer_stages
                    .as_ref()
                    .is_some_and(|s| !s.is_sorted()),
                templates[0]
                    .consumer_stages
                    .as_ref()
                    .is_some_and(consumer_profile::ConsumerStages::is_sorted),
                tiles.len(),
            )?)
        } else {
            None
        };
        let mut kinds = Vec::new();
        for template in templates {
            if template.extent != [tiles[0][2], tiles[0][3]] {
                return Err(RaySceneError::InvalidGeometry);
            }
            let mut regions = vec![template];
            for &[x, y, w, h] in &tiles[1..] {
                let region = regions[0].for_region(device, [x, y], [w, h])?;
                regions.push(region);
            }
            kinds.push(regions);
        }
        let audit_enabled = kinds[0][0].audit_enabled;
        let consumer_pair = if kinds[0][0].original_groups.is_some() {
            let texture = kinds[0][0].views[2].texture();
            if kinds.iter().flatten().any(|r| {
                r.original_groups.is_none()
                    || r.views[2].texture().format() != wgpu::TextureFormat::Rgba32Float
                    || !r.views[2]
                        .texture()
                        .usage()
                        .contains(wgpu::TextureUsages::COPY_SRC)
                    || r.views[2].texture().size() != texture.size()
            }) {
                return Err(RaySceneError::Unsupported);
            }
            Some(consumer_pair::ConsumerPair::new(
                device,
                [texture.width(), texture.height()],
                &tiles,
                kinds.len(),
            )?)
        } else {
            None
        };
        Ok(Self {
            kinds,
            tiles,
            audit_enabled,
            encoded_frames: std::sync::atomic::AtomicU64::new(0),
            profile,
            consumer_pair,
            device: device.clone(),
        })
    }
    pub(super) fn needs_queries(
        &self,
        history_available: bool,
        all_guides_use_history: bool,
    ) -> bool {
        history_available || !all_guides_use_history || self.audit_enabled
    }
    pub(super) fn consumer_sorted(&self) -> bool {
        self.kinds.iter().flatten().all(|r| {
            r.consumer_stages
                .as_ref()
                .is_some_and(consumer_profile::ConsumerStages::is_sorted)
        })
    }
    pub(super) fn encoded_frames(&self) -> u64 {
        self.encoded_frames
            .load(std::sync::atomic::Ordering::Relaxed)
    }
    pub(super) fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        timing: Option<&wgpu::QuerySet>,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
    ) {
        let frame = self
            .encoded_frames
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            + 1;
        let trace_batches =
            frame <= 3 && std::env::var_os("VOXY_STREET_WORLD_RAY_BATCH_TRACE").is_some();
        // wgpu allocates multiple Metal command buffers per region. Submit
        // ordered batches so the queue can drain before the frame is fully
        // encoded. Shared ray scratch remains ordered on the same queue.
        let batch_metal = device.adapter_info().backend == wgpu::Backend::Metal;
        // A submission per region lets a diagnostic locate a stall before
        // the first normal batch completes.
        let single_region = batch_metal
            && trace_batches
            && std::env::var_os("VOXY_STREET_WORLD_RAY_TRACE_SINGLE_REGION").is_some();
        let regions_per_submission = if single_region { 1 } else { 8 };
        if single_region {
            let next = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("archive world-ray first region"),
            });
            let submitted = std::time::Instant::now();
            queue.submit([std::mem::replace(encoder, next).finish()]);
            eprintln!("STREET WORLD frame={frame} submitted_before_regions");
            queue.on_submitted_work_done(move || {
                eprintln!(
                    "STREET WORLD frame={frame} completed_before_regions observed_ms={:.3}",
                    submitted.elapsed().as_secs_f64() * 1000.,
                );
            });
        }
        let mut encoded_regions = 0;
        for (kind, regions) in self.kinds.iter().enumerate() {
            let base = 8 + kind as u32 * 2;
            for (index, region) in regions.iter().enumerate() {
                region.encode_profiled(
                    encoder,
                    timing,
                    (
                        (index == 0).then_some(base),
                        (index + 1 == regions.len()).then_some(base + 1),
                    ),
                    self.consumer_pair
                        .as_ref()
                        .map(|p| (p, kind * self.tiles.len() + index)),
                    self.profile.as_ref().map(|p| {
                        (
                            &p.set,
                            (kind * self.tiles.len() + index) as u32 * p.stage_count() * 2,
                            p.consumer_stage_count(),
                            p.resolve_query(kind * self.tiles.len() + index),
                        )
                    }),
                    (single_region && encoded_regions == 0).then_some((device, queue, frame)),
                );
                encoded_regions += 1;
                if batch_metal && encoded_regions % regions_per_submission == 0 {
                    let next = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("archive world-ray region batch"),
                    });
                    queue.submit([std::mem::replace(encoder, next).finish()]);
                    if trace_batches {
                        let submitted = std::time::Instant::now();
                        let regions = encoded_regions;
                        eprintln!("STREET WORLD frame={frame} submitted_regions={regions}");
                        queue.on_submitted_work_done(move || {
                            eprintln!(
                                "STREET WORLD frame={frame} completed_regions={regions} observed_ms={:.3}",
                                submitted.elapsed().as_secs_f64() * 1000.,
                            );
                        });
                    }
                }
            }
        }
    }
    pub(super) fn profile_snapshot(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Option<serde_json::Value>, Box<dyn std::error::Error>> {
        self.profile
            .as_ref()
            .map(|p| {
                p.snapshot(
                    device,
                    queue,
                    self.tiles.len(),
                    self.kinds.len(),
                    self.encoded_frames(),
                )
            })
            .transpose()
    }
    pub(super) fn same_producer_comparison(
        &self,
        queue: &wgpu::Queue,
    ) -> Result<Option<serde_json::Value>, Box<dyn std::error::Error>> {
        let Some(first) = self.kinds.first().and_then(|v| v.first()).map(|r| &r.job) else {
            return Ok(None);
        };
        if self
            .kinds
            .iter()
            .flatten()
            .any(|r| !Arc::ptr_eq(&r.job, first))
        {
            return Ok(None);
        }
        let mut proof = first.read_same_producer_comparison(queue)?;
        if let (Some(proof), Some(pair)) = (&mut proof, &self.consumer_pair) {
            proof["actual_consumer_HDR"] = pair.proof(&self.device, queue)?;
        }
        Ok(proof)
    }
    pub(super) fn work_stats_buffer(&self) -> Option<&wgpu::Buffer> {
        let first = &self.kinds.first()?.first()?.job;
        if self
            .kinds
            .iter()
            .flatten()
            .any(|r| !Arc::ptr_eq(&r.job, first))
        {
            return None;
        }
        first.traversal_work_stats_buffer()
    }
    pub(super) fn count(&self) -> usize {
        self.kinds.len() * self.tiles.len()
    }
    pub(super) fn audit_buffer(&self, index: usize) -> Option<&wgpu::Buffer> {
        self.kinds
            .get(index / self.tiles.len())?
            .get(index % self.tiles.len())
            .map(ArchiveWorldRayRegion::audit_buffer)
    }
    pub(super) fn rectangles(&self) -> &[[u32; 4]] {
        &self.tiles
    }
}

#[derive(Debug)]
pub(crate) struct ArchiveWorldRayRegion {
    producer: ArchiveWorldRayProducer,
    job: Arc<ExactWorldNearest>,
    pipeline: wgpu::ComputePipeline,
    groups: [wgpu::BindGroup; 3],
    original_groups: Option<([wgpu::BindGroup; 3], crate::ComputeStorage)>,
    extent: [u32; 2],
    audit: crate::ComputeStorage,
    views: [wgpu::TextureView; 3],
    audit_enabled: bool,
    consumer_audit: Option<(wgpu::ComputePipeline, [wgpu::BindGroup; 3])>,
    cache: Option<Arc<crate::ComputeStorage>>,
    cache_check: bool,
    consumer_stages: Option<consumer_profile::ConsumerStages>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visibility_summary_counts_only_full_retry_reasons() {
        let mut records = Vec::new();
        for (state, cause, unknown) in [
            (4_u32, 1_u32, 0_u32),
            (4, 2, 0),
            (4, 3, 2),
            (4, 3, 0),
            (6, 3, 1),
        ] {
            let mut row = [0_u8; 80];
            row[0..4].copy_from_slice(&state.to_le_bytes());
            row[4..8].copy_from_slice(&cause.to_le_bytes());
            row[12..16].copy_from_slice(&unknown.to_le_bytes());
            records.extend(row);
        }
        let result = visibility_summary(&records).unwrap();
        assert_eq!(result["records"], 5);
        assert_eq!(result["states"][4], 4);
        assert_eq!(result["invalid_ray_or_box"], 1);
        assert_eq!(result["traversal_guard"], 1);
        assert_eq!(result["candidate_overflow"], 2);
        assert_eq!(result["overflow_with_unknown_hit"], 1);
        assert!(visibility_summary(&records[1..]).is_err());
    }

    #[test]
    fn input_capture_is_once_unless_a_template_was_selected() {
        let path = |name: &str, frame| super::input_capture_path(name.into(), frame);
        assert_eq!(path("input.bin", 1).unwrap(), "input.bin");
        assert_eq!(path("input.bin", 2), None);
        assert_eq!(path("rays-{frame}.bin", 2).unwrap(), "rays-2.bin");
    }

    #[test]
    fn full_frame_partition_covers_each_pixel_once_and_preserves_partial_edges() {
        for (size, tile, capacity) in [
            ([32, 32], [13, 7], 91),
            ([65, 17], [16, 8], 128),
            ([1, 1], [16, 16], 1),
            ([3840, 2160], [512, 256], 131072),
            ([3840, 2160], [1024, 1024], 1048576),
            ([3840, 2160], [1280, 1280], 1638400),
            ([3840, 2160], [768, 2160], 1658880),
            ([3840, 2160], [3840, 432], 1658880),
            ([3840, 2160], [1024, 512], 524288),
        ] {
            let tiles = frame_tiles(size, tile, capacity).unwrap();
            let mut seen = vec![false; size[0] as usize * size[1] as usize];
            for [x, y, w, h] in tiles {
                assert!(w * h <= capacity);
                for row in y..y + h {
                    for col in x..x + w {
                        let index = (row * size[0] + col) as usize;
                        assert!(!seen[index]);
                        seen[index] = true;
                    }
                }
            }
            assert!(seen.into_iter().all(|v| v));
        }
        assert!(frame_tiles([32, 32], [13, 7], 90).is_err());
        assert!(frame_tiles([0, 32], [13, 7], 91).is_err());
        assert!(frame_tiles([32, 32], [0, 7], 91).is_err());
    }
}

fn original_groups(
    device: &wgpu::Device,
    job: &ExactWorldNearest,
    pipeline: &wgpu::ComputePipeline,
    groups: &[wgpu::BindGroup; 3],
    entries: &[wgpu::BindGroupEntry<'_>],
) -> Result<Option<([wgpu::BindGroup; 3], crate::ComputeStorage)>, RaySceneError> {
    let Some((rays, hits)) = job.same_producer_original_buffers() else {
        return Ok(None);
    };
    let [audit] = crate::ComputeMemoryBudget::for_device(device)
        .allocate_buffers([voxy_gpu_core::ManagedBufferDescriptor {
            label: "original consumer private audit",
            size: 48,
            contents: None,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        }])
        .map_err(|_| RaySceneError::Capacity)?;
    let entries: Vec<_> = entries
        .iter()
        .map(|e| wgpu::BindGroupEntry {
            binding: e.binding,
            resource: match e.binding {
                18 => rays.as_entire_binding(),
                19 => hits.as_entire_binding(),
                20 => audit.as_entire_binding(),
                _ => e.resource.clone(),
            },
        })
        .collect();
    let original = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("same resolve PSO original query binding"),
        layout: &pipeline.get_bind_group_layout(1),
        entries: &entries,
    });
    Ok(Some((
        [groups[0].clone(), original, groups[2].clone()],
        audit,
    )))
}

impl ArchiveWorldRayRegion {
    #[expect(
        clippy::too_many_lines,
        clippy::too_many_arguments,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(crate) fn new(
        device: &wgpu::Device,
        camera: &crate::ComputeStorage,
        guides: &[Arc<voxy_gpu_core::ManagedTexture>; 2],
        producer: ArchiveWorldRayProducer,
        job: Arc<ExactWorldNearest>,
        kind: WorldRayKind,
        extent: [u32; 2],
        background: &wgpu::Texture,
        depth: &wgpu::Texture,
        history: &wgpu::Texture,
        bounds: &wgpu::Texture,
        output: &wgpu::Texture,
        base_constants: &[(&str, f64)],
        cache_requested: bool,
        consumer_workspace: Option<ConsumerWorkspace>,
    ) -> Result<Self, RaySceneError> {
        if !job.query_kind().supports_surface_nearest() {
            return Err(RaySceneError::Unsupported);
        }
        let [audit] = crate::ComputeMemoryBudget::for_device(device)
            .allocate_buffers([voxy_gpu_core::ManagedBufferDescriptor {
                label: "source radiance optional branch audit",
                size: 48,
                contents: None,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
            }])
            .map_err(|_| RaySceneError::Capacity)?;
        let cache_mode = cache_requested && job.history_any_hit_enabled();
        if consumer_workspace.is_some() && !cache_mode {
            return Err(RaySceneError::Unsupported);
        }
        let cache_check = cache_mode
            && std::env::var("VOXY_STREET_WORLD_RAY_CONSUMER_CACHE_CHECK").as_deref() == Ok("1");
        let cache = if cache_mode {
            let [buffer] = crate::ComputeMemoryBudget::for_device(device)
                .allocate_buffers([voxy_gpu_core::ManagedBufferDescriptor {
                    label: "shared exact Float32 consumer colours",
                    size: u64::from(job.capacity()) * 16,
                    contents: None,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                }])
                .map_err(|_| RaySceneError::Capacity)?;
            Some(Arc::new(buffer))
        } else {
            None
        };
        let cache_source = if cache_mode {
            include_str!("archive_world_consumer_cache.wgsl")
        } else {
            "fn world_consumer_pruned(index:u32,admission:u32,ray:ArchiveRayInput)->bool {return false;} fn world_consumer_cached(index:u32,ray:ArchiveRayInput)->vec4<f32> {return archive_world_query_fallback(ray);}"
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("original-source GI/reflection radiance consumer"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "{}\n{}\n{}\n{}\n{}",
                    crate::archive_scene::archive_shader_source(),
                    crate::WORLD_RAY_PRODUCER_WGSL,
                    include_str!("archive_world_ray_resolve.wgsl"),
                    cache_source,
                    consumer_workspace
                        .as_ref()
                        .map_or("", ConsumerWorkspace::source)
                )
                .into(),
            ),
        });
        let audit_enabled = std::env::var_os("VOXY_STREET_WORLD_RAY_RESOLVE_AUDIT").is_some();
        let mut constants = base_constants.to_vec();
        constants.push((
            "ARCHIVE_WORLD_POSITION_BASE",
            job.world_position_offset_bytes()
                .map_or(0., |offset| (offset / 4) as f64),
        ));
        constants.push((
            "ARCHIVE_WORLD_MATERIAL_SIDES",
            if job.query_kind() == crate::WorldRayQueryKind::MaterialSurface {
                1.
            } else {
                0.
            },
        ));
        constants.extend([
            (
                "ARCHIVE_WORLD_RESOLVE_AUDIT",
                if audit_enabled { 1. } else { 0. },
            ),
            (
                "ARCHIVE_WORLD_HIT_WORDS",
                f64::from(job.output_record_words()),
            ),
            (
                "ARCHIVE_TRACE_SSR",
                if matches!(kind, WorldRayKind::Reflection) {
                    1.
                } else {
                    0.
                },
            ),
        ]);
        if cache_mode {
            constants.push((
                "WORLD_CONSUMER_CACHE_CHECK",
                if cache_check { 1. } else { 0. },
            ));
        }
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("source hits to actual GI/reflection texture"),
            layout: None,
            module: &shader,
            entry_point: Some("cs_world_ray_resolve"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &constants,
                ..Default::default()
            },
            cache: None,
        });
        // Views are kept locally while the immutable bindings are created.
        let world = guides[0].create_view(&Default::default());
        let normal = guides[1].create_view(&Default::default());
        let out = output.create_view(&Default::default());
        let back = background.create_view(&Default::default());
        let z = depth.create_view(&Default::default());
        let old_z = history.create_view(&Default::default());
        let ranges = bounds.create_view(&Default::default());
        let image = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let mut resolve_entries = vec![
            image(6, &world),
            image(7, &normal),
            image(8, &out),
            wgpu::BindGroupEntry {
                binding: 12,
                resource: producer.region_uniform().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 18,
                resource: job.input().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 19,
                resource: job.output().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 20,
                resource: audit.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 21,
                resource: job.source_material_words().as_entire_binding(),
            },
        ];
        if let Some(buffer) = &cache {
            resolve_entries.push(wgpu::BindGroupEntry {
                binding: 22,
                resource: buffer.as_entire_binding(),
            });
        }
        let groups = [
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                }],
            }),
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(1),
                entries: &resolve_entries,
            }),
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(2),
                entries: &[
                    image(0, &back),
                    image(3, &z),
                    image(4, &old_z),
                    image(7, &ranges),
                ],
            }),
        ];
        let consumer_audit = if cache_mode
            || (job.history_any_hit_enabled()
                && std::env::var("VOXY_STREET_WORLD_RAY_CONSUMER_ZERO_AUDIT").as_deref() == Ok("1"))
        {
            let audit_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("diagnostic complete fallback zero contribution"),
                layout: None,
                module: &shader,
                entry_point: Some(if cache_mode {
                    "cs_world_consumer_cache"
                } else {
                    "cs_world_consumer_zero_audit"
                }),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
                cache: None,
            });
            let mut audit_entries = vec![
                image(6, &world),
                image(7, &normal),
                wgpu::BindGroupEntry {
                    binding: 12,
                    resource: producer.region_uniform().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 20,
                    resource: audit.as_entire_binding(),
                },
            ];
            if let Some(buffer) = &cache {
                audit_entries.push(wgpu::BindGroupEntry {
                    binding: 17,
                    resource: job.input().as_entire_binding(),
                });
                audit_entries.push(wgpu::BindGroupEntry {
                    binding: 22,
                    resource: buffer.as_entire_binding(),
                });
            }
            let audit_groups = [
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &audit_pipeline.get_bind_group_layout(0),
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: camera.as_entire_binding(),
                    }],
                }),
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &audit_pipeline.get_bind_group_layout(1),
                    entries: &audit_entries,
                }),
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &audit_pipeline.get_bind_group_layout(2),
                    entries: &[
                        image(0, &back),
                        image(3, &z),
                        image(4, &old_z),
                        image(7, &ranges),
                    ],
                }),
            ];
            Some((audit_pipeline, audit_groups))
        } else {
            None
        };
        let consumer_stages = consumer_workspace.map(|buffers| {
            consumer_profile::ConsumerStages::new(
                device,
                &shader,
                &constants,
                buffers,
                camera,
                [&world, &normal],
                producer.region_uniform(),
                job.input(),
                &audit,
                cache.as_ref().unwrap(),
                [&back, &z, &old_z, &ranges],
            )
        });
        let original_groups = original_groups(device, &job, &pipeline, &groups, &resolve_entries)?;
        Ok(Self {
            producer,
            job,
            pipeline,
            groups,
            original_groups,
            extent,
            audit,
            views: [world, normal, out],
            audit_enabled,
            consumer_audit,
            cache,
            cache_check,
            consumer_stages,
        })
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    pub(super) fn for_region(
        &self,
        device: &wgpu::Device,
        offset: [u32; 2],
        extent: [u32; 2],
    ) -> Result<Self, RaySceneError> {
        let producer = self
            .producer
            .for_region(device, &self.job, offset, extent)?;
        let [audit] = crate::ComputeMemoryBudget::for_device(device)
            .allocate_buffers([voxy_gpu_core::ManagedBufferDescriptor {
                label: "shared world resolve region audit",
                size: 48,
                contents: None,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
            }])
            .map_err(|_| RaySceneError::Capacity)?;
        let image = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let mut resolve_entries = vec![
            image(6, &self.views[0]),
            image(7, &self.views[1]),
            image(8, &self.views[2]),
            wgpu::BindGroupEntry {
                binding: 12,
                resource: producer.region_uniform().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 18,
                resource: self.job.input().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 19,
                resource: self.job.output().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 20,
                resource: audit.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 21,
                resource: self.job.source_material_words().as_entire_binding(),
            },
        ];
        if let Some(buffer) = &self.cache {
            resolve_entries.push(wgpu::BindGroupEntry {
                binding: 22,
                resource: buffer.as_entire_binding(),
            });
        }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shared world resolve region"),
            layout: &self.pipeline.get_bind_group_layout(1),
            entries: &resolve_entries,
        });
        let consumer_audit = self.consumer_audit.as_ref().map(|(pipeline, groups)| {
            let mut entries = vec![
                image(6, &self.views[0]),
                image(7, &self.views[1]),
                wgpu::BindGroupEntry {
                    binding: 12,
                    resource: producer.region_uniform().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 20,
                    resource: audit.as_entire_binding(),
                },
            ];
            if let Some(buffer) = &self.cache {
                entries.push(wgpu::BindGroupEntry {
                    binding: 17,
                    resource: self.job.input().as_entire_binding(),
                });
                entries.push(wgpu::BindGroupEntry {
                    binding: 22,
                    resource: buffer.as_entire_binding(),
                });
            }
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shared consumer diagnostic/cache region"),
                layout: &pipeline.get_bind_group_layout(1),
                entries: &entries,
            });
            (
                pipeline.clone(),
                [groups[0].clone(), group, groups[2].clone()],
            )
        });
        let consumer_stages = self.consumer_stages.as_ref().map(|stages| {
            stages.for_region(
                device,
                [&self.views[0], &self.views[1]],
                producer.region_uniform(),
                self.job.input(),
                &audit,
                self.cache.as_ref().unwrap(),
            )
        });
        let groups = [self.groups[0].clone(), group, self.groups[2].clone()];
        let original_groups =
            original_groups(device, &self.job, &self.pipeline, &groups, &resolve_entries)?;
        Ok(Self {
            producer,
            job: self.job.clone(),
            pipeline: self.pipeline.clone(),
            groups,
            original_groups,
            extent,
            audit,
            views: self.views.clone(),
            audit_enabled: self.audit_enabled,
            consumer_audit,
            cache: self.cache.clone(),
            cache_check: self.cache_check,
            consumer_stages,
        })
    }
    pub(super) fn audit_buffer(&self) -> &wgpu::Buffer {
        &self.audit
    }
    pub(super) fn encode(&self, encoder: &mut wgpu::CommandEncoder) {
        self.encode_timed(encoder, None, None, None);
    }
    pub(super) fn encode_timed(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        timing: Option<&wgpu::QuerySet>,
        begin: Option<u32>,
        end: Option<u32>,
    ) {
        self.encode_profiled(encoder, timing, (begin, end), None, None, None);
    }
    #[expect(
        clippy::too_many_lines,
        reason = "predates the function-size ratchet (docs/PLAN.md R1)"
    )]
    fn encode_profiled(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        timing: Option<&wgpu::QuerySet>,
        (begin, end): (Option<u32>, Option<u32>),
        consumer_pair: Option<(&consumer_pair::ConsumerPair, usize)>,
        profile: Option<(&wgpu::QuerySet, u32, u32, Option<u32>)>,
        first_region_trace: Option<(&wgpu::Device, &wgpu::Queue, u64)>,
    ) {
        let trace_stage = |encoder: &mut wgpu::CommandEncoder, stage| {
            if let Some((device, queue, _)) = first_region_trace {
                let visibility = (stage == "visibility"
                    && self.job.traversal_work_stats_buffer().is_some())
                .then(|| {
                    // Work stats exclude UV. A position tail, if present, follows
                    // the contiguous 20-word primary records. Bound staging at 10 MiB.
                    let size = u64::from(self.producer.count().min(131_072)) * 80;
                    let read = device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("first region visibility routing"),
                        size,
                        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                        mapped_at_creation: false,
                    });
                    encoder.copy_buffer_to_buffer(self.job.output(), 0, &read, 0, size);
                    read
                });
                let next = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("archive world-ray diagnostic stage"),
                });
                let traversal_stats = self
                    .job
                    .traversal_work_stats_buffer()
                    .filter(|_| stage == "exact fallback work counters")
                    .map(|stats| {
                        let read = device.create_buffer(&wgpu::BufferDescriptor {
                            label: Some("first region traversal statistics"),
                            size: stats.size(),
                            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                            mapped_at_creation: false,
                        });
                        encoder.copy_buffer_to_buffer(stats, 0, &read, 0, stats.size());
                        read
                    });
                let submitted = std::time::Instant::now();
                queue.submit([std::mem::replace(encoder, next).finish()]);
                eprintln!("STREET WORLD first_region submitted_stage={stage}");
                if let Some(read) = visibility {
                    trace_visibility(read);
                }
                if let Some(read) = traversal_stats {
                    let mapped = read.clone();
                    read.slice(..).map_async(wgpu::MapMode::Read, move |result| {
                        let counters = result
                            .map_err(|error| error.to_string())
                            .and_then(|()| {
                                mapped
                                    .slice(..)
                                    .get_mapped_range()
                                    .map(|bytes| {
                                        let pair = |offset| {
                                            u64::from_le_bytes(bytes[offset..offset + 8].try_into().unwrap())
                                        };
                                        let word = |offset| {
                                            u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
                                        };
                                        (pair(0), pair(8), pair(16), word(40), word(44), pair(48))
                                    })
                                    .map_err(|error| error.to_string())
                            });
                        match counters {
                            Ok((records, nodes, triangles, max_nodes, max_triangles, count)) => {
                                mapped.unmap();
                                eprintln!("STREET WORLD first_region sampled_records={records} visited_nodes={nodes} triangle_tests={triangles} maximum_nodes={max_nodes} maximum_triangles={max_triangles}");
                                eprintln!("STREET WORLD first_region exact_fallback_queued_records={count}");
                            }
                            Err(error) => eprintln!("STREET WORLD first_region traversal statistics unavailable: {error}"),
                        }
                    });
                }
                queue.on_submitted_work_done(move || {
                    eprintln!(
                        "STREET WORLD first_region completed_stage={stage} observed_ms={:.3}",
                        submitted.elapsed().as_secs_f64() * 1000.,
                    );
                });
            }
        };
        if self.cache_check {
            // Keep the mismatch count across frames for this owner.
            encoder.clear_buffer(&self.audit, 0, Some(40));
            encoder.clear_buffer(&self.audit, 44, Some(4));
        } else if self.audit_enabled
            || self.cache.is_some()
            || self.consumer_audit.is_some()
            || self.consumer_stages.is_some()
        {
            encoder.clear_buffer(&self.audit, 0, None);
        }
        // A pass has only one timestamp pair. Keep the legacy whole-component
        // start in a separate boundary pass only when detailed profiling is on.
        if profile.is_some()
            && let Some(set) = timing.filter(|_| begin.is_some())
        {
            let _boundary = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("world producer profile boundary"),
                timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                    query_set: set,
                    beginning_of_pass_write_index: begin,
                    end_of_pass_write_index: None,
                }),
            });
        }
        self.producer.encode_timed(
            encoder,
            if let Some((set, base, _, _)) = profile {
                Some(wgpu::ComputePassTimestampWrites {
                    query_set: set,
                    beginning_of_pass_write_index: Some(base),
                    end_of_pass_write_index: Some(base + 1),
                })
            } else {
                timing
                    .filter(|_| begin.is_some())
                    .map(|set| wgpu::ComputePassTimestampWrites {
                        query_set: set,
                        beginning_of_pass_write_index: begin,
                        end_of_pass_write_index: None,
                    })
            },
        );
        if let Some(stages) = &self.consumer_stages {
            stages.encode(
                encoder,
                self.extent,
                profile.map(|(set, base, _, _)| (set, base + 2)),
            );
        } else if let Some((pipeline, groups)) = &self.consumer_audit {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("consumer contribution calculation"),
                timestamp_writes: profile.filter(|p| p.2 > 0).map(|(set, base, _, _)| {
                    wgpu::ComputePassTimestampWrites {
                        query_set: set,
                        beginning_of_pass_write_index: Some(base + 2),
                        end_of_pass_write_index: Some(base + 3),
                    }
                }),
            });
            pass.set_pipeline(pipeline);
            for (index, group) in groups.iter().enumerate() {
                pass.set_bind_group(index as u32, group, &[]);
            }
            pass.dispatch_workgroups(self.extent[0].div_ceil(8), self.extent[1].div_ceil(8), 1);
        }
        trace_stage(encoder, "ray_generation");
        if let Some((device, queue, frame)) = first_region_trace
            && let Some(path) = std::env::var_os("VOXY_STREET_WORLD_RAY_INPUT_CAPTURE")
            && let Some(path) = input_capture_path(path, frame)
            && let Err(error) = capture_world_ray_input(device, queue, self.job.input(), &path)
        {
            eprintln!("STREET WORLD first_region input capture failed: {error}");
        }
        if let Some((device, _, _)) = first_region_trace
            && let Some(path) = std::env::var_os("VOXY_STREET_WORLD_RAY_INPUT_REPLAY")
        {
            use wgpu::util::DeviceExt as _;
            let input = self.job.input();
            let bytes = std::fs::read(path).expect("read first-region ray replay");
            assert_eq!(bytes.len() as u64, input.size(), "ray replay buffer size");
            let upload = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("first world-ray region replay upload"),
                contents: &bytes,
                usage: wgpu::BufferUsages::COPY_SRC,
            });
            encoder.copy_buffer_to_buffer(&upload, 0, input, 0, input.size());
            trace_stage(encoder, "ray_replay_upload");
        }
        self.job
            .encode_profiled(
                encoder,
                self.producer.count(),
                profile.map(|(set, base, consumer, _)| (set, base + 2 + 2 * consumer)),
                first_region_trace
                    .map(|_| &trace_stage as &dyn Fn(&mut wgpu::CommandEncoder, &'static str)),
            )
            .expect("immutable prepared source region");
        trace_stage(encoder, "ray_query");
        if let Some((pair, index)) = consumer_pair {
            let (groups, audit) = self
                .original_groups
                .as_ref()
                .expect("paired original bindings");
            encoder.clear_buffer(audit, 0, None);
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("same PSO original query consumer"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            for (i, group) in groups.iter().enumerate() {
                pass.set_bind_group(i as u32, group, &[]);
            }
            pass.dispatch_workgroups(self.extent[0].div_ceil(8), self.extent[1].div_ceil(8), 1);
            drop(pass);
            pair.original(encoder, self.views[2].texture(), index);
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("original-source GI/reflection resolve"),
            timestamp_writes: if let Some((set, _, _, Some(sample))) = profile {
                debug_assert!(end.is_none());
                Some(wgpu::ComputePassTimestampWrites {
                    query_set: set,
                    beginning_of_pass_write_index: Some(sample),
                    end_of_pass_write_index: Some(sample + 1),
                })
            } else {
                timing
                    .filter(|_| end.is_some())
                    .map(|set| wgpu::ComputePassTimestampWrites {
                        query_set: set,
                        beginning_of_pass_write_index: None,
                        end_of_pass_write_index: end,
                    })
            },
        });
        pass.set_pipeline(&self.pipeline);
        for (index, group) in self.groups.iter().enumerate() {
            pass.set_bind_group(index as u32, group, &[]);
        }
        pass.dispatch_workgroups(self.extent[0].div_ceil(8), self.extent[1].div_ceil(8), 1);
        drop(pass);
        if let Some((pair, index)) = consumer_pair {
            pair.compare(encoder, self.views[2].texture(), index);
        }
    }
}

// Same 20-word primary records as world_visibility_fast.wgsl. The diagnostic
// causes are private state-4 payloads, overwritten before normal resolution.
fn visibility_summary(bytes: &[u8]) -> Result<serde_json::Value, &'static str> {
    if !bytes.len().is_multiple_of(80) {
        return Err("truncated visibility record");
    }
    let mut states = [0_u32; 8];
    let mut causes = [0_u32; 4];
    let mut overflow_with_unknown_hit = 0_u32;
    for record in bytes.chunks_exact(80) {
        let word = |offset| u32::from_le_bytes(record[offset..offset + 4].try_into().unwrap());
        let state = word(0) as usize;
        *states.get_mut(state).ok_or("invalid visibility state")? += 1;
        if state == 4 {
            let cause = word(4) as usize;
            *causes.get_mut(cause).ok_or("invalid visibility route")? += 1;
            if cause == 3 && word(12) > 0 {
                overflow_with_unknown_hit += 1;
            }
        }
    }
    Ok(serde_json::json!({
        "records": bytes.len() / 80,
        "states": states,
        "unclassified": causes[0],
        "invalid_ray_or_box": causes[1],
        "traversal_guard": causes[2],
        "candidate_overflow": causes[3],
        "overflow_with_unknown_hit": overflow_with_unknown_hit,
    }))
}

fn trace_visibility(read: wgpu::Buffer) {
    let mapped = read.clone();
    read.slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let result = result.map_err(|e| e.to_string()).and_then(|()| {
                let summary = mapped
                    .slice(..)
                    .get_mapped_range()
                    .map_err(|e| e.to_string())
                    .and_then(|bytes| visibility_summary(&bytes).map_err(str::to_owned));
                mapped.unmap();
                summary
            });
            match result {
                Ok(summary) => eprintln!("STREET WORLD first_region visibility={summary}"),
                Err(error) => {
                    eprintln!("STREET WORLD first_region visibility routing unavailable: {error}");
                }
            }
        });
}

// A literal captures just the first input. An explicit template collects
// distinct frames without overwriting an earlier capture.
fn input_capture_path(path: std::ffi::OsString, frame: u64) -> Option<std::ffi::OsString> {
    if let Some(template) = path.to_str()
        && template.contains("{frame}")
    {
        return Some(template.replace("{frame}", &frame.to_string()).into());
    }
    (frame == 1).then_some(path)
}

fn capture_world_ray_input(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    input: &wgpu::Buffer,
    path: &std::ffi::OsStr,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Write as _;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("first world-ray region input capture"),
        size: input.size(),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_buffer_to_buffer(input, 0, &readback, 0, input.size());
    let submission = queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
    device.poll(wgpu::PollType::Wait {
        submission_index: Some(submission),
        timeout: Some(std::time::Duration::from_secs(10)),
    })?;
    receive.recv_timeout(std::time::Duration::from_secs(1))??;
    let mapped = readback.slice(..).get_mapped_range()?;
    let mut file = std::fs::File::create_new(path)?;
    if let Err(error) = file.write_all(&mapped) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(error.into());
    }
    eprintln!(
        "STREET WORLD first_region captured_input_bytes={}",
        mapped.len()
    );
    Ok(())
}
