//! Integration regression for the round-17 verifier finding: rotating CCD must
//! not tunnel when the only separating SAT axis is an edge-edge cross axis.
use physics::oriented_3d::*;

fn edge_separated_pair() -> ([f64; 3], [f64; 3], [f64; 4], [f64; 4], [f64; 3], [f64; 3]) {
    let ha = [
        0.754_267_663_777_589_6,
        0.736_762_342_571_474_3,
        0.233_156_119_646_550_95,
    ];
    let hb = [
        0.711_235_579_817_663_5,
        0.937_299_975_930_325_3,
        0.736_084_973_737_310_2,
    ];
    let qa = [
        0.121_991_754_532_579_11,
        -0.223_852_683_562_092_5,
        -0.709_191_566_462_753_2,
        0.657_309_143_361_188_1,
    ];
    let qb = [
        0.551_927_708_654_382_9,
        -0.245_935_158_575_047_14,
        0.183_253_340_815_996_17,
        -0.775_441_754_921_648_1,
    ];
    let normal = [
        -0.135_562_226_913_324_17,
        0.938_011_661_535_027_7,
        0.318_993_738_901_874_16,
    ];
    let radius = 1.795_606_460_806_687_7_f64;
    let gap = 0.233_156_119_646_550_95_f64 * 1.3;
    let delta = normal.map(|value| value * (radius + gap));
    (ha, hb, qa, qb, normal, delta)
}

#[test]
fn edge_separated_rotating_box_does_not_tunnel_through_static_obb() {
    let (ha, hb, qa, qb, normal, delta) = edge_separated_pair();
    let obb_a = Obb3::new([0.0; 3], ha, qa);
    let obb_b = Obb3::new(delta, hb, qb);
    let gap = sat_gap_3d(obb_a, obb_b);
    let band = ha
        .iter()
        .chain(hb.iter())
        .copied()
        .fold(f64::INFINITY, f64::min);
    assert!((gap - 0.303_102_955_540_516_2).abs() < 1e-9, "gap={gap}");
    assert!(gap > band, "repro requires gap > band: {gap} vs {band}");
    // All six face-axis gaps are non-positive: only an edge-edge axis separates.
    for axis in obb_a.axes().into_iter().chain(obb_b.axes()) {
        let offset = delta[0] * axis[0] + delta[1] * axis[1] + delta[2] * axis[2];
        let radius = |obb: Obb3| {
            obb.half_extents
                .iter()
                .zip(obb.axes())
                .map(|(half, local)| {
                    half * (axis[0] * local[0] + axis[1] * local[1] + axis[2] * local[2]).abs()
                })
                .sum::<f64>()
        };
        assert!(
            offset.abs() - (radius(obb_a) + radius(obb_b)) <= 0.0,
            "expected edge-only separation"
        );
    }

    let dt = 1.0 / 60.0;
    let speed = 300.0;
    for omega in [
        [0.0, 0.0, 0.0],
        [0.0, 1e-6, 0.0],
        [0.0, 0.1, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 2.0, 0.0],
        [0.0, 5.0, 0.0],
    ] {
        let mut body = [ObbBody3D::new_oriented([0.0; 3], ha, qa, 1.0, 0.0, 0.5).unwrap()];
        body[0].velocity = normal.map(|value| value * speed);
        body[0].angular_velocity = omega;
        let obstacle = StaticObb3D::new_oriented(delta, hb, qb, 0.0, 0.5).unwrap();
        step_oriented_bodies_3d_ccd(&mut body, &[obstacle], [0.0; 3], dt, 8).unwrap();
        let end = body[0];
        let travelled = norm3(end.center);
        let along_normal =
            end.center[0] * normal[0] + end.center[1] * normal[1] + end.center[2] * normal[2];
        let end_gap = sat_gap_3d(Obb3::new(end.center, ha, end.orientation), obb_b);
        // Without CCD the body would travel speed*dt = 5.0 along the normal and
        // end up on the far side of the static box.
        assert!(
            along_normal < 1.0,
            "omega={omega:?} tunnelled: travelled={travelled} along_n={along_normal} end_gap={end_gap}"
        );
        assert!(
            end_gap > -0.3,
            "omega={omega:?} ended deeply inside the static box: gap={end_gap}"
        );
    }
}

fn norm3(vector: [f64; 3]) -> f64 {
    (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt()
}

#[test]
fn near_band_vertex_separated_boxes_with_inflated_aabb_do_not_tunnel() {
    // Cubes half 0.5: SAT gap 0.4 <= near-contact band 0.5, but the enclosing
    // AABBs are separated by ~0.507 (vertex-vertex separation inflates the
    // world-axis projections). The broad phase margin must still include it.
    let ha = [0.5; 3];
    let hb = [0.5; 3];
    let qa = [
        0.460_973_443_498_966_63,
        0.335_620_067_856_805_65,
        0.057_783_998_446_630_42,
        0.819_465_474_540_58,
    ];
    let qb = [
        -0.234_063_889_385_028_84,
        0.217_326_236_462_551_25,
        0.576_202_947_309_723_9,
        0.752_312_146_746_657_1,
    ];
    let delta = [
        -0.122_038_517_398_994_49,
        2.148_448_653_010_346,
        0.083_315_734_523_244_69,
    ];
    let normal = [
        -0.056_669_210_772_724_44,
        0.997_643_138_794_984_6,
        0.038_688_088_162_737_78,
    ];
    let obb_a = Obb3::new([0.0; 3], ha, qa);
    let obb_b = Obb3::new(delta, hb, qb);
    let gap = sat_gap_3d(obb_a, obb_b);
    let band = 0.5;
    assert!(gap > 0.0 && gap <= band, "gap={gap}");
    let aabb_gap = {
        let a = obb_a.aabb();
        let b = obb_b.aabb();
        (0..3)
            .map(|axis| {
                (b.center[axis] - a.center[axis]).abs()
                    - a.half_extents[axis]
                    - b.half_extents[axis]
            })
            .fold(f64::NEG_INFINITY, f64::max)
    };
    assert!(
        aabb_gap > band,
        "aabb gap {aabb_gap} should exceed band {band}"
    );

    let dt = 1.0 / 60.0;
    let speed = 300.0;
    for omega in [
        [0.0, 0.0, 0.0],
        [0.0, 1e-6, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 5.0],
    ] {
        let mut body = [ObbBody3D::new_oriented([0.0; 3], ha, qa, 1.0, 0.0, 0.5).unwrap()];
        body[0].velocity = normal.map(|value| value * speed);
        body[0].angular_velocity = omega;
        let obstacle = StaticObb3D::new_oriented(delta, hb, qb, 0.0, 0.5).unwrap();
        step_oriented_bodies_3d_ccd(&mut body, &[obstacle], [0.0; 3], dt, 8).unwrap();
        let end = body[0];
        let along_normal =
            end.center[0] * normal[0] + end.center[1] * normal[1] + end.center[2] * normal[2];
        assert!(
            along_normal < 1.0,
            "omega={omega:?} tunnelled near-band pair: along_n={along_normal} center={:?}",
            end.center
        );
    }
}
