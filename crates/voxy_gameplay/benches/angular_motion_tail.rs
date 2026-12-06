//! Per-tick tail quantiles for the CPU motion paths; not a total frame benchmark.
//! `angular_motion` reports a median plus one worst tick, which cannot support a p99 verdict:
//! with 21 samples the "tail" is a single observation. This target keeps 3000/1000/300 ticks per
//! path for 1k/10k/100k objects: the first two rows carry real p95/p99/p999 support, while the 100k
//! row has 300 samples, so its p999 is the worst tick and its p99 rests on three samples above it.
//! An optional first argument scales the tick counts. §2.6 needs at least five alternating A/B
//! pairs, which one invocation cannot produce: alternate two builds of this target across separate
//! runs and keep each run's load covariates next to its rows.
use std::{hint::black_box, time::Instant};
use voxy_gameplay::{AngularMotion, AngularMotionBatch};
use voxy_scene::{BehaviorRunner, NodeId, SceneGraph, Transform};

fn build(count: usize) -> (SceneGraph, Vec<NodeId>) {
    let mut scene = SceneGraph::new(count);
    let mut nodes = Vec::with_capacity(count);
    for index in 0..count {
        let parent = if index == 0 {
            None
        } else {
            Some(nodes[(index - 1) / 2])
        };
        let owner = scene.spawn(parent, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                AngularMotion {
                    axis: [0., 1., 0.],
                    radians_per_second: if index % 2 == 0 { 1. } else { -1. },
                },
            )
            .unwrap();
        nodes.push(owner);
    }
    (scene, nodes)
}

/// Index of the `p` quantile in a sorted slice.
fn at(values: &[u128], p: f64) -> u128 {
    let Some(last) = values.len().checked_sub(1) else {
        return 0;
    };
    let index = (p * last as f64).round() as usize;
    values[index.min(last)]
}

fn main() {
    let scale = std::env::args()
        .nth(1)
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(1)
        .min(100);
    println!("objects,path,samples,p50_ns,p95_ns,p99_ns,p999_ns,max_ns");
    for (count, ticks) in [(1000usize, 3000usize), (10000, 1000), (100000, 300)] {
        let rounds = (ticks * scale).max(100);
        let (mut legacy, old_nodes) = build(count);
        let (mut scene, nodes) = build(count);
        let mut runner = BehaviorRunner::default();
        for owner in &old_nodes {
            let motion = *legacy.component::<AngularMotion>(*owner).unwrap().unwrap();
            runner.attach(&mut legacy, *owner, motion).unwrap();
        }
        let mut batch = AngularMotionBatch::new(&scene, count).unwrap();
        let mut samples = [Vec::with_capacity(rounds), Vec::with_capacity(rounds)];
        for round in 0..rounds + 3 {
            for path in if round % 2 == 0 { [0, 1] } else { [1, 0] } {
                let start = Instant::now();
                if path == 0 {
                    runner.fixed_update(&mut legacy, 1. / 60.);
                } else {
                    batch.fixed_step(&mut scene, 1. / 60.).unwrap();
                }
                let elapsed = start.elapsed().as_nanos();
                if round >= 3 {
                    samples[path].push(elapsed);
                }
            }
            if round % 100 == 0 || round == rounds + 2 {
                for index in [0, count / 2, count - 1] {
                    let old = legacy.world_matrix(old_nodes[index]).unwrap();
                    let new = scene.world_matrix(nodes[index]).unwrap();
                    assert!(old.abs_diff_eq(new, 1e-5));
                    black_box(new);
                }
            }
        }
        for (path, values) in samples.iter_mut().enumerate() {
            values.sort_unstable();
            println!(
                "{count},{},{},{},{},{},{},{}",
                if path == 0 { "behavior" } else { "batch" },
                values.len(),
                at(values, 0.50),
                at(values, 0.95),
                at(values, 0.99),
                at(values, 0.999),
                values.last().copied().unwrap_or_default()
            );
        }
    }
}
