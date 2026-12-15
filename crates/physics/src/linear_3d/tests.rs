use super::*;

fn ball(center: V, velocity: V) -> SphereBody3D {
    let mut s = SphereBody3D::new(center, 0.5, 1., 1., 0.).unwrap();
    s.velocity = velocity;
    s
}

fn wall(x: f64) -> StaticBox3D {
    StaticBox3D::new([x, 0., 0.], [0.5, 10., 10.], 1., 0.).unwrap()
}

#[test]
fn complete_remainder_and_rebuild_candidate_pairs_after_every_bounce() {
    for walls in [[wall(-2.), wall(2.)], [wall(2.), wall(-2.)]] {
        let mut spheres = [ball([0.; 3], [16., 0., 0.])];
        step(
            Bodies {
                spheres: &mut spheres,
                ..Bodies::default()
            },
            Statics {
                boxes: &walls,
                ..Statics::default()
            },
            [0.; 3],
            0.5,
            8,
        )
        .unwrap();
        assert_eq!(spheres[0], ball([0.; 3], [16., 0., 0.]));
    }
}

#[test]
fn too_many_impacts_leave_the_input_intact() {
    let mut spheres = [
        ball([0.; 3], [1000., 0., 0.]),
        ball([0., 3., 0.], [0., 1., 0.]),
    ];
    let initial = spheres;
    let outcome = step(
        Bodies {
            spheres: &mut spheres,
            ..Bodies::default()
        },
        Statics {
            boxes: &[wall(-2.), wall(2.)],
            ..Statics::default()
        },
        [0.; 3],
        1.,
        8,
    );
    assert_eq!(outcome, Err(Error::ImpactLimit));
    assert_eq!(spheres, initial);
}

#[test]
fn saturated_broad_phase_fails_before_any_writes() {
    let mut spheres = vec![ball([0.; 3], [1., 0., 0.]); 730];
    let initial = spheres.clone();
    let result = step(
        Bodies {
            spheres: &mut spheres,
            ..Bodies::default()
        },
        Statics::default(),
        [0., -9., 0.],
        0.1,
        4,
    );
    assert_eq!(result, Err(Error::ContactLimit));
    assert_eq!(spheres, initial);
}

#[test]
fn a_rigid_compound_cannot_collide_with_itself_or_lose_a_part_on_impact() {
    // The two boxes overlap. Their combined mass is 2. Only the front one touches.
    let mut boxes = [-3., -2.75].map(|x| {
        let mut b = Body3D::new([x, 0., 0.], [0.5; 3], 1., 1., 0.).unwrap();
        b.velocity[0] = 12.;
        b
    });
    let mut spheres = [ball([0.; 3], [0.; 3])];
    let group = Compound {
        parts: &[0, 1],
        offsets: &[[0.; 3], [0.25, 0., 0.]],
    };
    step(
        Bodies {
            boxes: &mut boxes,
            spheres: &mut spheres,
            compounds: &[group],
            ..Bodies::default()
        },
        Statics::default(),
        [0.; 3],
        0.25,
        8,
    )
    .unwrap();
    assert_eq!(boxes[0].velocity, [4., 0., 0.]);
    assert_eq!(boxes[1].velocity, boxes[0].velocity);
    assert!((boxes[1].center[0] - boxes[0].center[0] - 0.25).abs() < 1e-13);
    assert_eq!(spheres[0].velocity, [16., 0., 0.]);
    let original = boxes;
    let error = step(
        Bodies {
            boxes: &mut boxes,
            compounds: &[group, group],
            ..Bodies::default()
        },
        Statics::default(),
        [0.; 3],
        0.1,
        8,
    );
    assert_eq!(error, Err(Error::InvalidBody));
    assert_eq!(boxes, original);
}

#[test]
fn a_thin_triangle_hits_the_capsule_between_its_tips() {
    let tri = StaticTriangle3D::new([0., 1.45, -0.25], [0., 1.45, 0.25], [0., 1.55, 0.]).unwrap();
    let initial = [-3., 0., 0.];
    let mut capsule = CapsuleBody3D::new(initial, 0.25, 4., 1., 1., 0.).unwrap();
    capsule.velocity[0] = 600.;
    step(
        Bodies {
            capsules: std::slice::from_mut(&mut capsule),
            ..Bodies::default()
        },
        Statics {
            triangles: &[tri],
            ..Statics::default()
        },
        [0.; 3],
        1. / 60.,
        8,
    )
    .unwrap();
    assert!((capsule.center[0] + 7.5).abs() < 1e-10, "{capsule:?}");
    assert_eq!(capsule.velocity, [-600., 0., 0.]);
}

#[test]
fn a_diagonal_hit_moves_along_the_round_normal() {
    let mut spheres = [ball([-3., 0.8, 0.], [10., 0., 0.])];
    let obstacle = StaticBox3D::new([0.; 3], [0.5; 3], 1., 0.).unwrap();
    step(
        Bodies {
            spheres: &mut spheres,
            ..Bodies::default()
        },
        Statics {
            boxes: &[obstacle],
            ..Statics::default()
        },
        [0.; 3],
        0.5,
        8,
    )
    .unwrap();
    // First hit at (-0.9, 0.8) with normal (-0.8, 0.6). Reflect elastically.
    let after = spheres[0];
    assert!(
        norm(sub(after.velocity, [-2.8, 9.6, 0.])) < 1e-11,
        "{after:?}"
    );
    assert!(norm(sub(after.center, [-1.712, 3.584, 0.])) < 1e-11);
}

#[test]
fn independent_distance_oracle_checks_cast_across_face_edge_and_corner_transitions() {
    let mut seed = 43991u32;
    let mut sample = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (f64::from(seed) / f64::from(u32::MAX) - 0.5) * 4.
    };
    let mut count = 0;
    for half in [[0.; 3], [0., 1.3, 0.], [0.3, 0.6, 0.9]] {
        for _ in 0..1024 {
            let p = [-4., sample(), sample()];
            let v = [8., sample(), sample()];
            let distance_squared = |t: f64| -> f64 {
                (0..3)
                    .map(|i| ((p[i] + v[i] * t).abs() - half[i]).max(0.).powi(2))
                    .sum()
            };
            let (mut left, mut right) = (0., 1.);
            for _ in 0..85 {
                let a = left + (right - left) / 3.;
                let b = right - (right - left) / 3.;
                if distance_squared(a) < distance_squared(b) {
                    right = b;
                } else {
                    left = a;
                }
            }
            let inside = |t| distance_squared(t) <= 0.25;
            let hit = raycast_rounded_box(p, v, [0.; 3], half, 0.5, 1.);
            assert_eq!(hit.is_some(), inside(left), "{p:?} {v:?} {half:?}");
            if let Some((parameter, normal)) = hit {
                count += 1;
                right = left;
                left = 0.;
                for _ in 0..56 {
                    let mid = (left + right) * 0.5;
                    if inside(mid) {
                        right = mid;
                    } else {
                        left = mid;
                    }
                }
                assert!((parameter - right).abs() < 1e-11);
                assert!(dot(v, normal) < 0. && (norm(normal) - 1.).abs() < 1e-12);
            }
        }
    }
    assert!(count > 400);
}

#[test]
fn fixed_material_controls_the_rebound_and_friction_of_a_moving_body() {
    let mut sphere = ball([-2., 0., 0.], [10., 2., 0.]);
    sphere.friction = 1.;
    let fixed = StaticBox3D::new([0.; 3], [0.5, 10., 10.], 0., 0.).unwrap();
    step(
        Bodies {
            spheres: std::slice::from_mut(&mut sphere),
            ..Bodies::default()
        },
        Statics {
            boxes: &[fixed],
            ..Statics::default()
        },
        [0.; 3],
        0.2,
        8,
    )
    .unwrap();
    assert_eq!(sphere.velocity, [0., 2., 0.]);
    assert_eq!(sphere.center, [-1., 0.4, 0.]);
}

#[test]
fn moving_on_a_tiled_floor_does_not_hit_the_internal_seam() {
    let floor = [-1., 1.].map(|x| StaticBox3D::new([x, -0.5, 0.], [1., 0.5, 1.], 0., 0.).unwrap());
    let mut b = Body3D::new([-1., 0.5, 0.], [0.5; 3], 1., 0., 0.).unwrap();
    b.velocity = [4., 0., 0.];
    for _ in 0..4 {
        step(
            Bodies {
                boxes: std::slice::from_mut(&mut b),
                ..Bodies::default()
            },
            Statics {
                boxes: &floor,
                ..Statics::default()
            },
            [0., -9.81, 0.],
            0.125,
            8,
        )
        .unwrap();
    }
    assert_eq!(b.center, [1., 0.5, 0.]);
    assert_eq!(b.velocity, [4., 0., 0.]);
}

#[test]
fn a_small_radius_path_through_a_corner_does_not_tunnel() {
    // Start very close to the surface. The path is short in the normal
    // direction but covers several radii within this single step.
    for exponent in [-30, 0, 30] {
        let r = 2_f64.powi(exponent);
        let mut a = SphereBody3D::new([-2.1 * r, 0., 0.], r, 1., 1., 0.).unwrap();
        a.velocity[0] = 10. * r;
        let b = StaticSphere3D::new([0.; 3], r, 1., 0.).unwrap();
        step(
            Bodies {
                spheres: std::slice::from_mut(&mut a),
                ..Bodies::default()
            },
            Statics {
                spheres: &[b],
                ..Statics::default()
            },
            [0.; 3],
            1.,
            8,
        )
        .unwrap();
        assert!((a.center[0] / r + 11.9).abs() < 1e-11, "{a:?}");
    }
}

#[test]
fn fast_chain_of_touching_bodies_does_not_swap_order() {
    let mut spheres: Vec<_> = (0..12)
        .map(|i| SphereBody3D::new([f64::from(i), 0., 0.], 0.5, 1., 0., 0.).unwrap())
        .collect();
    spheres[0].velocity[0] = 3000.;
    step(
        Bodies {
            spheres: &mut spheres,
            ..Bodies::default()
        },
        Statics::default(),
        [0.; 3],
        1. / 60.,
        8,
    )
    .unwrap();
    for pair in spheres.windows(2) {
        assert!(
            pair[1].center[0] - pair[0].center[0] >= 1. - 1e-8,
            "{pair:?}"
        );
    }
    let momentum: f64 = spheres.iter().map(|s| s.velocity[0]).sum();
    assert!((momentum - 3000.).abs() < 1e-8);
}

#[test]
fn two_hundred_contacts_resolve_within_the_work_limit() {
    let mut spheres: Vec<_> = (0..200)
        .map(|i| SphereBody3D::new([f64::from(i), 0., 0.], 0.5, 1., 0., 0.).unwrap())
        .collect();
    spheres[0].velocity[0] = 30000.;
    let result = step(
        Bodies {
            spheres: &mut spheres,
            ..Bodies::default()
        },
        Statics::default(),
        [0.; 3],
        1. / 60.,
        8,
    );
    result.unwrap();
    assert!(
        spheres
            .windows(2)
            .all(|pair| pair[1].center[0] - pair[0].center[0] >= 1. - 1e-8)
    );
    let momentum: f64 = spheres.iter().map(|s| s.velocity[0]).sum();
    assert!((momentum - 30000.).abs() < 1e-7);
    assert!(spheres.iter().all(|b| (b.velocity[0] - 150.).abs() < 1e-8));
}

#[test]
fn slowly_sliding_on_a_shared_edge_keeps_tangential_motion_in_either_order() {
    let tiles = [-1., 1.].map(|x| StaticBox3D::new([x, -0.5, 0.], [1., 0.5, 1.], 0., 0.).unwrap());
    for floor in [tiles, [tiles[1], tiles[0]]] {
        let mut b = Body3D::new([-0.5, 0.5, 0.], [0.5; 3], 1., 0., 0.).unwrap();
        b.velocity = [0.1, 0., 0.];
        step(
            Bodies {
                boxes: std::slice::from_mut(&mut b),
                ..Bodies::default()
            },
            Statics {
                boxes: &floor,
                ..Statics::default()
            },
            [0., -9.81, 0.],
            1. / 60.,
            8,
        )
        .unwrap();
        assert_eq!(b.velocity, [0.1, 0., 0.]);
    }
}

#[test]
fn inconsistent_rebound_constraints_do_not_let_a_wedged_body_escape() {
    // Closed channel exactly one diameter wide, both walls perfectly elastic.
    // The requested leftward rebound violates the touching left constraint.
    let mut spheres = [ball([0.; 3], [10., 0., 0.])];
    let original = spheres;
    let result = step(
        Bodies {
            spheres: &mut spheres,
            ..Bodies::default()
        },
        Statics {
            boxes: &[wall(-1.), wall(1.)],
            ..Statics::default()
        },
        [0.; 3],
        1.,
        8,
    );
    assert_eq!(result, Err(Error::ImpactLimit), "{spheres:?}");
    assert_eq!(spheres, original);
}

#[test]
fn a_mixed_stack_accepts_a_horizontal_impulse_and_rests() {
    let mut boxes = (0..5)
        .map(|i| {
            Body3D::new(
                [0., 0.5 + f64::from(i), 0.],
                [0.5; 3],
                1. + 0.1 * f64::from(i),
                0.,
                0.6,
            )
            .unwrap()
        })
        .collect::<Vec<_>>();
    boxes[4].velocity[0] = 0.1;
    let mut ball = SphereBody3D::new([0., 5.5, 0.], 0.5, 0.25, 0., 0.4).unwrap();
    let base = StaticBox3D::new([0., -0.5, 0.], [16., 0.5, 16.], 0., 0.6).unwrap();
    for i in 0..120 {
        step(
            Bodies {
                boxes: &mut boxes,
                spheres: std::slice::from_mut(&mut ball),
                ..Bodies::default()
            },
            Statics {
                boxes: &[base],
                ..Statics::default()
            },
            [0., -9.81, 0.],
            1. / 60.,
            8,
        )
        .unwrap_or_else(|e| panic!("tick {i}: {e:?}"));
    }
    for (i, b) in boxes.iter().enumerate() {
        assert!(
            b.sleeping && (b.center[1] - 0.5 - i as f64).abs() < 1e-8,
            "{b:?}"
        );
    }
    assert!(
        ball.sleeping && (ball.center[1] - 5.5).abs() < 1e-8,
        "{ball:?}"
    );
}
