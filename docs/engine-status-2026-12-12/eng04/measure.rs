//! Public runtime replay of the six editor `check_scene_platform_liquid` cases.
//! The loaded control moves the spinning body out of reach and adds a point force.
//! A trace holds the exact persisted liquid state and every scene pose at every tick.
use voxy_gameplay::*;
use voxy_scene::{NodeId, SceneGraph, Transform};
struct Fixture {
    scene: SceneGraph,
    instances: Vec<NodeId>,
}

fn scenario(case: &str, trace: &mut Vec<u8>) -> Result<(), Box<dyn std::error::Error>> {
    let mut editor = Fixture {
        scene: SceneGraph::new(64),
        instances: vec![],
    };
    let pinned = case == "pinned";
    let rotating = case == "spin" || case == "loaded";
    let packed = case == "packed";
    let relay = case == "relay" || packed || rotating;
    let mixed = case == "parallel" || relay;
    let nozzles = if pinned {
        vec![[-0.04, -0.04], [-0.04, 0.04], [0.04, -0.04], [0.04, 0.04]]
    } else {
        vec![[0., 0.]]
    };
    for _ in 0..1 + nozzles.len() + usize::from(pinned || relay) + usize::from(mixed) {
        editor
            .instances
            .push(editor.scene.spawn(None, Transform::default())?);
    }
    let platform = editor.instances[0];
    editor.scene.set_local(platform, Transform::default())?;
    editor.scene.insert_component(
        platform,
        BoxCollider {
            half_extents: [0.0625, 0.5, 0.5],
        },
    )?;
    editor.scene.insert_component(
        platform,
        voxy_gameplay::KinematicBody {
            velocity_m_s: [if pinned { 30. } else { 15. }, 0., 0.],
        },
    )?;
    if relay {
        editor.scene.insert_component(
            platform,
            voxy_gameplay::CollisionLayers {
                membership: 2,
                mask: 1 | 4,
            },
        )?;
    }
    let dt = 1. / 60.;
    let volume = if pinned { 0.004 } else { 0.001 };
    for (index, &[y, z]) in nozzles.iter().enumerate() {
        let source = editor.instances[1 + index];
        editor.scene.set_local(
            source,
            Transform {
                translation: glam::Vec3::new(0.25, y, z),
                ..Default::default()
            },
        )?;
        editor.scene.insert_component(
            source,
            voxy_gameplay::LiquidSource {
                pulses: vec![voxy_gameplay::LiquidPulse {
                    start_s: 0.,
                    duration_s: dt,
                    volume_m3: volume,
                    speed_m_s: 0.,
                }],
                density_kg_m3: 1000.,
                particle_volume_m3: volume,
                nozzle_radius_m: 0.,
                direction: [1., 0., 0.],
                material_asset: "water".into(),
            },
        )?;
    }
    if pinned || relay {
        let wall = editor.instances[1 + nozzles.len()];
        editor.scene.set_local(
            wall,
            Transform {
                translation: glam::Vec3::X * if relay { 0.3125 } else { 0.5 },
                ..Default::default()
            },
        )?;
        editor.scene.insert_component(
            wall,
            BoxCollider {
                half_extents: [0.0625, 0.5, 0.5],
            },
        )?;
        if relay {
            editor.scene.insert_component(
                wall,
                voxy_gameplay::CollisionLayers {
                    membership: 4,
                    mask: 2,
                },
            )?;
        }
    }
    if mixed {
        let body = *editor.instances.last().unwrap();
        editor.scene.set_local(
            body,
            Transform {
                translation: if relay {
                    glam::Vec3::new(
                        if packed {
                            0.34375
                        } else if case == "loaded" {
                            2.0
                        } else {
                            0.40625
                        },
                        0.,
                        // The particle collides as a 0.025 m box: the body centre must lie
                        // beyond its face for the impact to carry a torque.
                        if rotating { 0.05 } else { 0. },
                    )
                } else {
                    glam::Vec3::new(0.25, 0., 0.25)
                },
                ..Default::default()
            },
        )?;
        editor.scene.insert_component(
            body,
            BoxCollider {
                half_extents: [0.0625; 3],
            },
        )?;
        editor.scene.insert_component(
            body,
            voxy_gameplay::LiquidBody {
                mass_kg: 2.,
                initial_velocity_m_s: [0.; 3],
            },
        )?;
    }
    if rotating {
        editor.scene.insert_component(
            *editor.instances.last().unwrap(),
            voxy_gameplay::LiquidMassDistribution {
                parts: vec![voxy_gameplay::LiquidMassPart {
                    mass_kg: 2.,
                    center_m: [0.; 3],
                    half_edges_m: [[0.0625, 0., 0.], [0., 0.0625, 0.], [0., 0., 0.0625]],
                }],
            },
        )?;
    }
    if relay {
        editor.scene.insert_component(
            *editor.instances.last().unwrap(),
            voxy_gameplay::CollisionLayers {
                membership: 8,
                mask: 1,
            },
        )?;
    }

    if case == "loaded" {
        editor.scene.insert_component(
            *editor.instances.last().unwrap(),
            RigidPointLoads {
                points: vec![RigidPointForce {
                    root_point_m: [0., 0.01, 0.],
                    world_force_n: [0., -1., 0.],
                    world_force_rate_n_s: [0., -0.2, 0.],
                }],
            },
        )?;
    }
    let mut r = SceneLiquidRuntime::new(
        &editor.scene,
        vec![("water".into(), physics::liquid::Material::WATER)],
        Default::default(),
        128,
    )?;
    for tick in 1..=4 {
        let mut motion = step_kinematic_bodies_with_dynamics(
            &mut editor.scene,
            None,
            dt,
            r.couples_kinematic_boundaries(),
        )?;
        r.resolve_platform_tick(&mut editor.scene, None, dt, &mut motion)?;
        r.publish_body_pose(&mut editor.scene)?;
        if rotating && case == "spin" {
            let body = r.body_rigid_states().next().unwrap().1;
            assert!(r.liquid().particles()[0].velocity[0] > 0.);
            if tick == 1 {
                assert_eq!(body.motion.velocity[0], 0.);
                assert_eq!(body.spin.unwrap().angular_momentum, [0.; 3]);
            } else {
                assert!(
                    body.motion.velocity[0] > 0. && body.spin.unwrap().angular_momentum[1] < -1e-5
                );
            }
        }
        let saved = r
            .checkpoint(&editor.scene, |id| {
                editor
                    .instances
                    .iter()
                    .position(|v| *v == id)
                    .map(|i| voxy_scene::ObjectId(i.to_string()))
            })?
            .to_bytes(1 << 20)?;
        trace.extend_from_slice(&saved);
        for &id in &editor.instances {
            for f in editor.scene.precise_world_matrix(id)?.to_cols_array() {
                trace.extend_from_slice(&f.to_le_bytes());
            }
            let local = editor.scene.local(id)?;
            for f in local
                .translation
                .to_array()
                .into_iter()
                .chain(local.rotation.to_array())
                .chain(local.scale.to_array())
            {
                trace.extend_from_slice(&f.to_le_bytes());
            }
        }
    }
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let case = std::env::args().nth(1).unwrap();
    let mut trace = Vec::new();
    for _ in 0..std::env::args().nth(2).unwrap().parse()? {
        trace.clear();
        if case == "control" {
            for c in [
                "particle", "pinned", "parallel", "relay", "packed", "loaded",
            ] {
                scenario(c, &mut trace)?;
            }
        } else {
            scenario(&case, &mut trace)?;
        }
        std::hint::black_box(&trace);
    }
    std::io::Write::write_all(&mut std::io::stdout(), &trace)?;
    Ok(())
}
