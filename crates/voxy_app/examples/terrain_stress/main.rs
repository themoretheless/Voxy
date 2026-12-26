//! ENG-09: repeatable terrain edit, travel and return on the native voxel renderer.
mod memory;
mod route;
mod window;
use route::{Route, Update};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use voxy_core::ChunkPos;
use voxy_runtime::{
    BootstrapChunk, BootstrapTerrainSource, CompletionKey, JobClass, MAX_BOOTSTRAP_RADIUS,
    RebuildSubmitError, RebuildWorkerPool, TerrainArchive, TerrainArchiveLimits,
    build_streamable_generated_scene, extract_chunk_neighborhood, invalidated_derived_chunks,
    rebuild_bootstrap_chunks,
};
use voxy_world::{ProceduralTerrainGenerator, VoxelView, World};
type Chunks = BTreeMap<ChunkPos, BootstrapChunk>;
type Result<T> = std::result::Result<T, String>;
const TIMEOUT: Duration = Duration::from_secs(90);

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn write_json(path: &Path, data: &Value) -> Result<()> {
    std::fs::write(path, serde_json::to_vec_pretty(data).map_err(error)?).map_err(error)
}
fn cpu_only(route: &mut Route) -> Result<()> {
    let begin = Instant::now();
    while !route.complete {
        route.advance()?;
        if begin.elapsed() > TIMEOUT {
            return Err("CPU route deadline exceeded".into());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}

fn run(out: &Path, cpu: bool, stage: bool) -> Result<()> {
    let started = Instant::now();
    let mut route = Route::new(MAX_BOOTSTRAP_RADIUS)?;
    let setup = started.elapsed().as_nanos();
    println!(
        "Terrain ready: {setup} ns, payload {:?}",
        route.resident.charge
    );
    let mut report = json!({"seed":19,"radius":MAX_BOOTSTRAP_RADIUS,"cpu_only":cpu,"qualified":false,"startup_ns":setup,
 "limits":{"one_window_payload":memory::WINDOW_CHARGE,"old_new_payload":2*memory::WINDOW_CHARGE,"gpu_chunk_buffers":memory::GPU_LIMIT,
 "archive_chunks":memory::ARCHIVE.max_chunks,"archive_bytes":memory::ARCHIVE.max_bytes,"rebuild_payload_per_result":memory::REBUILD_LIMIT,
 "rebuild_workers":1,"rebuild_queue":1,"pending_windows":1}});
    route.stage = stage;
    report["limits"]["staging_bytes"] = json!(if stage {
        voxy_render::PreparedLitWindow::MAX_BYTES
    } else {
        0
    });
    if cpu {
        cpu_only(&mut route)?;
    } else {
        report["window"] = window::measure(&mut route, out)?;
    }
    let verified = route.oracle()?;
    report["final_oracle_chunks"] = json!(verified);
    report["events"] = json!(route.events);
    let passed = !cpu && !cfg!(debug_assertions) && report["window"]["passed"] == true;
    report["qualified"] = passed.into();
    write_json(&out.join("report.json"), &report)?;
    println!("Terrain oracle verified {verified} chunks. Qualified {passed}");
    if !cpu && !passed {
        return Err("terrain frame budget failed; see report.json".into());
    }
    Ok(())
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(
        args.next()
            .ok_or("expected NEW_OUTPUT_DIRECTORY [--cpu|--sync-pack]")?,
    );
    let (cpu, stage) = match args.next() {
        None => (false, true),
        Some(s) if s == "--cpu" => (true, true),
        Some(s) if s == "--sync-pack" => (false, false),
        _ => return Err("unexpected argument".into()),
    };
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    std::fs::create_dir(&out).map_err(error)?;
    let result = run(&out, cpu, stage);
    if let Err(reason) = &result {
        write_json(
            &out.join("failure.json"),
            &json!({"qualified":false,"reason":reason}),
        )?;
    }
    result
}
#[test]
fn negative_boundary_survives_queued_edits_and_roundtrip() -> Result<()> {
    let mut route = Route::new(1)?;
    cpu_only(&mut route)?;
    assert_eq!(route.oracle()?, 9);
    assert!(route.events.iter().any(|e| e["kind"] == "discarded"));
    assert!(route.events.iter().any(|e| e["restored"] == 4));
    assert_eq!(
        route
            .events
            .iter()
            .filter(|e| e["kind"] == "light_budget_refusal")
            .count(),
        1
    );
    assert_eq!(
        route
            .events
            .iter()
            .filter(|e| e["kind"] == "request")
            .count(),
        4
    );
    assert_eq!(
        route
            .events
            .iter()
            .filter(|e| e["kind"] == "window")
            .count(),
        4
    );
    Ok(())
}

#[test]
fn oversized_staging_falls_back_before_upload() -> Result<()> {
    let route = Route::new(1)?;
    let chunk = route
        .resident
        .chunks
        .values()
        .max_by_key(|c| c.mesh.quad_count())
        .unwrap();
    let inputs = (0..1024)
        .map(|x| (ChunkPos { x, y: 0, z: 0 }, &chunk.mesh, &chunk.light))
        .collect::<Vec<_>>();
    let packed =
        voxy_render::PreparedLitWindow::try_pack(&inputs, route.resident.center).map_err(error)?;
    assert!(packed.is_none());
    Ok(())
}
