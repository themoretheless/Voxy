use super::*;
use crate::math::{cross, dot, norm, scale, sub};

fn lcg(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 11) as f64) / ((1_u64 << 53) as f64)
}

fn random_in(state: &mut u64, low: f64, high: f64) -> f64 {
    low + (high - low) * lcg(state)
}

fn random_unit(state: &mut u64) -> [f64; 3] {
    loop {
        let vector = [
            random_in(state, -1.0, 1.0),
            random_in(state, -1.0, 1.0),
            random_in(state, -1.0, 1.0),
        ];
        let length = norm(vector);
        if length > 0.1 && length <= 1.0 {
            return scale(vector, 1.0 / length);
        }
    }
}

fn random_quat(state: &mut u64) -> [f64; 4] {
    let axis = random_unit(state);
    let angle = random_in(state, -std::f64::consts::PI, std::f64::consts::PI);
    quat_from_axis_angle(axis, angle).unwrap_or(quat_identity())
}

fn random_half_extents(state: &mut u64) -> [f64; 3] {
    [
        random_in(state, 0.15, 0.9),
        random_in(state, 0.15, 0.9),
        random_in(state, 0.15, 0.9),
    ]
}

fn random_obb(state: &mut u64) -> Obb3 {
    let center = [
        random_in(state, -1.2, 1.2),
        random_in(state, -1.0, 1.0),
        random_in(state, -1.0, 1.0),
    ];
    Obb3::new(center, random_half_extents(state), random_quat(state))
}

/// Projection radius of an OBB on a unit axis, computed independently from the
/// eight world-space vertices (not from the half-extent formula).
fn vertex_radius(obb: Obb3, axis: [f64; 3]) -> f64 {
    let vertices = obb.vertices();
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for vertex in vertices {
        let projection = dot(vertex, axis);
        low = low.min(projection);
        high = high.max(projection);
    }
    0.5 * (high - low)
}

/// Gap along an arbitrary unit axis from independent vertex projections.
fn axis_gap(a: Obb3, b: Obb3, axis: [f64; 3]) -> f64 {
    dot(sub(b.center, a.center), axis).abs() - vertex_radius(a, axis) - vertex_radius(b, axis)
}

/// Independent candidate axes: both boxes' face normals plus the non-degenerate
/// edge-edge cross products, built directly from `Obb3::axes`.
fn independent_axes(a: Obb3, b: Obb3) -> Vec<[f64; 3]> {
    let a_axes = a.axes();
    let b_axes = b.axes();
    let mut axes = vec![
        a_axes[0], a_axes[1], a_axes[2], b_axes[0], b_axes[1], b_axes[2],
    ];
    for a_axis in a_axes {
        for b_axis in b_axes {
            let raw = cross(a_axis, b_axis);
            let length = norm(raw);
            if length > 1e-9 {
                axes.push(scale(raw, 1.0 / length));
            }
        }
    }
    axes
}

fn transform_obb(obb: Obb3, rotation: [f64; 4], translation: [f64; 3]) -> Obb3 {
    let center = quat_rotate(rotation, obb.center);
    Obb3::new(
        [
            center[0] + translation[0],
            center[1] + translation[1],
            center[2] + translation[2],
        ],
        obb.half_extents,
        quat_mul(rotation, obb.rotation),
    )
}

fn transform_point(point: [f64; 3], rotation: [f64; 4], translation: [f64; 3]) -> [f64; 3] {
    let rotated = quat_rotate(rotation, point);
    [
        rotated[0] + translation[0],
        rotated[1] + translation[1],
        rotated[2] + translation[2],
    ]
}

#[test]
#[allow(clippy::too_many_lines)]
fn random_obb_gap_manifold_and_sphere_consistency() {
    let mut rng = 0x0bb3_5eed_u64;
    let mut checked_overlapping = 0usize;
    let mut checked_separated = 0usize;
    for _ in 0..300 {
        let a = random_obb(&mut rng);
        let b = random_obb(&mut rng);
        let gap = sat_gap_3d(a, b);
        assert!(gap.is_finite());
        let extent = a
            .half_extents
            .iter()
            .chain(b.half_extents.iter())
            .fold(0.0_f64, |best, value| best.max(*value));
        let tolerance = 1e-9 * extent.max(1.0);

        // Gap symmetry.
        assert!(
            (gap - sat_gap_3d(b, a)).abs() <= tolerance,
            "gap symmetry: {} vs {}",
            gap,
            sat_gap_3d(b, a)
        );

        // The 15 candidate axes reach the maximum support-function gap, and no
        // sampled direction exceeds it.
        let axes = independent_axes(a, b);
        let from_axes = axes
            .iter()
            .map(|&axis| axis_gap(a, b, axis))
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (gap - from_axes).abs() <= tolerance,
            "gap {gap} vs independent axis max {from_axes}"
        );
        let distance = obb_obb_distance_3d(a, b);
        let support_bound = if gap > 0.0 { distance } else { gap };
        for _ in 0..12 {
            let direction = random_unit(&mut rng);
            let sampled = axis_gap(a, b, direction);
            assert!(
                sampled <= support_bound + tolerance,
                "sampled gap {sampled} exceeded support bound {support_bound} (SAT gap {gap}, distance {distance})"
            );
        }

        // Euclidean box-box distance is zero when overlapping and at least the
        // SAT gap (a projection lower bound) when separated; it never exceeds
        // the closest vertex-to-box distance.
        assert!(
            (distance - obb_obb_distance_3d(b, a)).abs() <= 1e-9 * extent.max(1.0),
            "distance symmetry"
        );
        if gap > 1e-7 {
            checked_separated += 1;
            assert!(
                distance >= gap - 1e-7 * (1.0 + gap),
                "distance {distance} below SAT gap {gap}"
            );
            let mut vertex_upper = f64::INFINITY;
            for vertex in a.vertices() {
                vertex_upper = vertex_upper.min(point_obb_distance(vertex, b));
            }
            for vertex in b.vertices() {
                vertex_upper = vertex_upper.min(point_obb_distance(vertex, a));
            }
            assert!(
                distance <= vertex_upper + 1e-9 * extent.max(1.0),
                "distance {distance} above vertex upper bound {vertex_upper}"
            );
        } else if gap < -1e-7 {
            checked_overlapping += 1;
            assert_eq!(distance, 0.0, "overlapping distance");
        } else {
            assert!(distance <= 1e-6, "near-touch distance {distance}");
        }

        // Manifold invariants.
        if gap <= -1e-9 {
            let manifold = sat_manifold(a, b).expect("overlapping pair must have a manifold");
            assert_eq!(sat_manifold(a, b), Some(manifold), "manifold determinism");
            assert!(
                (1..=4).contains(&manifold.count),
                "manifold count {}",
                manifold.count
            );
            let normal_length = norm(manifold.normal);
            assert!(
                (normal_length - 1.0).abs() < 1e-9,
                "normal length {normal_length}"
            );
            let pair_tolerance = pair_tolerance_3d(a, b);
            let mut deepest = 0.0_f64;
            for point in manifold.points.iter().take(manifold.count) {
                assert!(point.position.iter().all(|value| value.is_finite()));
                assert!(point.penetration.is_finite());
                assert!(
                    point.penetration >= -pair_tolerance - 1e-12,
                    "penetration {} below tolerance {pair_tolerance}",
                    point.penetration
                );
                deepest = deepest.max(point.penetration);
                let to_a = point_obb_distance(point.position, a);
                let to_b = point_obb_distance(point.position, b);
                // Face contacts take the midpoint between the incident point
                // and the reference face plane, so one box contains the point
                // and the other can be off its surface by at most half the
                // penetration depth (edge clipping of a deep overlap).
                let outside = to_a.max(to_b);
                let inside = to_a.min(to_b);
                assert!(
                    inside <= 1e-6 * extent.max(1.0) + pair_tolerance
                        && outside
                            <= 0.5 * point.penetration.max(0.0)
                                + 1e-6 * extent.max(1.0)
                                + pair_tolerance,
                    "contact point outside boxes: to_a={to_a} to_b={to_b} gap={gap} man={manifold:?}"
                );
            }
            assert!(
                deepest <= -gap + tolerance,
                "deepest {deepest} exceeds SAT overlap {}",
                -gap
            );
            // The manifold normal is the SAT axis: its gap matches the SAT gap.
            assert!(
                (axis_gap(a, b, manifold.normal) - gap).abs() <= 1e-6 * extent.max(1.0) + tolerance,
                "manifold normal gap {} vs SAT gap {gap}",
                axis_gap(a, b, manifold.normal)
            );

            // Reversing the pair flips the normal and keeps the geometry.
            let reversed = sat_manifold(b, a).expect("reversed manifold");
            assert_eq!(reversed.count, manifold.count, "reversed count");
            for axis in 0..3 {
                assert!(
                    (reversed.normal[axis] + manifold.normal[axis]).abs() <= 1e-9,
                    "reversed normal"
                );
            }
            for point in reversed.points.iter().take(reversed.count) {
                let matched = manifold.points.iter().take(manifold.count).any(|other| {
                    norm(sub(other.position, point.position)) <= 1e-8 * extent.max(1.0)
                });
                assert!(matched, "reversed contact point missing: {point:?}");
            }

            // Rigid-transform equivariance of the manifold.
            let rotation = random_quat(&mut rng);
            let translation = [
                random_in(&mut rng, -2.0, 2.0),
                random_in(&mut rng, -2.0, 2.0),
                random_in(&mut rng, -2.0, 2.0),
            ];
            let moved_a = transform_obb(a, rotation, translation);
            let moved_b = transform_obb(b, rotation, translation);
            let moved_gap = sat_gap_3d(moved_a, moved_b);
            assert!(
                (moved_gap - gap).abs() <= tolerance,
                "moved gap {moved_gap} vs {gap}"
            );
            let moved = sat_manifold(moved_a, moved_b).expect("moved manifold");
            assert_eq!(moved.count, manifold.count, "moved count");
            assert!(
                norm(sub(moved.normal, quat_rotate(rotation, manifold.normal))) <= 1e-8,
                "moved normal"
            );
            for moved_point in moved.points.iter().take(moved.count) {
                let matched = manifold
                    .points
                    .iter()
                    .take(manifold.count)
                    .map(|original| transform_point(original.position, rotation, translation))
                    .any(|expected| {
                        norm(sub(moved_point.position, expected)) <= 1e-8 * extent.max(1.0)
                    });
                assert!(
                    matched,
                    "moved point {:?} has no transformed original",
                    moved_point.position
                );
            }
        } else if gap > pair_tolerance_3d(a, b) + 1e-12 {
            assert!(
                sat_manifold(a, b).is_none(),
                "separated pair has a manifold"
            );
        }

        // Sphere-OBB consistency with the point-distance definition.
        let obb = random_obb(&mut rng);
        let radius = random_in(&mut rng, 0.1, 0.5);
        let center = [
            random_in(&mut rng, -2.0, 2.0),
            random_in(&mut rng, -2.0, 2.0),
            random_in(&mut rng, -2.0, 2.0),
        ];
        let sphere_gap = sphere_obb_gap(center, radius, obb);
        let point_distance = point_obb_distance(center, obb);
        let obb_extent = obb
            .half_extents
            .iter()
            .fold(radius, |best, value| best.max(*value));
        if point_distance > 1e-9 {
            assert!(
                (sphere_gap - (point_distance - radius)).abs() <= 1e-9 * obb_extent.max(1.0),
                "sphere gap {sphere_gap} vs point distance {point_distance} - {radius}"
            );
        } else {
            assert!(
                sphere_gap <= -radius + 1e-9,
                "inside sphere gap {sphere_gap}"
            );
        }
        if sphere_gap <= -1e-9 {
            let sphere = sphere_obb_manifold(center, radius, obb).expect("sphere manifold");
            assert_eq!(sphere.count, 1);
            assert!((norm(sphere.normal) - 1.0).abs() < 1e-9);
            assert!(
                (sphere.points[0].penetration + sphere_gap).abs() <= 1e-8 * obb_extent.max(1.0),
                "sphere penetration {} vs gap {sphere_gap}",
                sphere.points[0].penetration
            );
            let surface_distance = point_obb_distance(sphere.points[0].position, obb);
            assert!(
                surface_distance <= 1e-8 * obb_extent.max(1.0),
                "sphere contact off surface: {surface_distance}"
            );
        } else if sphere_gap > sphere_obb_tolerance(radius, obb) + 1e-12 {
            assert!(sphere_obb_manifold(center, radius, obb).is_none());
        }
    }
    assert!(
        checked_overlapping > 30,
        "too few overlapping samples: {checked_overlapping}"
    );
    assert!(
        checked_separated > 30,
        "too few separated samples: {checked_separated}"
    );
}

fn posed(obb: Obb3, velocity: [f64; 3], omega: [f64; 3], time: f64) -> Obb3 {
    let center = [
        obb.center[0] + velocity[0] * time,
        obb.center[1] + velocity[1] * time,
        obb.center[2] + velocity[2] * time,
    ];
    let rotation = advance_orientation(obb.rotation, omega, time).unwrap_or(obb.rotation);
    Obb3::new(center, obb.half_extents, rotation)
}

fn brute_translation_entry(
    a: Obb3,
    a_velocity: [f64; 3],
    b: Obb3,
    b_velocity: [f64; 3],
    max_time: f64,
) -> Option<f64> {
    let gap_at = |time: f64| -> f64 {
        sat_gap_3d(
            posed(a, a_velocity, [0.0; 3], time),
            posed(b, b_velocity, [0.0; 3], time),
        )
    };
    let samples = 2048usize;
    let mut previous_time = 0.0_f64;
    for index in 1..=samples {
        let time = max_time * index as f64 / samples as f64;
        if gap_at(time) <= 0.0 {
            let mut low = previous_time;
            let mut high = time;
            for _ in 0..60 {
                let middle = 0.5 * (low + high);
                if gap_at(middle) <= 0.0 {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            return Some(0.5 * (low + high));
        }
        previous_time = time;
    }
    None
}

fn brute_rotating_entry(
    a: Obb3,
    a_velocity: [f64; 3],
    a_omega: [f64; 3],
    b: Obb3,
    b_velocity: [f64; 3],
    b_omega: [f64; 3],
    max_time: f64,
) -> Option<f64> {
    let gap_at = |time: f64| -> f64 {
        sat_gap_3d(
            posed(a, a_velocity, a_omega, time),
            posed(b, b_velocity, b_omega, time),
        )
    };
    let samples = 4096usize;
    let mut previous_time = 0.0_f64;
    for index in 1..=samples {
        let time = max_time * index as f64 / samples as f64;
        if gap_at(time) <= 0.0 {
            let mut low = previous_time;
            let mut high = time;
            for _ in 0..50 {
                let middle = 0.5 * (low + high);
                if gap_at(middle) <= 0.0 {
                    high = middle;
                } else {
                    low = middle;
                }
            }
            return Some(0.5 * (low + high));
        }
        previous_time = time;
    }
    None
}

#[test]
fn brute_force_swept_entry_matches_translation_sweeps() {
    let mut rng = 0x5eed_7001_u64;
    let mut hit_count = 0usize;
    for _ in 0..80 {
        let a = Obb3::new(
            [0.0; 3],
            random_half_extents(&mut rng),
            random_quat(&mut rng),
        );
        let b_half = random_half_extents(&mut rng);
        let direction = random_unit(&mut rng);
        let distance = random_in(&mut rng, 3.0, 5.0);
        let b_center = scale(direction, distance);
        let b = Obb3::new(b_center, b_half, random_quat(&mut rng));
        let speed = random_in(&mut rng, 20.0, 120.0);
        let a_velocity = scale(direction, 0.5 * speed);
        let b_velocity = scale(direction, -0.5 * speed);
        let max_time = 2.0 * distance / speed;
        let hit = swept_sat_entry_3d(a, a_velocity, b, b_velocity, max_time);
        let brute = brute_translation_entry(a, a_velocity, b, b_velocity, max_time)
            .expect("centres approach along their connecting line, so the boxes must collide");
        let (time, normal) = hit.expect("swept SAT must find the collision");
        assert!(time > 0.0 && time <= max_time);
        assert!(
            (time - brute).abs() <= 2e-6 + 1e-4 * brute,
            "swept time {time} vs brute {brute}"
        );
        hit_count += 1;
        assert!((norm(normal) - 1.0).abs() < 1e-9, "normal length");
        // At the reported entry the winning axis is tangent (gap zero), and
        // the boxes are not yet overlapping just before it.
        let entry_gap = axis_gap(
            posed(a, a_velocity, [0.0; 3], time),
            posed(b, b_velocity, [0.0; 3], time),
            normal,
        );
        assert!(
            entry_gap.abs() <= 1e-6 * distance,
            "entry gap along normal {entry_gap}"
        );
        let before = (time - 1e-4 * max_time).max(0.0);
        if before > 0.0 {
            let before_gap = sat_gap_3d(
                posed(a, a_velocity, [0.0; 3], before),
                posed(b, b_velocity, [0.0; 3], before),
            );
            assert!(
                before_gap > -1e-6,
                "already overlapping before entry: gap {before_gap} at {before}"
            );
        }
        // The conservative entry with zero angular velocity is identical.
        assert_eq!(
            swept_entry_3d(a, a_velocity, [0.0; 3], b, b_velocity, [0.0; 3], max_time),
            hit
        );
    }
    assert_eq!(hit_count, 80);
}

#[test]
fn conservative_rotating_entry_is_a_lower_bound() {
    let mut rng = 0x5eed_7002_u64;
    let mut stopped_early = 0usize;
    let mut exact = 0usize;
    for _ in 0..40 {
        let target = Obb3::new([0.0; 3], [0.9, 0.5, 0.6], random_quat(&mut rng));
        let direction = random_unit(&mut rng);
        let speed = random_in(&mut rng, 20.0, 100.0);
        let moving = Obb3::new(
            scale(direction, -4.0),
            random_half_extents(&mut rng),
            random_quat(&mut rng),
        );
        let velocity = scale(direction, speed);
        let omega = scale(random_unit(&mut rng), random_in(&mut rng, 1.0, 8.0));
        let max_time = 1.6 * 4.0 / speed + 0.02;
        let brute = brute_rotating_entry(
            moving, velocity, omega, target, [0.0; 3], [0.0; 3], max_time,
        )
        .expect("moving box passes through the target centre");
        let entry = swept_entry_3d(
            moving, velocity, omega, target, [0.0; 3], [0.0; 3], max_time,
        )
        .expect("conservative entry must report a hit when a hit exists");
        assert!(entry.0 > 0.0 && entry.0 <= max_time);
        assert!(
            entry.0 <= brute + 2e-6,
            "conservative entry {} exceeded brute-force contact {}",
            entry.0,
            brute
        );
        if entry.0 < brute - 1e-4 {
            stopped_early += 1;
        } else {
            exact += 1;
        }
        assert!((norm(entry.1) - 1.0).abs() < 1e-9);
    }
    // Conservative advancement is allowed to stop early, never late.
    assert_eq!(stopped_early + exact, 40);
    assert!(
        stopped_early > 0,
        "rotation should make the bound conservative"
    );
}

#[test]
#[allow(clippy::too_many_lines)]
fn sweep_obb_matches_brute_force_fraction() {
    let mut rng = 0x5eed_7003_u64;
    let mut hits = 0usize;
    let mut misses = 0usize;
    for _ in 0..40 {
        let target = Obb3::new(
            [0.0; 3],
            random_half_extents(&mut rng),
            random_quat(&mut rng),
        );
        let moving = Obb3::new(
            [
                random_in(&mut rng, -5.5, -4.5),
                random_in(&mut rng, -1.8, 1.8),
                random_in(&mut rng, -1.8, 1.8),
            ],
            random_half_extents(&mut rng),
            random_quat(&mut rng),
        );
        let displacement = [
            10.0,
            random_in(&mut rng, -0.8, 0.8),
            random_in(&mut rng, -0.8, 0.8),
        ];
        let tolerance = 1e-9;
        let gap_at = |fraction: f64| -> f64 {
            let center = [
                moving.center[0] + displacement[0] * fraction,
                moving.center[1] + displacement[1] * fraction,
                moving.center[2] + displacement[2] * fraction,
            ];
            sat_gap_3d(
                Obb3::new(center, moving.half_extents, moving.rotation),
                target,
            )
        };
        // Brute-force first fraction where the gap crosses the tolerance.
        let mut brute: Option<f64> = None;
        if gap_at(0.0) <= tolerance {
            brute = Some(0.0);
        } else {
            let samples = 2048usize;
            let mut previous = 0.0_f64;
            for index in 1..=samples {
                let fraction = index as f64 / samples as f64;
                if gap_at(fraction) <= tolerance {
                    let mut low = previous;
                    let mut high = fraction;
                    for _ in 0..60 {
                        let middle = 0.5 * (low + high);
                        if gap_at(middle) <= tolerance {
                            high = middle;
                        } else {
                            low = middle;
                        }
                    }
                    brute = Some(0.5 * (low + high));
                    break;
                }
                previous = fraction;
            }
        }
        let swept = sweep_obb_3d(moving, displacement, target, tolerance);
        match (swept, brute) {
            (Some((fraction, normal, point)), Some(expected)) => {
                hits += 1;
                assert!(
                    (fraction - expected).abs() <= 1e-6,
                    "sweep fraction {fraction} vs brute {expected}"
                );
                assert!((0.0..=1.0).contains(&fraction));
                assert!((norm(normal) - 1.0).abs() < 1e-9, "sweep normal");
                let impact_center = [
                    moving.center[0] + displacement[0] * fraction,
                    moving.center[1] + displacement[1] * fraction,
                    moving.center[2] + displacement[2] * fraction,
                ];
                let impact = Obb3::new(impact_center, moving.half_extents, moving.rotation);
                let expected_point = closest_point_on_obb(impact_center, target);
                assert!(
                    norm(sub(point, expected_point)) <= 1e-9,
                    "sweep point {point:?} vs closest {expected_point:?}"
                );
                let best = sat_best_axis(impact, target);
                assert!(
                    norm(sub(normal, scale(best.normal, -1.0))) <= 1e-9,
                    "sweep normal is not the outward target normal"
                );
                if fraction > 1e-9 {
                    assert!(gap_at(fraction) <= 1e-6, "impact gap {}", gap_at(fraction));
                    let before = (fraction - 1e-4).max(0.0);
                    assert!(
                        gap_at(before) > -1e-6 || before == 0.0,
                        "sweep crossed before reported fraction"
                    );
                }
            }
            (None, None) => {
                misses += 1;
                assert!(gap_at(1.0) > tolerance, "sweep missed a contact at the end");
            }
            (swept, brute) => {
                panic!("sweep {swept:?} disagrees with brute {brute:?}");
            }
        }
    }
    assert!(hits > 5 && misses > 5, "hits={hits} misses={misses}");
}

#[test]
fn random_rotating_boxes_never_tunnel_through_a_thin_wall() {
    let wall = StaticObb3D::new([2.0, 0.0, 0.0], [0.05, 2.0, 2.0], 0.0, 0.0).unwrap();
    let mut rng = 0x5eed_7004_u64;
    for _ in 0..24 {
        let speed = random_in(&mut rng, 80.0, 360.0);
        let rotation = random_quat(&mut rng);
        let omega = scale(random_unit(&mut rng), random_in(&mut rng, -18.0, 18.0));
        let half = [
            random_in(&mut rng, 0.3, 0.8),
            random_in(&mut rng, 0.15, 0.5),
            random_in(&mut rng, 0.15, 0.5),
        ];
        let mut body = [ObbBody3D::new_oriented(
            [
                random_in(&mut rng, -2.5, -1.8),
                random_in(&mut rng, -0.2, 0.2),
                random_in(&mut rng, -0.2, 0.2),
            ],
            half,
            rotation,
            1.0,
            0.0,
            0.0,
        )
        .unwrap()];
        body[0].velocity = [speed, 0.0, 0.0];
        body[0].angular_velocity = omega;
        step_oriented_bodies_3d_ccd(&mut body, &[wall], [0.0; 3], 1.0 / 60.0, 12).unwrap();
        assert!(
            body[0].center[0] < 2.0,
            "tunnelled thin wall: speed={speed} omega={omega:?} center={:?}",
            body[0].center
        );
        assert!(
            body[0].center.iter().all(|value| value.is_finite()),
            "non-finite motion"
        );
    }
}

#[test]
fn random_edge_separated_rotating_pairs_do_not_tunnel() {
    // Pairs whose only separating SAT axis is an edge-edge cross product. A
    // head-on launch along the separating normal gives the zero-spin baseline;
    // a tiny spin must reproduce it almost exactly (the round-17 bug let any
    // non-zero omega skip the sweep and tunnel the full 4.0 step), and larger
    // spins must still leave the box outside the static obstacle.
    let mut rng = 0x5eed_7005_u64;
    let mut checked = 0usize;
    let mut attempts = 0usize;
    let dt = 1.0 / 60.0;
    let speed = 240.0;
    let travel = speed * dt;
    while checked < 8 && attempts < 80_000 {
        attempts += 1;
        let a = Obb3::new(
            [0.0; 3],
            random_half_extents(&mut rng),
            random_quat(&mut rng),
        );
        let b = Obb3::new(
            [
                random_in(&mut rng, -1.2, 1.2),
                random_in(&mut rng, -1.2, 1.2),
                random_in(&mut rng, -1.2, 1.2),
            ],
            random_half_extents(&mut rng),
            random_quat(&mut rng),
        );
        let best = sat_best_axis(a, b);
        if !matches!(best.feature, SatFeature3::Edge(_, _)) {
            continue;
        }
        let gap = best.gap();
        let band = a
            .half_extents
            .iter()
            .chain(b.half_extents.iter())
            .copied()
            .fold(f64::INFINITY, f64::min);
        if band > 0.6 || gap <= 0.02 * band || gap > 2.0 * band {
            continue;
        }
        let normal = best.normal;
        let obstacle =
            StaticObb3D::new_oriented(b.center, b.half_extents, b.rotation, 0.0, 0.5).unwrap();
        let rotate = |omega: [f64; 3]| -> ObbBody3D {
            let mut body =
                [
                    ObbBody3D::new_oriented([0.0; 3], a.half_extents, a.rotation, 1.0, 0.0, 0.5)
                        .unwrap(),
                ];
            body[0].velocity = scale(normal, speed);
            body[0].angular_velocity = omega;
            step_oriented_bodies_3d_ccd(&mut body, &[obstacle], [0.0; 3], dt, 8).unwrap();
            body[0]
        };
        let baseline = rotate([0.0; 3]);
        let baseline_along = dot(baseline.center, normal);
        let baseline_gap = sat_gap_3d(
            Obb3::new(baseline.center, a.half_extents, baseline.orientation),
            b,
        );
        // Keep only head-on edge hits where the zero-spin body was actually
        // blocked; grazing launches can legitimately slide past the obstacle.
        if baseline_along > 0.6 * travel || baseline_gap < -2.5 * band - 0.5 {
            continue;
        }
        checked += 1;
        // Tiny spin: over one tick the orientation changes by < 1e-7 rad, so
        // the trajectory must match the zero-spin baseline.
        let tiny = rotate([0.0, 1e-6, 0.0]);
        assert!(
            norm(sub(tiny.center, baseline.center)) < 0.05,
            "tiny spin diverged from zero-spin baseline: gap={gap} band={band} baseline={:?} tiny={:?}",
            baseline.center,
            tiny.center
        );
        // Finite spins: still blocked, outside the obstacle, finite state.
        for omega in [[0.0, 0.1, 0.0], [1.0, 0.0, 0.0], [0.0, 2.0, 0.5]] {
            let end = rotate(omega);
            let along_normal = dot(end.center, normal);
            let end_gap = sat_gap_3d(Obb3::new(end.center, a.half_extents, end.orientation), b);
            assert!(
                along_normal < 0.65 * travel,
                "edge-separated pair tunnelled: gap={gap} band={band} omega={omega:?} along_n={along_normal} baseline_along={baseline_along}"
            );
            assert!(
                end_gap > -3.0 * band - 0.2,
                "edge-separated pair ended deep inside: gap={end_gap} band={band} omega={omega:?}"
            );
            assert!(end.center.iter().all(|value| value.is_finite()));
        }
    }
    assert_eq!(checked, 8, "attempts={attempts}");
}

#[test]
fn random_rotating_boxes_never_tunnel_through_oriented_thin_obstacles() {
    // Thin static slabs with random orientations and a random body orientation
    // and spin (not just face-on axis-aligned walls).
    let mut rng = 0x5eed_7006_u64;
    let dt = 1.0 / 60.0;
    for _ in 0..24 {
        let slab_rotation = random_quat(&mut rng);
        let normal = quat_rotate(slab_rotation, [1.0, 0.0, 0.0]);
        let slab =
            StaticObb3D::new_oriented([0.0; 3], [0.05, 1.5, 1.5], slab_rotation, 0.0, 0.0).unwrap();
        let slab_obb = slab.obb();
        let speed = random_in(&mut rng, 120.0, 300.0);
        let half = [
            random_in(&mut rng, 0.25, 0.7),
            random_in(&mut rng, 0.15, 0.4),
            random_in(&mut rng, 0.15, 0.4),
        ];
        let start_center = scale(normal, -1.5);
        let mut body =
            [
                ObbBody3D::new_oriented(start_center, half, random_quat(&mut rng), 1.0, 0.0, 0.0)
                    .unwrap(),
            ];
        body[0].velocity = scale(normal, speed);
        body[0].angular_velocity = scale(random_unit(&mut rng), random_in(&mut rng, -10.0, 10.0));
        step_oriented_bodies_3d_ccd(&mut body, &[slab], [0.0; 3], dt, 12).unwrap();
        let end = body[0];
        let along_normal = dot(end.center, normal);
        // Unblocked travel is speed*dt in [2, 5], i.e. along_n in [0.5, 3.5].
        assert!(
            along_normal < 0.1,
            "tunnelled oriented thin slab: speed={speed} half={half:?} along_n={along_normal} center={:?}",
            end.center
        );
        assert!(end.center.iter().all(|value| value.is_finite()));
        let end_gap = sat_gap_3d(Obb3::new(end.center, half, end.orientation), slab_obb);
        assert!(
            end_gap > -0.5,
            "ended deeply inside oriented slab: gap={end_gap}"
        );
    }
}
