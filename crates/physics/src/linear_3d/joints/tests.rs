use super::*;

fn body(x: f64, v: f64) -> SphereBody3D {
    let mut b = SphereBody3D::new([x, 0., 0.], 0.5, 1., 1., 0.).unwrap();
    b.velocity[0] = v;
    b
}

fn rigid(i: usize, j: usize, dx: f64) -> Link {
    Link {
        source: Handle::Sphere(i),
        target: Target::Body(Handle::Sphere(j)),
        offset: [dx, 0., 0.],
        spring: None,
    }
}
fn pin(i: usize, x: f64, v: f64) -> Link {
    Link {
        source: Handle::Sphere(i),
        target: Target::Support {
            center: [x, 0., 0.],
            velocity: [v, 0., 0.],
        },
        offset: [0.; 3],
        spring: None,
    }
}
fn advance(
    bodies: &mut [SphereBody3D],
    links: &[Link],
    walls: &[StaticBox3D],
) -> Result<(), Error> {
    step_with_links(
        Bodies {
            spheres: bodies,
            ..Bodies::default()
        },
        Statics {
            boxes: walls,
            ..Statics::default()
        },
        [0.; 3],
        0.5,
        8,
        links,
    )
}

fn wall() -> StaticBox3D {
    StaticBox3D::new([0.; 3], [0.5, 5., 5.], 0., 0.).unwrap()
}

#[test]
fn every_member_receives_the_impulse_and_total_momentum_is_conserved() {
    for reverse in [false, true] {
        // 32 bodies sharing a velocity of 2 hit a stationary mass of 32.
        let mut balls: Vec<_> = (0..32).map(|i| body(2. * f64::from(i), 2.)).collect();
        balls.push(body(63.5, 0.));
        balls[32].mass = 32.;
        let mut links: Vec<_> = (0..31).map(|i| rigid(i, i + 1, -2.)).collect();
        if reverse {
            links.reverse();
        }
        advance(&mut balls, &links, &[]).unwrap();
        for (index, b) in balls[..32].iter().enumerate() {
            assert_eq!(b.center[0], 2. * index as f64 + 0.5);
            assert_eq!(b.velocity, [0.; 3]);
        }
        assert_eq!(balls[32].center[0], 64.);
        assert_eq!(balls[32].velocity, [2., 0., 0.]);
    }
}

#[test]
fn blocked_initial_alignment_is_transactional() {
    let mut bodies = [body(-5., 1.), body(3., 1.)];
    let before = bodies;
    let err = advance(&mut bodies, &[rigid(0, 1, -0.5)], &[wall()]);
    assert_eq!(err, Err(Error::BlockedLink));
    assert_eq!(bodies, before);
}

#[test]
fn pinned_motion_transfers_velocity_and_release_is_not_a_teleport_impulse() {
    let mut bodies = [body(-4., 0.), body(0., 0.)];
    advance(&mut bodies, &[pin(0, -0.5, 2.)], &[]).unwrap();
    assert_eq!(bodies[0], body(-0.5, 2.));
    // Impact after traversing 3 m at 7 m/s. Keep the same binary
    // subtraction of the event time as in the integrator.
    assert_eq!(bodies[1], body(14. * (0.5 - 3. / 7.), 14.));
    advance(&mut bodies, &[], &[]).unwrap();
    assert_eq!(bodies[0], body(0.5, 2.));
}

#[test]
fn exact_arrival_is_allowed_but_further_travel_is_obstructed() {
    let mut bodies = [body(-4., 0.)];
    advance(&mut bodies, &[pin(0, -1., 0.)], &[wall()]).unwrap();
    assert_eq!(bodies[0], body(-1., 0.));
    for end in [-0.9, 3.] {
        assert_eq!(
            advance(&mut bodies, &[pin(0, end, 0.)], &[wall()]),
            Err(Error::BlockedLink)
        );
        assert_eq!(bodies[0], body(-1., 0.));
    }
}

#[test]
fn opposing_prescribed_paths_cannot_pass_through_each_other() {
    let mut bodies = [body(-4., 0.), body(4., 0.)];
    let before = bodies;
    assert_eq!(
        advance(&mut bodies, &[pin(0, 4., 0.), pin(1, -4., 0.)], &[]),
        Err(Error::BlockedLink)
    );
    assert_eq!(bodies, before);
}

#[test]
fn consistent_cycle_is_admissible_but_conflicting_or_invalid_links_roll_back() {
    let mut bodies = [body(-2., 0.), body(0., 0.), body(2., 0.)];
    let links = [rigid(0, 1, -2.), rigid(1, 2, -2.), rigid(2, 0, 4.)];
    advance(&mut bodies, &links, &[]).unwrap();
    let before = bodies;
    for invalid in [
        rigid(2, 0, 3.9),
        rigid(1, 1, 0.),
        rigid(0, usize::MAX, 0.),
        pin(0, 0., f64::NAN),
        Link {
            spring: Some(Spring {
                stiffness: 0.,
                damping: 2.,
                rest_length: 1.,
            }),
            ..links[0]
        },
    ] {
        assert_eq!(
            advance(&mut bodies, &[links[0], links[1], invalid], &[]),
            Err(Error::InvalidLink)
        );
        assert_eq!(bodies, before);
    }
    assert_eq!(
        advance(&mut bodies, &vec![links[0]; 257], &[]),
        Err(Error::InvalidStep)
    );
    assert_eq!(bodies, before);
}

#[test]
fn spring_acts_on_the_full_weld_with_its_combined_mass() {
    let mut bodies = [body(-4., 0.), body(-2., 0.), body(2., 0.)];
    let spring = Link {
        spring: Some(Spring {
            stiffness: 6.,
            damping: 1.,
            rest_length: 2.,
        }),
        ..rigid(1, 2, 0.)
    };
    advance(&mut bodies, &[spring, rigid(0, 1, -2.)], &[]).unwrap();
    let impulse = 0.5 * 6. * 2. / (1. + 0.5 * 1.5 * (1. + 0.5 * 6.));
    assert_eq!(bodies[0], body(-4. + impulse * 0.25, impulse * 0.5));
    assert_eq!(bodies[1], body(-2. + impulse * 0.25, impulse * 0.5));
    assert_eq!(bodies[2], body(2. - impulse * 0.5, -impulse));
}

#[test]
fn rigid_link_locks_sphere_rotation_on_a_friction_floor() {
    let floor = StaticBox3D::new([0., -0.5, 0.], [10., 0.5, 10.], 0.0, 1.0).unwrap();
    let mut spheres = [
        SphereBody3D::new([0., 0.5, 0.], 0.5, 1., 0., 1.0).unwrap(),
        SphereBody3D::new([1., 0.5, 0.], 0.5, 1., 0., 1.0).unwrap(),
    ];
    for sphere in &mut spheres {
        sphere.velocity = [2., 0., 0.];
    }
    step_with_links(
        Bodies {
            spheres: &mut spheres,
            ..Bodies::default()
        },
        Statics {
            boxes: &[floor],
            ..Statics::default()
        },
        [0., -9.81, 0.],
        1. / 60.,
        8,
        &[rigid(0, 1, -1.)],
    )
    .unwrap();
    for sphere in &spheres {
        assert_eq!(sphere.angular_velocity, [0.; 3]);
        assert_eq!(sphere.orientation, [0., 0., 0., 1.]);
        assert!((sphere.center[1] - 0.5).abs() < 0.01, "{sphere:?}");
    }
    assert!((spheres[1].center[0] - spheres[0].center[0] - 1.).abs() < 1e-9);
    assert!(spheres[0].velocity[0] < 2.);
}
