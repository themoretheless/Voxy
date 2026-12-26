//! Camera-matched visibility/LOD evidence from the real native offscreen renderer.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Instant;
use voxy_native_player::loader::{LoadedPlayerProject, build_player_registry};
use voxy_native_player::render::OffscreenRenderer;
use voxy_native_player::runtime::StandaloneRuntime;

fn main() {
    if let Err(error) = run() {
        eprintln!("visibility_sweep: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().collect();
    let timed = match args.as_slice() {
        [_, _, _] => false,
        [_, _, _, flag] if flag == "--timed" => true,
        _ => {
            return Err("usage: visibility_sweep <project> <new-output> [--timed]".into());
        }
    };
    let project = PathBuf::from(&args[1]);
    let output = PathBuf::from(&args[2]);
    std::fs::create_dir(&output)
        .map_err(|error| format!("create {}: {error}", output.display()))?;

    let registry = build_player_registry()?;
    let project = LoadedPlayerProject::open(&project, &registry)?;
    let mut runtime = StandaloneRuntime::start(registry, project, false)?;
    if runtime.active_view().is_none() {
        return Err("visibility sweep requires an active orbit camera".into());
    }
    let frames = if timed { 361_u32 } else { 73_u32 };
    let mut target = if timed {
        OffscreenRenderer::profiled(&mut runtime, [1280, 720], frames)?
    } else {
        OffscreenRenderer::new(&mut runtime, [1280, 720])?
    };
    let adapter = target.adapter_info();
    let adapter = json!({
        "name": adapter.name,
        "vendor": adapter.vendor,
        "device": adapter.device,
        "device_type": format!("{:?}", adapter.device_type),
        "backend": format!("{:?}", adapter.backend),
        "driver": adapter.driver,
        "driver_info": adapter.driver_info,
    });
    let mut samples: Vec<Value> = Vec::with_capacity(frames as usize);
    let start = Instant::now();
    for index in 0..frames {
        let middle = (frames - 1) / 2;
        let excursion = if index <= middle {
            index
        } else {
            frames - 1 - index
        };
        let yaw = index as f32 * std::f32::consts::TAU / (frames - 1) as f32;
        let distance = 9. + (256. - 9.) * excursion as f32 / middle as f32;
        let previous = runtime
            .active_view()
            .cloned()
            .ok_or("active orbit camera disappeared")?;
        runtime.orbit_camera(yaw - previous.yaw, 0.);
        runtime.zoom_camera(distance / previous.distance);
        let actual = runtime
            .active_view()
            .cloned()
            .ok_or("active orbit camera disappeared")?;
        target.submit(&mut runtime, timed)?;
        let views = target.last_model_views();
        if views.len() != 1 {
            return Err(format!(
                "frame {index}: expected one model view, got {}",
                views.len()
            ));
        }
        let telemetry = views[0].clone();
        if !timed {
            let png = target.png()?;
            write_new(&output.join(format!("{index:03}.png")), &png)?;
        }
        samples.push(json!({
            "index": index,
            "yaw": actual.yaw,
            "distance": actual.distance,
            "view": telemetry,
        }));
    }
    target.drain()?;
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.;
    let gpu_ms = if timed { target.finish()? } else { Vec::new() };
    let report = json!({
        "version": 1,
        "timed": timed,
        "frames": frames,
        "viewport": [1280, 720],
        "adapter": adapter,
        "ms_per_frame": elapsed_ms / f64::from(frames),
        "gpu_ms": gpu_ms,
        "samples": samples,
    });
    let bytes = serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?;
    write_new(&output.join("sweep.json"), &bytes)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    voxy_assets::save_atomic_new_file(path, bytes, 64 * 1024 * 1024)
        .map_err(|error| error.to_string())
}
