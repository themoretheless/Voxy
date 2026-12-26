//! Serial, instrumented resident draw. This is an isolated GPU test. The
//! screen, input devices and editable document are never touched.
use super::*;
use glam::Vec3;
use std::time::{Duration, Instant};
use voxy_mcp::RequestContext;
use voxy_render::{CameraView, GraphicsOptions, Renderer};

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct Args {
    viewport: Option<[u32; 2]>,
    frames: Option<usize>,
    warmup: Option<usize>,
}

fn times(mut data: Vec<f64>) -> Value {
    if data.is_empty() {
        return Value::Null;
    }
    data.sort_unstable_by(f64::total_cmp);
    let n = data.len();
    let at = |p: usize| data[(p * n).div_ceil(100) - 1];
    json!({"count":n,"p50":at(50),"p95":at(95),"p99":at(99),"max":data[n-1],
        "over833":data.iter().filter(|&&v|v>8.33).count()})
}

fn camera(frame: usize) -> CameraView {
    let phase = frame as f32 * 0.017;
    let eye = Vec3::new(-0.5, 31.5, -0.5);
    let direction = Vec3::new(phase.sin() * 0.25, -1., (phase * 0.5).sin().abs() * 2.).normalize();
    CameraView {
        eye,
        target: eye + direction * 16.,
        up: Vec3::NEG_Z,
        ..Default::default()
    }
}

pub(super) fn measure(doc: &Document, ctx: &RequestContext, value: Value) -> ResultOf<Value> {
    let args: Args = serde_json::from_value(value)?;
    let [width, height] = args.viewport.unwrap_or([1920, 1080]);
    let frames = args.frames.unwrap_or(120);
    let warmup = args.warmup.unwrap_or(30);
    if !(1..=1920).contains(&width)
        || !(1..=1080).contains(&height)
        || !(1..=3600).contains(&frames)
        || warmup > 240
    {
        return Err(
            "expected at most 1920x1080, 1..3600 measured frames and up to 240 warmup frames"
                .into(),
        );
    }
    let total_frames = frames + warmup;
    let started = Instant::now();
    let mut renderer = pollster::block_on(Renderer::new_offscreen(
        width,
        height,
        GraphicsOptions {
            profile_timestamps: true,
            ..Default::default()
        },
    ))?;
    let info = renderer.adapter_info();
    let init = started.elapsed();
    let data: Vec<_> = doc
        .terrain
        .chunks()
        .map(|c| (c.pos, &c.mesh, &c.light))
        .collect();
    let upload = Instant::now();
    renderer.upload_lit_window(&data, doc.terrain.anchor(), None)?;
    let upload_ms = upload.elapsed().as_secs_f64() * 1e3;
    let mut wall = Vec::new();
    // One start/end pair per frame. Metal can copy a pass' end sample into the
    // resolve target before it becomes visible, so resolve the whole batch in
    // one pass after the last frame is idle instead of per frame.
    let batch = voxy_render::FrameTimestampBatch::new(
        renderer.device(),
        renderer.queue(),
        total_frames as u32,
    )?;
    for i in 0..(frames + warmup) {
        if ctx.is_cancelled() || started.elapsed() > Duration::from_secs(55) {
            return Err("terrain profile cancelled or exceeded 55 seconds".into());
        }
        let frame = Instant::now();
        renderer.update_camera(camera(i.saturating_sub(warmup)))?;
        renderer.render_resident_offscreen(batch.frame(i as u32))?;
        if i >= warmup {
            wall.push(frame.elapsed().as_secs_f64() * 1e3);
        }
    }
    let presented = renderer.profile_presented_frames();
    if presented != 0 {
        return Err("unexpected presentation during offscreen profiling".into());
    }
    let (voxel_gpu, complete, timestamp_status, timestamp_error) = match batch.read_ms() {
        Ok(samples) => {
            let decoded = samples.len();
            let measured = samples.get(warmup..).unwrap_or_default().to_vec();
            let measured = measured.len();
            (
                times(samples.get(warmup..).unwrap_or_default().to_vec()),
                measured == frames && decoded == total_frames,
                json!([total_frames, decoded, 0, total_frames - decoded, 0]),
                Value::Null,
            )
        }
        Err(error) => (
            Value::Null,
            false,
            json!([total_frames, 0, 0, total_frames, 0]),
            json!(error),
        ),
    };
    let mut result = doc.summary();
    result["profile"] = json!({
        "adapter":info.name,"backend":format!("{:?}",info.backend),"deviceType":format!("{:?}",info.device_type),
        "viewport":[width,height],"warmup":warmup,"frames":frames,"displayClock":false,
        "presented":presented,"presentedFps":null,"serial":true,"gpuComplete":complete,
        "initializationMs":init.as_secs_f64()*1e3,"uploadCpuMs":upload_ms,
        "uploadBytes":renderer.chunk_upload_bytes(),"chunkBufferBytes":renderer.chunk_buffer_bytes(),
        "timestampStatus":timestamp_status,"timestampError":timestamp_error,"voxelGpuMs":voxel_gpu,
        "submitAndWaitMs":times(wall),"geometryLightHash":doc.terrain.fingerprint()
    });
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quantiles_use_upper_rank_and_never_invent_timestamps() {
        assert_eq!(times(Vec::new()), Value::Null);
        let data = times(vec![8.3333, 1., 2., 8.33]);
        assert_eq!(data["p50"], 2.);
        assert_eq!(data["p99"], 8.3333);
        assert_eq!(data["over833"], 1);
    }
}
