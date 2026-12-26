//! Replay captured Nearest tiles through the production GPU job in isolation.
//! See tools/scene-research/compare_world_queries.py for the paired driver.
use super::{original, world_ray_lighting};
use std::{
    io::{Read, Write},
    time::{Duration, Instant},
};
use voxy_render::{ExactWorldNearest, WorldRayQueryKind};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const RECORD: usize = 20 * 4;
const MAX_RAYS: u32 = 512 * 256;
const TIMEOUT: Duration = Duration::from_mins(1);

fn check_records(input: &[u8], reread: &[u8], output: &[u8]) -> Result<[u32; 4]> {
    if output.len() != input.len()
        || reread.len() != input.len()
        || !input.len().is_multiple_of(RECORD)
    {
        return Err("incomplete Nearest readback".into());
    }
    let mut states = [0; 4];
    for ((before, after), result) in input
        .chunks_exact(RECORD)
        .zip(reread.chunks_exact(RECORD))
        .zip(output.chunks_exact(RECORD))
    {
        // Only these three unused padding words may hold queue links.
        for (i, (a, b)) in before
            .chunks_exact(4)
            .zip(after.chunks_exact(4))
            .enumerate()
        {
            if !matches!(i, 7 | 11 | 15) && a != b {
                return Err(format!("corrupt input word {i}").into());
            }
        }
        if before[72..80] != result[16..24] {
            return Err("ray identity mismatch".into());
        }
        let state = u32::from_le_bytes(result[..4].try_into()?);
        *states
            .get_mut(state as usize)
            .ok_or("unfinished exact queue")? += 1;
    }
    Ok(states)
}

fn measure(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    job: &ExactWorldNearest,
    readback: &wgpu::Buffer,
    data: &[u8],
) -> Result<serde_json::Value> {
    let count = data.len() / RECORD;
    let bytes = data.len() as u64;
    queue.write_buffer(job.input(), 0, data);
    let mut encoder = device.create_command_encoder(&Default::default());
    job.encode(&mut encoder, u32::try_from(count)?)?;
    encoder.copy_buffer_to_buffer(job.output(), 0, readback, 0, bytes);
    encoder.copy_buffer_to_buffer(job.input(), 0, readback, bytes, bytes);
    let commands = encoder.finish();
    let slice = readback.slice(..2 * bytes);
    let (tx, rx) = std::sync::mpsc::channel();
    let start = Instant::now();
    let submission = queue.submit([commands]);
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    device.poll(wgpu::PollType::Wait {
        submission_index: Some(submission),
        timeout: Some(TIMEOUT),
    })?;
    rx.recv_timeout(TIMEOUT)??;
    let elapsed = start.elapsed().as_secs_f64() * 1000.;
    let mapped = slice.get_mapped_range()?;
    let (output, reread) = mapped.split_at(data.len());
    let states = check_records(data, reread, output)?;
    let hash = blake3::hash(output);
    drop(mapped);
    readback.unmap();
    Ok(serde_json::json!({
        "rays": count,
        "input": blake3::hash(data).to_string(),
        "output": hash.to_string(),
        "states": states,
        "submit_readback_ms": elapsed,
    }))
}

pub(super) fn run() -> Result<()> {
    if !world_ray_lighting::enabled() {
        return Err("replay requires VOXY_STREET_WORLD_RAY_FRAME=1".into());
    }
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))?;
    let info = adapter.get_info();
    if !matches!(
        info.device_type,
        wgpu::DeviceType::IntegratedGpu | wgpu::DeviceType::DiscreteGpu
    ) {
        return Err("replay requires a physical GPU".into());
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: wgpu::Features::EXPERIMENTAL_RAY_QUERY,
        experimental_features: world_ray_lighting::experimental_features()?,
        required_limits: adapter.limits(),
        ..Default::default()
    }))?;
    let scene = original::generate(0x564f5859, original::Ageing::default())?;
    let tree = original::tree_instances(&scene);
    let job = world_ray_lighting::prepare(
        &device,
        &queue,
        &scene.geometry,
        &scene.materials,
        scene.images.len(),
        tree,
        Some(TIMEOUT),
    )?
    .ok_or("missing world ray job")?;
    if job.output_record_words() != 20
        || job.query_kind() != WorldRayQueryKind::Nearest
        || !(1..=MAX_RAYS).contains(&job.capacity())
    {
        return Err("expected Nearest and a tile of at most 512 * 256 rays".into());
    }
    let mut data = vec![0; job.capacity() as usize * RECORD];
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Nearest replay readback"),
        size: 2 * data.len() as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    writeln!(
        output,
        "{}",
        serde_json::json!({
            "adapter": info.name, "backend": format!("{:?}",info.backend),
            "seed": 0x564f5859, "trees": tree, "exact_workers": job.exact_worker_count(),
            "node_reciprocal": job.node_reciprocal_enabled(), "capacity": job.capacity(),
            "workgroup": job.exact_workgroup_size(),
            "winner_workspace": job.exact_winner_workspace(),
        })
    )?;
    output.flush()?;
    loop {
        let mut header = [0; 4];
        input.read_exact(&mut header)?;
        let count = u32::from_le_bytes(header);
        if count == 0 {
            return Ok(());
        }
        if count > job.capacity() {
            return Err("tile limit exceeded".into());
        }
        let tile = &mut data[..count as usize * RECORD];
        input.read_exact(tile)?;
        let row = measure(&device, &queue, &job, &readback, tile)?;
        writeln!(output, "{row}")?;
        output.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_incomplete_results_wrong_ids_and_modified_input() {
        let ray = [0; RECORD];
        let mut out = ray;
        let mut read = ray;
        for i in [7, 11, 15] {
            read[i * 4] = 9;
        }
        assert_eq!(check_records(&ray, &read, &out).unwrap(), [1, 0, 0, 0]);
        out[0] = 4;
        assert!(check_records(&ray, &read, &out).is_err());
        out[0] = 1;
        assert!(check_records(&ray, &read, &out[1..]).is_err());
        out[16] = 1;
        assert!(check_records(&ray, &read, &out).is_err());
        out[16] = 0;
        read[16] = 1;
        assert!(check_records(&ray, &read, &out).is_err());
    }
}
