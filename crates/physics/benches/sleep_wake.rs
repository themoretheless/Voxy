//! Fixed-input release benchmark for jointed sleep/wake islands.
//!
//! Every measured call starts from the same settled checkpoint. Setup, the
//! reference result and result-equivalence assertions are outside the timed
//! region. The public solver entrypoint is intentional: no private benchmark
//! hooks or production-only API changes are required.

use physics::oriented_3d::{ObbBody3D, StaticObb3D};
use physics::oriented_joints_3d::{
    DistanceJoint3D, FixedJoint3D, HingeJoint3D, JointBodies3D, JointEndpoint, JointStatics3D,
    OrientedJoint3D, step_oriented_bodies_with_joints_3d,
};
use serde_json::json;
use std::{hint::black_box, time::Instant};

const GRAVITY: [f64; 3] = [0.0, -9.81, 0.0];
const DT: f64 = 1.0 / 60.0;
const ITERATIONS: usize = 8;

struct Scenario {
    name: &'static str,
    boxes: Vec<ObbBody3D>,
    floors: Vec<StaticObb3D>,
    joints: Vec<OrientedJoint3D>,
    gravity: [f64; 3],
}

fn box_body(center: [f64; 3], half: [f64; 3]) -> ObbBody3D {
    let mut body = ObbBody3D::new_oriented(center, half, [0.0, 0.0, 0.0, 1.0], 1.0, 0.0, 0.6)
        .expect("valid benchmark body");
    body.sleeping = true;
    body
}

fn hinge(body: usize, center: [f64; 3], half_height: f64) -> OrientedJoint3D {
    HingeJoint3D::new(
        JointEndpoint::world([center[0], center[1] + half_height, center[2]]),
        JointEndpoint::on_obb(body, [0.0, half_height, 0.0]),
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    )
    .into()
}

fn many_small_islands(count: usize) -> Scenario {
    let mut boxes = Vec::with_capacity(count);
    let mut joints = Vec::with_capacity(count);
    for index in 0..count {
        let center = [index as f64 * 3.0, 1.0, 0.0];
        boxes.push(box_body(center, [0.5; 3]));
        joints.push(hinge(index, center, 0.5));
    }
    Scenario {
        name: "many-small-islands",
        gravity: GRAVITY,
        boxes,
        floors: Vec::new(),
        joints,
    }
}

fn one_large_island(count: usize) -> Scenario {
    let floor = StaticObb3D::new_oriented(
        [(count - 1) as f64 * 0.5, -0.25, 0.0],
        [count as f64 * 0.5 + 1.0, 0.25, 4.0],
        [0.0, 0.0, 0.0, 1.0],
        0.0,
        0.7,
    )
    .expect("valid benchmark floor");
    let mut boxes = Vec::with_capacity(count);
    let mut joints = Vec::with_capacity(count);
    for index in 0..count {
        boxes.push(box_body([index as f64, 0.5, 0.0], [0.5; 3]));
    }
    joints.push(
        FixedJoint3D::locked(
            JointEndpoint::world([0.0, 0.5, 0.0]),
            JointEndpoint::on_obb(0, [0.0; 3]),
        )
        .into(),
    );
    for index in 0..count - 1 {
        joints.push(
            FixedJoint3D::locked(
                JointEndpoint::on_obb(index, [0.5, 0.0, 0.0]),
                JointEndpoint::on_obb(index + 1, [-0.5, 0.0, 0.0]),
            )
            .into(),
        );
    }
    Scenario {
        name: "one-large-island",
        gravity: GRAVITY,
        boxes,
        floors: vec![floor],
        joints,
    }
}

fn deep_support_chain(count: usize) -> Scenario {
    let floor = StaticObb3D::new_oriented(
        [0.0, -0.25, 0.0],
        [4.0, 0.25, 4.0],
        [0.0, 0.0, 0.0, 1.0],
        0.0,
        0.7,
    )
    .expect("valid benchmark floor");
    // Top-to-bottom storage makes support propagation independent of the
    // natural bottom-to-top construction order.
    let mut boxes: Vec<_> = (0..count)
        .rev()
        .map(|level| box_body([0.0, 0.5 + level as f64, 0.0], [0.5; 3]))
        .collect();
    let hinge_center = [6.0, 1.0, 0.0];
    boxes.push(box_body(hinge_center, [0.5; 3]));
    let joints = vec![hinge(count, hinge_center, 0.5)];
    Scenario {
        name: "deep-support-chain",
        gravity: [0.0; 3],
        boxes,
        floors: vec![floor],
        joints,
    }
}

fn mixed_rigid_spring(pair_count: usize) -> Scenario {
    let stiffness = 100.0;
    let bob_drop = 1.0 + 9.81 / stiffness;
    let mut boxes = Vec::with_capacity(pair_count * 2);
    let mut joints = Vec::with_capacity(pair_count * 2);
    for pair in 0..pair_count {
        let x = pair as f64 * 2.0;
        let anchor = [x, 3.0, 0.0];
        let rigid = pair * 2;
        let bob = rigid + 1;
        boxes.push(box_body([x, 2.5, 0.0], [0.25; 3]));
        boxes.push(box_body([x, 2.5 - bob_drop, 0.0], [0.25; 3]));
        joints.push(
            FixedJoint3D::locked(
                JointEndpoint::on_obb(rigid, [0.0, 0.5, 0.0]),
                JointEndpoint::world(anchor),
            )
            .into(),
        );
        joints.push(
            DistanceJoint3D::spring(
                JointEndpoint::on_obb(bob, [0.0; 3]),
                JointEndpoint::on_obb(rigid, [0.0; 3]),
                1.0,
                stiffness,
                25.0,
            )
            .into(),
        );
    }
    Scenario {
        name: "mixed-rigid+spring",
        gravity: GRAVITY,
        boxes,
        floors: Vec::new(),
        joints,
    }
}

fn step(scenario: &Scenario, boxes: &mut [ObbBody3D]) {
    let mut bodies = JointBodies3D {
        obbs: boxes,
        ..Default::default()
    };
    let statics = JointStatics3D {
        obbs: &scenario.floors,
        ..Default::default()
    };
    step_oriented_bodies_with_joints_3d(
        &mut bodies,
        &statics,
        &scenario.joints,
        scenario.gravity,
        DT,
        ITERATIONS,
    )
    .expect("benchmark step must succeed");
}

fn checkpoint_checksum(boxes: &[ObbBody3D]) -> u64 {
    let mut checksum = 0x9e37_79b9_7f4a_7c15_u64;
    for body in boxes {
        for value in body
            .center
            .into_iter()
            .chain(body.orientation)
            .chain(body.velocity)
            .chain(body.angular_velocity)
        {
            checksum = checksum.rotate_left(5) ^ value.to_bits();
        }
        checksum = checksum.rotate_left(5) ^ u64::from(body.sleeping);
    }
    checksum
}

fn percentile(sorted: &[f64], quantile: f64) -> f64 {
    let rank = (quantile * sorted.len() as f64).ceil() as usize;
    sorted[rank.saturating_sub(1).min(sorted.len() - 1)]
}

fn run_scenario(mut scenario: Scenario, sample_count: usize, warmup_count: usize) {
    let mut reference = scenario.boxes.clone();
    let mut stable = false;
    for _ in 0..32 {
        let previous = reference;
        let mut next = previous.clone();
        step(&scenario, &mut next);
        stable = next == previous && next.iter().all(|body| body.sleeping);
        reference = next;
        if stable {
            break;
        }
    }
    assert!(
        stable,
        "{} must reach a stable sleeping checkpoint outside measurement; awake indices: {:?}",
        scenario.name,
        reference
            .iter()
            .enumerate()
            .filter_map(|(index, body)| (!body.sleeping).then_some(index))
            .collect::<Vec<_>>()
    );
    // Measure every sample from the original fixed input, not from the
    // already-mutated result of the preceding sample.
    scenario.boxes.clone_from(&reference);

    let expected_checksum = checkpoint_checksum(&reference);
    let mut samples_ms = Vec::with_capacity(sample_count);
    for sample in 0..warmup_count + sample_count {
        let mut boxes = scenario.boxes.clone();
        let started = Instant::now();
        step(black_box(&scenario), black_box(&mut boxes));
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(
            boxes, reference,
            "{} changed its equivalent output",
            scenario.name
        );
        assert_eq!(checkpoint_checksum(&boxes), expected_checksum);
        black_box(&boxes);
        if sample >= warmup_count {
            samples_ms.push(elapsed_ms);
        }
    }

    let mut sorted = samples_ms.clone();
    sorted.sort_by(f64::total_cmp);
    let report = json!({
        "scenario": scenario.name,
        "bodies": scenario.boxes.len(),
        "joints": scenario.joints.len(),
        "gravity": scenario.gravity,
        "dt": DT,
        "iterations": ITERATIONS,
        "samples": sample_count,
        "warmups": warmup_count,
        "p50_ms": percentile(&sorted, 0.50),
        "p99_ms": percentile(&sorted, 0.99),
        "samples_ms": samples_ms,
        "sleeping": reference.iter().filter(|body| body.sleeping).count(),
        "checksum": format!("{expected_checksum:016x}"),
    });
    println!("{report}");
}

fn main() {
    let sample_count = std::env::args()
        .skip(1)
        .find(|argument| argument != "--bench")
        .map_or(41, |value| {
            value
                .parse::<usize>()
                .expect("sample count must be an integer")
        });
    assert!(
        (5..=1001).contains(&sample_count),
        "sample count must be 5..=1001"
    );
    let warmup_count = 3;

    run_scenario(many_small_islands(96), sample_count, warmup_count);
    run_scenario(one_large_island(96), sample_count, warmup_count);
    run_scenario(deep_support_chain(64), sample_count, warmup_count);
    run_scenario(mixed_rigid_spring(32), sample_count, warmup_count);
}
