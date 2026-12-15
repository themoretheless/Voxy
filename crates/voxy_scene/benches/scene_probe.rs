//! Throwaway per-workload cost probe: one workload per run, selected by env var.
use std::{hint::black_box, time::Instant};

use glam::Vec3;
use voxy_scene::{SceneGraph, Transform};

fn build(count: usize) -> (SceneGraph, Vec<voxy_scene::NodeId>) {
    let mut scene = SceneGraph::new(count);
    let mut nodes = Vec::with_capacity(count);
    for index in 0..count {
        let parent = if index == 0 {
            None
        } else {
            Some(nodes[(index - 1) / 2])
        };
        nodes.push(scene.spawn(parent, Transform::default()).unwrap());
    }
    (scene, nodes)
}

fn main() {
    let workload = std::env::var("VOXY_SCENE_PROBE").unwrap_or_else(|_| "root_edit".to_string());
    let count: usize = std::env::var("VOXY_SCENE_PROBE_N")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(100_000);
    let seconds = std::env::var("VOXY_SCENE_PROBE_SECONDS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(6);
    let (mut scene, nodes) = build(count);
    let mut phase = false;
    let mut edits: Vec<_> = nodes.iter().map(|id| (*id, Transform::default())).collect();
    let leaf = *nodes.last().unwrap();
    let mut checksum = 0_u64;
    let start = Instant::now();
    let mut rounds = 0_u64;
    while start.elapsed().as_secs() < seconds {
        match workload.as_str() {
            "root_edit" => {
                phase = !phase;
                scene
                    .set_local(
                        nodes[0],
                        Transform {
                            translation: if phase { Vec3::X } else { Vec3::ZERO },
                            ..Transform::default()
                        },
                    )
                    .unwrap();
                checksum = checksum
                    .wrapping_add(scene.world_matrix(leaf).unwrap().w_axis.x.to_bits() as u64);
            }
            "one_percent_leaf" => {
                phase = !phase;
                for node in &nodes[count - count / 100..] {
                    scene
                        .set_local(
                            *node,
                            Transform {
                                translation: if phase { Vec3::Y } else { Vec3::ZERO },
                                ..Transform::default()
                            },
                        )
                        .unwrap();
                }
                checksum = checksum
                    .wrapping_add(scene.world_matrix(leaf).unwrap().w_axis.x.to_bits() as u64);
            }
            "all_batch" => {
                phase = !phase;
                for (_, transform) in &mut edits {
                    transform.translation = if phase { Vec3::Z } else { Vec3::ZERO };
                }
                scene.set_locals(&edits).unwrap();
                checksum = checksum
                    .wrapping_add(scene.world_matrix(leaf).unwrap().w_axis.x.to_bits() as u64);
            }
            "cached_reads" => {
                for node in &nodes {
                    checksum = checksum
                        .wrapping_add(scene.world_matrix(*node).unwrap().w_axis.x.to_bits() as u64);
                }
            }
            other => panic!("unknown workload {other}"),
        }
        rounds += 1;
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "{workload} n={count} rounds={rounds} ns_per_round={:.1} checksum={checksum:016x}",
        elapsed * 1e9 / rounds as f64
    );
}
