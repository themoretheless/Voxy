use super::*;

// A 0.5 m cube reaches a second support while sliding on the bank, after the
// shorter reference playthrough has ended. Keep the authored mass and layers.
#[test]
fn river_cube_reaches_wall_while_supported_on_floor() {
    for cleared in [false, true] {
        run(cleared);
    }
}

fn scene_and_runtime(cleared: bool) -> (SceneGraph, SceneLiquidRuntime) {
    let mut scene = SceneGraph::new(16);
    for (i, (p, half)) in [
        ([0., -0.25, 3.5], [6., 0.25, 4.5]),
        ([-2.1, 1.05, 2.25], [0.25; 3]),
        ([2.95, 1.275, 0.], [0.12, 1.275, 6.68]),
        ([-2.5, 0.5, 0.5], [0.5; 3]),
        ([-1.5, 0.5, 0.5], [0.5; 3]),
        ([-0.5, 0.5, 0.5], [0.5; 3]),
        ([0.5, 0.5, 0.5], [0.5; 3]),
        ([1.5, 0.5, 0.5], [0.5; 3]),
        ([2.5, 0.5, 0.5], [0.5; 3]),
    ]
    .into_iter()
    .enumerate()
    {
        if cleared && p[0] == -0.5 {
            continue;
        }
        let node = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::from_array(p),
                    ..Default::default()
                },
            )
            .unwrap();
        scene
            .insert_component(node, crate::BoxCollider { half_extents: half })
            .unwrap();
        if i == 0 {
            scene
                .insert_component(
                    node,
                    crate::CollisionLayers {
                        membership: 1,
                        mask: 3,
                    },
                )
                .unwrap();
        }
        if i == 1 {
            scene
                .insert_component(
                    node,
                    crate::CollisionLayers {
                        membership: 2,
                        mask: 1,
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    node,
                    crate::LiquidBody {
                        mass_kg: 4.,
                        initial_velocity_m_s: [0.2, 0.32, -0.25],
                    },
                )
                .unwrap();
            scene
                .insert_component(
                    node,
                    crate::LiquidMassDistribution {
                        parts: vec![crate::LiquidMassPart {
                            mass_kg: 4.,
                            center_m: [0.; 3],
                            half_edges_m: [[0.25, 0., 0.], [0., 0.25, 0.], [0., 0., 0.25]],
                        }],
                    },
                )
                .unwrap();
        }
    }
    let runtime = SceneLiquidRuntime::new(
        &scene,
        vec![("unused".into(), Material::WATER)],
        Config::default(),
        128,
    )
    .unwrap();
    (scene, runtime)
}

fn run(cleared: bool) {
    let (mut scene, mut runtime) = scene_and_runtime(cleared);
    let paths = crate::PlatformMotion::default();
    for step in 0..2200 {
        let previous = runtime.body_rigid_states().next().unwrap().1;
        runtime
            .tick_with_platform_motion(&scene, 1.0 / 60.0, &paths)
            .unwrap_or_else(|error| panic!("at step {step} with {previous:?}: {error}"));
        runtime.publish_body_pose(&mut scene).unwrap();
        let body = runtime.body_state().unwrap().1;
        assert!(body.position[1] >= 0.25 - 1e-8);
        assert!(body.position[2] >= 1.25 - 1e-8);
        if step == 511 {
            assert!((body.velocity[0] - 0.2).abs() < 1e-9);
            assert!(body.velocity[2] >= -1e-9);
        }
        if step > 240 {
            assert_eq!(
                runtime
                    .body_rigid_states()
                    .next()
                    .unwrap()
                    .1
                    .spin
                    .unwrap()
                    .angular_momentum,
                [0.; 3]
            );
        }
        if (240..1403).contains(&step) {
            assert_eq!(body.velocity, [0.2, 0., 0.]);
        }
    }
    let body = runtime.body_state().unwrap().1;
    assert_eq!(body.velocity, [0.; 3]);
    assert!((body.position[0] - (f64::from(2.95_f32) - f64::from(0.12_f32) - 0.25)).abs() < 1e-10);
    assert!((body.position[2] - 1.25).abs() < 1e-10);
}

// This prior release state contains real nonzero angular momentum. Do not
// repair it by snapping the orientation or by handing it to the linear path.
#[test]
fn restored_spin_crosses_support_seams_and_stops_at_the_rail() {
    let (mut scene, mut runtime) = scene_and_runtime(false);
    let body = &mut runtime.body[0].state;
    body.motion.position = [-1.286666571299218, 0.25000000000005745, 1.2500000000000608];
    body.motion.velocity = [
        0.19999999999999762,
        -7.118535896736665e-16,
        2.0043040796413885e-15,
    ];
    let spin = body.spin.as_mut().unwrap();
    spin.orientation = [
        2.7664040042347606e-15,
        4.475351437586466e-15,
        2.9611328392191448e-15,
        1.,
    ];
    spin.angular_momentum = [
        -1.3294489047385868e-15,
        -4.671849779746239e-18,
        3.305607031945216e-16,
    ];
    runtime.publish_body_pose(&mut scene).unwrap();
    let paths = crate::PlatformMotion::default();
    let limit = f64::from(2.95_f32) - f64::from(0.12_f32) - 0.25;
    for step in 244..1440 {
        runtime
            .tick_with_platform_motion(&scene, 1. / 60., &paths)
            .unwrap_or_else(|e| panic!("legacy tick {step}: {e}"));
        runtime.publish_body_pose(&mut scene).unwrap();
        let state = runtime.body_rigid_states().next().unwrap().1;
        let expected = (f64::from(-2.1_f32) + f64::from(step + 1) * 0.2 / 60.).min(limit);
        let [x, y, z] = state.motion.position;
        assert!(
            (x - expected).abs() < 1e-9 && (y - 0.25).abs() < 1e-10 && (z - 1.25).abs() < 1e-10
        );
        let vx = if step < 1403 { 0.2 } else { 0. };
        assert!((state.motion.velocity[0] - vx).abs() < 1e-9);
        if step < 260 {
            let spin = state.spin.unwrap();
            assert_ne!(spin.angular_momentum, [0.; 3]);
            assert_ne!(spin.orientation, [0., 0., 0., 1.]);
        }
    }
}
