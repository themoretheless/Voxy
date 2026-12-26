//! Isolated arithmetic audit; operands only are uploaded, never CPU outcomes.
use std::borrow::Cow;
use wgpu::util::DeviceExt;

#[path = "../../voxy_render/src/world_exact_zero_prefix.rs"]
mod zero_prefix;
struct Audit {
    entry: &'static str,
    sources: Vec<&'static str>,
}

fn selected_mode() -> Result<Audit, &'static str> {
    let mut selected = None;
    for mode in [
        "RATIO_SEED",
        "RATIO",
        "FLOAT_PRODUCT",
        "POSITION_ADMISSION",
        "AXIS",
    ] {
        if std::env::var(format!("VOXY_RAY_INTEGER_{mode}")).as_deref() == Ok("1")
            && selected.replace(mode).is_some()
        {
            return Err("select one arithmetic audit mode");
        }
    }
    let ratio = include_str!("../../voxy_render/src/world_exact_ratio.wgsl");
    let (entry, sources) = match selected {
        Some("RATIO_SEED") => (
            "main_ratio_seed_audit",
            vec![
                ratio,
                include_str!("../../voxy_render/src/world_exact_ratio_seed.wgsl"),
                include_str!("ratio_seed_audit.wgsl"),
            ],
        ),
        Some("RATIO") => (
            "main_ratio_audit",
            vec![ratio, include_str!("ratio_rounding_audit.wgsl")],
        ),
        Some("FLOAT_PRODUCT") => (
            "main_float_product_audit",
            vec![include_str!("float_product_audit.wgsl")],
        ),
        Some("POSITION_ADMISSION") => (
            "main_position_admission_audit",
            vec![
                include_str!("../../voxy_render/src/world_exact_history_position.wgsl"),
                include_str!("position_admission_audit.wgsl"),
            ],
        ),
        Some("AXIS") => {
            let (axis, _) = include_str!("../../voxy_render/src/world_exact.wgsl")
                .split_once("fn exact_vertex(")
                .ok_or("missing production exact axis")?;
            (
                "main_axis_audit",
                vec![include_str!("axis_audit.wgsl"), axis],
            )
        }
        _ => ("main_integer_audit", vec![]),
    };
    Ok(Audit { entry, sources })
}

fn pipeline(device: &wgpu::Device, audit: &Audit) -> wgpu::ComputePipeline {
    let original = include_str!("../../voxy_render/src/world_exact_integer.wgsl");
    let integer_source = if std::env::var("VOXY_RAY_INTEGER_SKIP_ZERO_PREFIX").as_deref() == Ok("1")
    {
        Cow::Owned(zero_prefix::source(original))
    } else {
        Cow::Borrowed(original)
    };
    let mut parts = vec![
        integer_source.as_ref(),
        include_str!("integer_product_audit.wgsl"),
    ];
    parts.extend_from_slice(&audit.sources);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(audit.entry),
        source: wgpu::ShaderSource::Wgsl(parts.join("\n").into()),
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some(audit.entry),
        compilation_options: Default::default(),
        cache: None,
    })
}

pub(super) fn run(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Result<(), Box<dyn std::error::Error>> {
    let source = std::env::var_os("VOXY_RAY_INTEGER_INPUT").ok_or("missing integer input")?;
    let target = std::env::var_os("VOXY_RAY_INTEGER_OUTPUT").ok_or("missing integer output")?;
    let bytes = std::fs::read(source)?;
    if bytes.is_empty() || bytes.len() % 2048 != 0 {
        return Err("integer input ABI mismatch".into());
    }
    let words: Vec<u32> = bytes
        .chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    if words.iter().any(|&v| v > 65535) {
        return Err("non-radix16 digit".into());
    }
    let pipeline = pipeline(device, &selected_mode()?);
    let scratch = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16 * 512 * 128 * 4,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut output = Vec::new();
    for batch in words.chunks(16 * 512) {
        let count = batch.len() / 512;
        let size = count as u64 * 132 * 4;
        let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(batch),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let result = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(
            &scratch,
            0,
            bytemuck::cast_slice(&vec![0xdeadbeefu32; 16 * 512 * 128]),
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: input.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: result.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: scratch.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(count as u32, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&result, 0, &read, 0, size);
        queue.submit([encoder.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(wgpu::PollType::wait_indefinitely())?;
        rx.recv()??;
        {
            let data = read.slice(..).get_mapped_range()?;
            output.extend_from_slice(&data);
        }
        read.unmap();
    }
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(target)?;
    file.write_all(&output)?;
    file.sync_all()?;
    println!(
        "INTEGER PRODUCT AUDIT cases={} scratch_poisoned=true gold_uploaded=false",
        words.len() / 512
    );
    Ok(())
}
