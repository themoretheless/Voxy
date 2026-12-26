//! Opt-in complete original street geometry -> shared bounded world-query owner.
#[path = "vertex_cache_capture.rs"]
mod vertex_cache_capture;
use std::{num::NonZeroU32, sync::Arc};
use voxy_render::{ExactWorldNearest, ExactWorldOptions, RayScene, archive_scene::*};

pub fn enabled() -> bool {
    std::env::var("VOXY_STREET_WORLD_RAY_FRAME").as_deref() == Ok("1")
}

fn software_requested() -> bool {
    std::env::var("VOXY_STREET_WORLD_RAY_SOFTWARE").as_deref() == Ok("1")
}

pub fn validate_configuration() -> Result<(), &'static str> {
    if !enabled() {
        return Ok(());
    }
    if !std::env::args().any(|a| a == "--experimental-ray-query") {
        return Err("world ray frame requires --experimental-ray-query");
    }
    if std::env::var_os("VOXY_STREET_COMPUTE_GI").is_none() {
        return Err("VOXY_STREET_WORLD_RAY_FRAME=1 requires VOXY_STREET_COMPUTE_GI=1");
    }
    if std::env::var_os("VOXY_STREET_PAIRED_DDA").is_none() {
        return Err("VOXY_STREET_WORLD_RAY_FRAME=1 requires VOXY_STREET_PAIRED_DDA=1");
    }
    Ok(())
}

#[allow(unsafe_code)]
pub fn experimental_features() -> Result<wgpu::ExperimentalFeatures, Box<dyn std::error::Error>> {
    if !enabled() {
        return Ok(wgpu::ExperimentalFeatures::disabled());
    }
    validate_configuration()?;
    // SAFETY: this explicitly selected experimental ray-query run uses validated
    // archive geometry. The caller opts into wgpu's experimental backend contract.
    Ok(unsafe { wgpu::ExperimentalFeatures::enabled() })
}

fn tile_size() -> Result<[u32; 2], Box<dyn std::error::Error>> {
    let dimension = |name: &str, default: u32| -> Result<u32, Box<dyn std::error::Error>> {
        Ok(std::env::var(name)
            .ok()
            .map(|s| s.parse::<NonZeroU32>())
            .transpose()?
            .map_or(default, NonZeroU32::get))
    };
    let size = [
        dimension("VOXY_STREET_WORLD_RAY_TILE_WIDTH", 512)?,
        dimension("VOXY_STREET_WORLD_RAY_TILE_HEIGHT", 256)?,
    ];
    size[0]
        .checked_mul(size[1])
        .ok_or("world ray tile capacity overflow")?;
    Ok(size)
}

#[expect(
    clippy::too_many_lines,
    reason = "predates the function-size ratchet (docs/PLAN.md R1)"
)]
pub fn prepare(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    geometry: &[ArchiveMeshSource],
    materials: &[ArchiveMaterialSource],
    images: usize,
    tree_instances: [usize; 2],
    gpu_timeout: Option<std::time::Duration>,
) -> Result<Option<Arc<ExactWorldNearest>>, Box<dyn std::error::Error>> {
    if !enabled() {
        return Ok(None);
    }
    let tile = tile_size()?;
    let hit_position =
        std::env::var("VOXY_STREET_WORLD_RAY_POSITION_CONSUMER").as_deref() == Ok("1");
    let query_kind = if hit_position {
        voxy_render::WorldRayQueryKind::MaterialSurface
    } else if std::env::var("VOXY_STREET_WORLD_RAY_HISTORY_ADMISSION").as_deref() == Ok("1") {
        voxy_render::WorldRayQueryKind::HistoryAdmission
    } else {
        voxy_render::WorldRayQueryKind::Nearest
    };
    let started = std::time::Instant::now();
    let preferred = grouped_source(
        tree_instances,
        std::env::var_os("VOXY_STREET_WORLD_RAY_PRIMITIVE_GROUPS").as_deref(),
    );
    let (scene, width) = if let Some(preferred) = preferred {
        let wide = [
            "VOXY_STREET_WORLD_RAY_WIDE_NODES",
            "VOXY_STREET_WORLD_RAY_COMPARE_WIDE",
        ]
        .iter()
        .any(|name| std::env::var(name).as_deref() == Ok("1"));
        RayScene::from_archive_candidates_with_bounded_primitive_groups(
            device,
            geometry,
            0.,
            materials.len(),
            if wide { 8 } else { preferred },
        )?
    } else {
        (RayScene::from_archive_candidates(device, geometry, 0.)?, 0)
    };
    let adapter = device.adapter_info();
    let measured = adapter.backend == wgpu::Backend::Metal
        && adapter.name == "Apple M4 Max"
        && !software_requested()
        && query_kind == voxy_render::WorldRayQueryKind::Nearest
        && width == 2
        && tree_instances == [16, 16];
    let exact_group = std::env::var("VOXY_STREET_WORLD_RAY_EXACT_GROUP")
        .ok()
        .map(|s| s.parse::<NonZeroU32>())
        .transpose()?;
    let (exact_workers, single_ray_queue_claim) = queue_policy(
        measured,
        exact_group,
        std::env::var("VOXY_STREET_WORLD_RAY_EXACT_WORKERS")
            .ok()
            .map(|s| s.parse::<NonZeroU32>())
            .transpose()?,
        std::env::var_os("VOXY_STREET_WORLD_RAY_SINGLE_CLAIM").as_deref(),
    );
    let mut options = ExactWorldOptions {
        hit_position,
        certified_ratio_seed: std::env::var("VOXY_STREET_WORLD_RAY_CERTIFIED_RATIO_SEED")
            .as_deref()
            == Ok("1"),
        exact_vertex_cache: std::env::var("VOXY_STREET_WORLD_RAY_EXACT_VERTEX_CACHE").as_deref()
            == Ok("1"),
        wide_source_nodes: std::env::var("VOXY_STREET_WORLD_RAY_WIDE_NODES").as_deref() == Ok("1"),
        wide_source_near_first: std::env::var("VOXY_STREET_WORLD_RAY_WIDE_NEAR_FIRST").as_deref()
            == Ok("1"),
        compare_wide_same_producer: std::env::var("VOXY_STREET_WORLD_RAY_COMPARE_WIDE").as_deref()
            == Ok("1"),
        skip_zero_prefix_multiply: std::env::var("VOXY_STREET_WORLD_RAY_SKIP_ZERO_PREFIX_MULTIPLY")
            .as_deref()
            == Ok("1"),
        cached_relative_interval: std::env::var("VOXY_STREET_WORLD_RAY_CACHED_RELATIVE_INTERVAL")
            .as_deref()
            == Ok("1"),
        fused_source_affine: std::env::var("VOXY_STREET_WORLD_RAY_FUSED_SOURCE_AFFINE").as_deref()
            == Ok("1"),
        exact_winner_arena_slots: std::env::var("VOXY_STREET_WORLD_RAY_WINNER_SLOTS")
            .ok()
            .and_then(|v| v.parse().ok())
            .and_then(std::num::NonZeroU32::new),
        exact_winner_worker_limit: std::env::var("VOXY_STREET_WORLD_RAY_WINNER_WORKERS")
            .ok()
            .and_then(|v| v.parse().ok())
            .and_then(std::num::NonZeroU32::new),
        geometry_bounds_cache: std::env::var("VOXY_STREET_WORLD_RAY_GEOMETRY_BOUNDS_CACHE")
            .as_deref()
            == Ok("1"),
        geometry_bounds_check: std::env::var("VOXY_STREET_WORLD_RAY_GEOMETRY_BOUNDS_CHECK")
            .as_deref()
            == Ok("1"),
        history_position_admission: std::env::var(
            "VOXY_STREET_WORLD_RAY_HISTORY_POSITION_ADMISSION",
        )
        .as_deref()
            == Ok("1"),
        certify_order: hit_position,
        query_kind,
        history_any_hit: !hit_position
            && std::env::var("VOXY_STREET_WORLD_RAY_ANY_HIT_ADMISSION").as_deref() == Ok("1"),
        native_seed: std::env::var("VOXY_STREET_WORLD_RAY_SEPARATE_NATIVE_SEED").as_deref()
            == Ok("1"),
        traversal_work_stats: std::env::var("VOXY_STREET_WORLD_RAY_WORK_STATS").as_deref()
            == Ok("1"),
        node_reciprocal: use_node_reciprocal(
            tree_instances,
            width,
            cfg!(all(target_os = "macos", target_arch = "aarch64")) && !software_requested(),
            std::env::var_os("VOXY_STREET_WORLD_RAY_NODE_RECIPROCAL").as_deref(),
        ),
        native_source_witness: !hit_position
            && std::env::var("VOXY_STREET_WORLD_RAY_NATIVE_SOURCE_WITNESS").as_deref() == Ok("1"),
        native_triangle_hint: std::env::var("VOXY_STREET_WORLD_RAY_NATIVE_TRIANGLE_HINT")
            .as_deref()
            == Ok("1"),
        separate_native_seed: std::env::var("VOXY_STREET_WORLD_RAY_SEPARATE_NATIVE_SEED")
            .as_deref()
            == Ok("1"),
        guarded_input: true,
        certify_visibility: true,
        defer_nearest: true,
        software_nearest: software_requested(),
        exact_worker_limit: Some(exact_workers),
        exact_group_size: exact_group,
        single_ray_queue_claim,
        ..Default::default()
    };
    let automatic = measured && !manual_profile(|key| std::env::var_os(key).is_some());
    select_full_tile(&mut options, tile, &device.limits(), automatic);
    let scene = Arc::new(scene);
    let job = Arc::new(ExactWorldNearest::with_options(
        device,
        scene.clone(),
        materials,
        images,
        tile[0] * tile[1],
        options,
    )?);
    if job.needs_scene_build() {
        let mut encoder = device.create_command_encoder(&Default::default());
        job.build_scene(&mut encoder);
        let submission = queue.submit([encoder.finish()]);
        if gpu_timeout.is_some() {
            eprintln!(
                "STREET WORLD SOURCE build submitted preparation_seconds={:.3}",
                started.elapsed().as_secs_f64()
            );
        }
        if let Err(error) = device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: gpu_timeout,
        }) {
            // Queue teardown can wait on the same stalled Metal work. Record the
            // failing phase while the queue is still owned by the caller.
            eprintln!("STREET WORLD SOURCE build GPU wait failed: {error}");
            return Err(format!("world ray source build GPU wait: {error}").into());
        }
    }
    eprintln!(
        "STREET WORLD SOURCE ready meshes={} instances={} exact_workers={} source_simplified=false preparation_seconds={:.3}",
        geometry.len(),
        geometry.iter().map(|m| m.instances.len()).sum::<usize>(),
        job.exact_worker_count(),
        started.elapsed().as_secs_f64()
    );
    eprintln!(
        "STREET WORLD consumer_any_hit_admission={} native_source_witness={} node_reciprocal={}",
        job.history_any_hit_enabled(),
        job.native_source_witness_enabled(),
        job.node_reciprocal_enabled()
    );
    eprintln!(
        "STREET WORLD exact_position_consumer={} material_surface_policy={} exact_workers={} exact_group={}",
        hit_position,
        hit_position,
        job.exact_worker_count(),
        job.exact_workgroup_size()
    );
    eprintln!(
        "STREET WORLD SCHEDULING {}",
        serde_json::json!({
            "kind": format!("{:?}",job.query_kind()),
            "certified_ratio_seed": options.certified_ratio_seed,
            "winner_workspace": job.exact_winner_workspace(),
            "primitive_groups": width!=0,
            "primitive_group_width": width,
            "source_table_bytes": job.source_table_bytes(),
            "software_nearest": job.software_nearest_enabled(),
            "nearest_queue_claim_width": if single_ray_queue_claim { 1 } else { 4 },
            "wide_source_nodes": job.wide_source_nodes_enabled(),
            "wide_source_near_first": job.wide_source_near_first_enabled(),
            "wide_source_block_blake3": job.wide_source_digest(),
            "source_simplified": false
        })
    );
    if (std::env::var_os("VOXY_STREET_WORLD_RAY_WINNER_SLOTS").is_some()
        || std::env::var_os("VOXY_STREET_WORLD_RAY_WINNER_WORKERS").is_some())
        && let Some((slots, workers)) = job.exact_winner_workspace()
    {
        eprintln!(
            "STREET WORLD winner_slots={slots} winner_worker_cap={workers} full_slots=512 full_workers={}",
            job.exact_worker_count()
        );
    }
    if let Some(buffer) = job.geometry_bounds_buffer() {
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("prepared source geometry bounds header"),
            size: 64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(buffer, 0, &read, 0, 64);
        let submission = queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: None,
        })?;
        rx.recv()??;
        let bytes = read.slice(..).get_mapped_range()?.to_vec();
        read.unmap();
        let words: Vec<u32> = bytes
            .chunks_exact(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect();
        if words[0] != 1 || words[5] != 0 || (words[7] == 1 && words[6] != words[2]) {
            return Err("source geometry bounds cache did not pass preparation".into());
        }
        eprintln!(
            "STREET WORLD geometry_bounds_header={}",
            serde_json::json!({"ready":words[0],"slots":words[1],"triangles":words[2],"mismatches":words[5],"checked":words[6],"check":words[7],"geometry_revision":[words[8],words[9]]})
        );
    }
    eprintln!(
        "STREET WORLD geometry_bounds_bytes={} geometry_bounds_check={}",
        job.geometry_bounds_bytes(),
        std::env::var("VOXY_STREET_WORLD_RAY_GEOMETRY_BOUNDS_CHECK").as_deref() == Ok("1")
    );
    vertex_cache_capture::capture(device, queue, &job, &scene)?;
    Ok(Some(job))
}

pub fn connect(
    renderer: &mut ArchiveSceneRenderer,
    job: Option<Arc<ExactWorldNearest>>,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(job) = job {
        let tile = tile_size()?;
        let capacity = job.capacity();
        if capacity != tile[0] * tile[1] {
            return Err("world ray tile capacity changed after preparing its owner".into());
        }
        renderer.set_world_ray_frame(job, tile)?;
        eprintln!(
            "STREET WORLD FRAME connected=true regions={} tile={}x{} ray_capacity={} shared_query_owner=true original_full_frame_DDA_skipped=true",
            renderer.world_ray_region_count(),
            tile[0],
            tile[1],
            capacity
        );
    }
    Ok(())
}

// The full tile uses a different bound for the intermediate winner pass.
// Explicit arithmetic experiments and queue settings retain their own budgets.
fn manual_profile(configured: impl Fn(&str) -> bool) -> bool {
    [
        "EXACT_GROUP",
        "EXACT_WORKERS",
        "SINGLE_CLAIM",
        "WINNER_WORKERS",
        "WINNER_SLOTS",
        "CERTIFIED_RATIO_SEED",
        "EXACT_VERTEX_CACHE",
        "GEOMETRY_BOUNDS_CACHE",
        "GEOMETRY_BOUNDS_CHECK",
        "SKIP_ZERO_PREFIX_MULTIPLY",
        "CACHED_RELATIVE_INTERVAL",
        "FUSED_SOURCE_AFFINE",
        "SEPARATE_NATIVE_SEED",
        "NATIVE_SOURCE_WITNESS",
        "NATIVE_TRIANGLE_HINT",
        "ANY_HIT_ADMISSION",
        "NODE_RECIPROCAL",
    ]
    .iter()
    .any(|name| configured(&format!("VOXY_STREET_WORLD_RAY_{name}")))
}

fn select_full_tile(
    options: &mut ExactWorldOptions,
    tile: [u32; 2],
    limits: &wgpu::Limits,
    automatic: bool,
) {
    // 512 workers × 512 integers × 128 radix words. The winner phase
    // reuses this buffer with twice as many workers, half as many slots
    // and the same precision. Inconclusive winners retry the full path.
    const SCRATCH: u64 = 128 * 1024 * 1024;
    if !automatic
        || tile != [512, 256]
        || limits.max_storage_buffer_binding_size < SCRATCH
        || limits.max_buffer_size < SCRATCH
        || limits.max_compute_workgroups_per_dimension < 1024
    {
        return;
    }
    options.exact_worker_limit = NonZeroU32::new(512);
    options.exact_winner_arena_slots = NonZeroU32::new(256);
    options.exact_winner_worker_limit = NonZeroU32::new(1024);
    options.certified_ratio_seed = true;
}

// The 256-worker queue was measured on a native M4 Max using the original
// two-primitive tree bins. Any explicit scheduling override opts out of
// automatic tuning, so old profiling commands retain their original meaning.
fn queue_policy(
    measured: bool,
    group: Option<NonZeroU32>,
    workers: Option<NonZeroU32>,
    claim: Option<&std::ffi::OsStr>,
) -> (NonZeroU32, bool) {
    let auto = measured && group.is_none() && workers.is_none() && claim.is_none();
    let default = if auto { 256 } else { 128 };
    (
        workers.unwrap_or(NonZeroU32::new(default).unwrap()),
        claim.map_or(auto, |v| v == "1"),
    )
}

// The cached reciprocal retains the outward proof and falls back on
// uncertain axes. Limit automatic selection to the measured tree layout.
fn use_node_reciprocal(
    [wood, leaves]: [usize; 2],
    width: usize,
    apple_native: bool,
    configured: Option<&std::ffi::OsStr>,
) -> bool {
    configured.map_or(apple_native && width == 2 && wood > 0 && leaves > 0, |v| {
        v == "1"
    })
}

// A whole-crown leaf would test every source triangle for a ray touching
// that tree's box. Groups retain source IDs and bound the leaf to eight.
fn grouped_source(
    [wood, leaves]: [usize; 2],
    configured: Option<&std::ffi::OsStr>,
) -> Option<usize> {
    match configured {
        None => (wood != 0 && leaves != 0).then_some(2),
        Some(v) if v == "1" || v == "8" => Some(8),
        Some(v) if v == "2" => Some(2),
        Some(v) if v == "4" => Some(4),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        grouped_source, manual_profile, queue_policy, select_full_tile, use_node_reciprocal,
    };
    use std::num::NonZeroU32;
    use voxy_render::ExactWorldOptions;

    #[test]
    fn queue_defaults_honor_manual_policy_and_unmeasured_adapters() {
        let nz = |n| NonZeroU32::new(n).unwrap();
        assert_eq!(queue_policy(true, None, None, None), (nz(256), true));
        assert_eq!(queue_policy(false, None, None, None), (nz(128), false));
        assert_eq!(
            queue_policy(true, None, None, Some("0".as_ref())),
            (nz(128), false)
        );
        assert_eq!(
            queue_policy(true, Some(nz(2)), None, None),
            (nz(128), false)
        );
        assert_eq!(
            queue_policy(true, None, Some(nz(64)), None),
            (nz(64), false)
        );
        assert_eq!(
            queue_policy(false, None, Some(nz(4)), Some("1".as_ref())),
            (nz(4), true)
        );
    }

    #[test]
    fn large_queue_requires_the_measured_tile_and_allocation_limits() {
        let default = wgpu::Limits::default();
        let make = |size, automatic, limits: &wgpu::Limits| {
            let mut options = ExactWorldOptions {
                exact_worker_limit: NonZeroU32::new(256),
                single_ray_queue_claim: true,
                ..Default::default()
            };
            select_full_tile(&mut options, size, limits, automatic);
            (
                options.exact_worker_limit,
                options.exact_winner_arena_slots,
                options.exact_winner_worker_limit,
                options.certified_ratio_seed,
            )
        };
        let n = NonZeroU32::new;
        let old = (n(256), None, None, false);
        assert_eq!(
            make([512, 256], true, &default),
            (n(512), n(256), n(1024), true)
        );
        assert_eq!(make([512, 256], false, &default), old);
        for tile in [[64, 16], [256, 512], [512, 255]] {
            assert_eq!(make(tile, true, &default), old);
        }
        for limits in [
            wgpu::Limits {
                max_buffer_size: 128 * 1024 * 1024 - 1,
                ..default.clone()
            },
            wgpu::Limits {
                max_storage_buffer_binding_size: 128 * 1024 * 1024 - 1,
                ..default.clone()
            },
            wgpu::Limits {
                max_compute_workgroups_per_dimension: 1023,
                ..default.clone()
            },
        ] {
            assert_eq!(make([512, 256], true, &limits), old);
        }
        for suffix in [
            "CERTIFIED_RATIO_SEED",
            "EXACT_GROUP",
            "SINGLE_CLAIM",
            "WINNER_SLOTS",
            "WINNER_WORKERS",
            "EXACT_WORKERS",
            "NATIVE_SOURCE_WITNESS",
            "GEOMETRY_BOUNDS_CACHE",
        ] {
            assert!(manual_profile(
                |key| key == format!("VOXY_STREET_WORLD_RAY_{suffix}")
            ));
        }
        assert!(!manual_profile(
            |key| key == "VOXY_STREET_WORLD_RAY_INPUT_REPLAY"
        ));
    }

    #[test]
    fn automatic_reciprocal_is_scoped_and_can_be_disabled() {
        assert!(use_node_reciprocal([16, 16], 2, true, None));
        assert!(!use_node_reciprocal([16, 16], 2, false, None));
        assert!(!use_node_reciprocal([16, 0], 2, true, None));
        assert!(!use_node_reciprocal([16, 16], 8, true, None));
        assert!(!use_node_reciprocal([16, 16], 2, true, Some("0".as_ref())));
        assert!(use_node_reciprocal([0, 0], 0, false, Some("1".as_ref())));
    }

    #[test]
    fn tree_geometry_selects_groups_unless_explicitly_overridden() {
        assert_eq!(grouped_source([16, 16], None), Some(2));
        assert_eq!(grouped_source([0, 0], None), None);
        assert_eq!(grouped_source([16, 16], Some("0".as_ref())), None);
        for (value, width) in [("1", 8), ("8", 8), ("2", 2), ("4", 4)] {
            assert_eq!(grouped_source([0, 0], Some(value.as_ref())), Some(width));
        }
    }
}
