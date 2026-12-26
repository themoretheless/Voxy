//! Time complete snapshots with deterministic scene content. Pass object and
//! sample counts after --. Hashing and fixture construction are outside timing.
use std::{hint::black_box, time::Instant};
use voxy_scene::{
    ComponentRegistry, ObjectId, SceneCheckpointView, SceneDocument, SceneObject, SceneSimulation,
    SimulationLimits,
};

const LIMIT: usize = 64 * 1024 * 1024;

fn main() {
    let mut args = std::env::args().skip(1);
    let count = args.next().map_or(4096, |v| v.parse::<usize>().unwrap());
    let samples = args.next().map_or(10, |v| v.parse::<usize>().unwrap());
    assert!((1..=4096).contains(&count) && (1..=10_000).contains(&samples));
    let name = |i| ObjectId(format!("project.object.{i:04}"));
    let doc = SceneDocument {
        version: SceneDocument::CURRENT_VERSION,
        objects: (0..count)
            .map(|i| SceneObject {
                id: name(i),
                parent: (i > 0).then(|| name((i - 1) / 8)),
                name: format!("Block {i}"),
                active: i % 7 != 6,
                translation: [(i % 32) as f32, (i % 11) as f32, 1.],
                precise_translation_bits: None,
                rotation: [0., 0., 0., 1.],
                scale: [1.; 3],
                components: [("model.v1".into(), serde_json::json!("block"))].into(),
            })
            .collect(),
    };
    let mut registry = ComponentRegistry::default();
    registry.register::<String>("model.v1").unwrap();
    let loaded = doc.load(&registry, count).unwrap();
    let bindings: Vec<_> = doc
        .objects
        .iter()
        .map(|object| (object.id.clone(), loaded.resolve(&object.id).unwrap()))
        .collect();
    let simulation = SceneSimulation::new(
        &loaded.graph,
        SimulationLimits {
            fixed_step: 1. / 60.,
            max_steps: 8,
            max_behaviors: 128,
            max_commands: 256,
        },
    )
    .unwrap();
    let player = || {
        simulation
            .checkpoint(&loaded, &registry, LIMIT)
            .unwrap()
            .to_json(LIMIT)
            .unwrap()
    };
    let editor = || {
        let view = SceneCheckpointView::new(&loaded.graph, bindings.iter().cloned()).unwrap();
        simulation
            .checkpoint_view(&view, &registry, LIMIT)
            .unwrap()
            .to_json(LIMIT)
            .unwrap()
    };
    let document = || loaded.capture(&registry).unwrap().to_json().unwrap();
    assert_eq!(player(), editor());
    measure("document", count, samples, document);
    measure("player", count, samples, player);
    measure("editor", count, samples, editor);
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn cpu_ns() -> Option<i128> {
    use rustix::time::{ClockId, clock_gettime};
    let value = clock_gettime(ClockId::ThreadCPUTime);
    Some(i128::from(value.tv_sec) * 1_000_000_000 + i128::from(value.tv_nsec))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn cpu_ns() -> Option<i128> {
    None
}

fn measure(name: &str, count: usize, samples: usize, run: impl Fn() -> String) {
    let expected = run();
    let mut timings = Vec::with_capacity(samples);
    let mut cpu = Vec::with_capacity(samples);
    for _ in 0..samples {
        let before = cpu_ns();
        let start = Instant::now();
        let result = black_box(run());
        timings.push(start.elapsed().as_nanos());
        if let Some((end, begin)) = cpu_ns().zip(before) {
            cpu.push(end - begin);
        }
        assert_eq!(result, expected);
    }
    println!(
        "{}",
        serde_json::json!({
            "path":name, "objects":count, "bytes":expected.len(),
            "blake3":blake3::hash(expected.as_bytes()).to_hex().as_str(), "ns":timings,
            "thread_cpu_ns": cpu
        })
    );
}
