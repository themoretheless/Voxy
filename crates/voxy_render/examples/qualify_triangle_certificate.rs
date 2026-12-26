//! Differential GPU qualification of archived triangle arithmetic candidates.
use wgpu::util::DeviceExt;
type Case = [[f32; 4]; 9];
const SHADER: &str = include_str!("../src/world_triangle_pair.wgsl");

// This reference uses the original two additions and four independent
// products, including the payloads of invalid intervals.
fn scalar_reference() -> String {
    let mut source = SHADER.to_owned();
    for name in ["wi_add", "wi_mul"] {
        let marker = format!("fn {name}(");
        assert_eq!(source.matches(&marker).count(), 1);
        source = source.replace(&marker, &format!("fn unused_{name}("));
    }
    source.push_str(r"
fn wi_add(a:WorldInterval,b:WorldInterval)->WorldInterval {
 if a.valid==0u||b.valid==0u {return wi_bad();}
 let low=wi_add_endpoint(a.lo,b.lo);let high=wi_add_endpoint(a.hi,b.hi);
 return WorldInterval(low.lo,high.hi,low.valid&high.valid);
}
fn wi_mul(a:WorldInterval,b:WorldInterval)->WorldInterval {
 if a.valid==0u||b.valid==0u {return wi_bad();}
 let p=wi_mul_endpoint(a.lo,b.lo);let q=wi_mul_endpoint(a.lo,b.hi);
 let r=wi_mul_endpoint(a.hi,b.lo);let s=wi_mul_endpoint(a.hi,b.hi);
 return WorldInterval(min(min(p.lo,q.lo),min(r.lo,s.lo)),max(max(p.hi,q.hi),max(r.hi,s.hi)),p.valid&q.valid&r.valid&s.valid);
}
");
    source
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Triangle,
    Products,
    Sums,
}

fn cases(operation: Operation) -> Vec<Case> {
    let mut cases = Vec::<Case>::new();
    let mut seed = 0x747269616e676c65u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as u32
    };
    for i in 0..32768 {
        let mut c = [[0.; 4]; 9];
        for v in &mut c[..8] {
            for x in &mut v[..3] {
                let bits = random();
                *x = if i % 4 == 0 {
                    f32::from_bits(bits)
                } else {
                    (bits as i32 as f32 / 2147483648.) * 2f32.powi((i % 80) - 40)
                };
            }
        }
        if i % 3 == 0 {
            for v in &mut c[4..8] {
                *v = [0.; 4];
            }
        }
        c[8] = [0., 0., 1., 0.];
        cases.push(c);
    }
    // Closed edges, near/far endpoints, adjacent floats, singular and FTZ inputs.
    let edge = [
        0.,
        -0.,
        f32::from_bits(1),
        f32::MIN_POSITIVE,
        0.25,
        0.5,
        1.,
        f32::from_bits(1f32.to_bits() - 1),
        f32::from_bits(1f32.to_bits() + 1),
        -1.,
        f32::MAX,
        f32::INFINITY,
        f32::NAN,
    ];
    for x in edge {
        for y in edge {
            for z in edge {
                let mut c = [[0.; 4]; 9];
                c[0] = [0., 0., 1., 0.];
                c[1] = [1., 0., 0., 0.];
                c[2] = [0., 1., 0., 0.];
                c[3] = [x, y, z, 0.];
                c[8] = [0., 0., 1., 0.];
                cases.push(c);
            }
        }
    }
    if operation != Operation::Triangle {
        cases.clear();
        interval_cases(&mut cases, random);
    }
    cases
}

fn interval_cases(cases: &mut Vec<Case>, mut random: impl FnMut() -> u32) {
    for i in 0..100000 {
        let mut c = [[0.; 4]; 9];
        let a = random();
        let mut ah = random();
        let b = random();
        let mut bh = random();
        if i % 4 < 2 {
            ah = a;
        }
        if i % 4 == 0 || i % 4 == 2 {
            bh = b;
        }
        c[0] = [
            f32::from_bits(a),
            f32::from_bits(ah),
            f32::from_bits(u32::from(i % 11 != 0)),
            0.,
        ];
        c[1] = [
            f32::from_bits(b),
            f32::from_bits(bh),
            f32::from_bits(u32::from(i % 17 != 0)),
            0.,
        ];
        cases.push(c);
    }
    let endpoints = [
        0u32,
        0x80000000,
        1,
        0x007fffff,
        0x00800000,
        0x00800001,
        0x3effffff,
        0x3f000000,
        0x3f7fffff,
        0x3f800000,
        0x3f800001,
        0xbf800000,
        0x7f7fffff,
        0xff7fffff,
        0x7f800000,
        0xff800000,
        0x7fc00001,
        0xffc00001,
        // Adjacent to both wi_normal_bits cutoffs, with either sign.
        0x00ff_ffff,
        0x0100_0000,
        0x0100_0001,
        0x8100_0000,
        0x8100_0001,
        0x7eff_fffe,
        0x7eff_ffff,
        0x7f00_0000,
        0xfeff_ffff,
        0xff00_0000,
    ];
    for a in endpoints {
        for ah in endpoints {
            for b in endpoints {
                for bh in endpoints {
                    let mut c = [[0.; 4]; 9];
                    c[0] = [f32::from_bits(a), f32::from_bits(ah), f32::from_bits(1), 0.];
                    c[1] = [f32::from_bits(b), f32::from_bits(bh), f32::from_bits(1), 0.];
                    cases.push(c);
                }
            }
        }
    }
}

fn body(operation: Operation) -> String {
    let body = if operation != Operation::Triangle {
        r"
struct Input {v:array<vec4<f32>,9>}
@group(0) @binding(0) var<storage,read> inputs:array<Input>;
@group(0) @binding(1) var<storage,read_write> outputs:array<vec4<u32>>;
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id:vec3<u32>) {
 if id.x>=arrayLength(&inputs) {return;}let c=inputs[id.x];
 let a=WorldInterval(c.v[0].x,c.v[0].y,bitcast<u32>(c.v[0].z));let b=WorldInterval(c.v[1].x,c.v[1].y,bitcast<u32>(c.v[1].z));
 let r=wi_mul(a,b);outputs[id.x*2u]=vec4(r.valid,bitcast<u32>(r.lo),bitcast<u32>(r.hi),id.x);outputs[id.x*2u+1u]=vec4(0u);
}
"
    } else {
        r"
struct Input {v:array<vec4<f32>,9>}
@group(0) @binding(0) var<storage,read> inputs:array<Input>;
@group(0) @binding(1) var<storage,read_write> outputs:array<vec4<u32>>;
fn unpack(a:vec4<f32>,b:vec4<f32>)->WorldPair3 {return WorldPair3(vec2(a.x,b.x),vec2(a.y,b.y),vec2(a.z,b.z));}
@compute @workgroup_size(64) fn main(@builtin(global_invocation_id) id:vec3<u32>) {
 if id.x>=arrayLength(&inputs) {return;}let c=inputs[id.x];
 let d=unpack(c.v[0],c.v[4]);let e1=unpack(c.v[1],c.v[5]);let e2=unpack(c.v[2],c.v[6]);let delta=unpack(c.v[3],c.v[7]);
 let result=world_triangle_pair(delta,d,wp_scalar(vec3(0.)),e1,e2,wi_vec(e1),wi_vec(e2),wi_vec(delta),c.v[8].xy,c.v[8].zw);
 outputs[id.x*2u]=vec4(result.state,result.reason,bitcast<u32>(result.t.x),bitcast<u32>(result.t.y));
 outputs[id.x*2u+1u]=bitcast<vec4<u32>>(vec4(result.u,result.v));
}
"
    };

    if operation == Operation::Sums {
        body.replace("wi_mul(a,b)", "wi_add(a,b)")
    } else {
        body.to_owned()
    }
}

fn run(cases: &[Case], candidate: &str, operation: Operation) -> Vec<u8> {
    let body = body(operation);
    let instance = voxy_render::GraphicsOptions::default().create_instance();
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    assert_ne!(adapter.get_info().device_type, wgpu::DeviceType::Cpu);
    println!("TRIANGLE CERTIFICATE GPU {:?}", adapter.get_info());
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(cases),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let size = cases.len() as u64 * 32;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: size * 2,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    for (index, triangle) in [SHADER, candidate].into_iter().enumerate() {
        let source = [
            include_str!("../src/archive_projection_pair.wgsl"),
            triangle,
            body.as_str(),
        ]
        .join("\n");
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("triangle certificate differential"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let output = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: input.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: output.as_entire_binding(),
                },
            ],
        });
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups((cases.len() as u32).div_ceil(64), 1, 1);
        }
        encoder.copy_buffer_to_buffer(&output, 0, &readback, index as u64 * size, size);
    }
    let submission = queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
    device
        .poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: None,
        })
        .unwrap();
    rx.recv().unwrap().unwrap();
    let data = readback.slice(..).get_mapped_range().unwrap();

    data.to_vec()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = std::path::PathBuf::from(args.next().expect("output directory"));
    let input = args.next().expect("candidate WGSL or --scalar-reference");
    let candidate = if input == "--scalar-reference" {
        scalar_reference()
    } else {
        std::fs::read_to_string(&input).unwrap()
    };
    let (mode, operation) = match args.next().as_deref() {
        None => ("triangle", Operation::Triangle),
        Some("--interval-products") => ("interval_product", Operation::Products),
        Some("--interval-sums") => ("interval_sum", Operation::Sums),
        Some(other) => panic!("unexpected mode {other}"),
    };
    assert!(args.next().is_none());
    std::fs::create_dir_all(&root).unwrap();
    let cases = cases(operation);
    let data = run(&cases, &candidate, operation);
    let size = cases.len() * 32;
    assert_eq!(data.len(), size * 2);
    let (a, b) = data.split_at(size);
    let mut states = [0usize; 3];
    let mut mismatches = Vec::new();
    for (i, (x, y)) in a.chunks_exact(32).zip(b.chunks_exact(32)).enumerate() {
        states[u32::from_ne_bytes(x[..4].try_into().unwrap()) as usize] += 1;
        if x != y {
            mismatches.push(i);
        }
    }
    std::fs::write(root.join("inputs.bin"), bytemuck::cast_slice(&cases)).unwrap();
    std::fs::write(root.join("paired-results.bin"), &data).unwrap();
    let summary = serde_json::json!({
        "mode":mode,"cases":cases.len(),"states":states,"mismatches":mismatches,
        "complete_result_bytes_per_case":32,"scalar_reference":input=="--scalar-reference",
        "scope":"GPU differential for arithmetic. Independent exact validation and full scene performance are separate.",
        "fps_qualified":false
    });
    std::fs::write(
        root.join("summary.json"),
        serde_json::to_vec_pretty(&summary).unwrap(),
    )
    .unwrap();
    println!("{summary}");
    assert!(mismatches.is_empty());
}
