//! Volumes and closed surfaces of solids whose exact size is known.

use voxy_cad::{Axis, Model, Profile, Solid};

fn block(x: f64, y: f64, z: f64) -> Solid {
    Solid::block([x, y, z], 0.0).unwrap()
}

#[track_caller]
fn check(solid: &Solid, volume: f64) -> Model {
    let model = solid.build().unwrap();
    assert!(model.is_closed(), "the surface has a gap");
    let real = model.volume();
    assert!(
        (real - volume).abs() <= 1e-3 + volume * 1e-6,
        "the volume is {real}, not {volume}"
    );
    model
}

/// The area of the outline that stands for a circle.
fn circle(radius: f64) -> f64 {
    let model = Solid::cylinder(radius, 1.0).unwrap().build().unwrap();
    model.volume()
}

#[test]
fn simple_shapes() {
    let model = check(&block(10.0, 20.0, 30.0), 6000.0);
    assert_eq!(model.triangles.len(), 12);
    assert_eq!(
        model.bounds(),
        Some([[-5.0, -10.0, 0.0], [5.0, 10.0, 30.0]])
    );
    let round = Solid::block([20.0, 10.0, 2.0], 5.0).unwrap();
    check(&round, 2.0 * (100.0 + circle(5.0)));
    let ball = Solid::sphere(10.0).unwrap().build().unwrap();
    assert!(ball.is_closed());
    assert!((ball.volume() / (4000.0 / 3.0 * std::f64::consts::PI) - 1.0).abs() < 0.01);
    let cone = Solid::cone(10.0, 0.0, 30.0).unwrap();
    check(&cone, circle(10.0) * 10.0);
    let ring = Profile::circle(10.0)
        .unwrap()
        .with_hole(Profile::circle(4.0).unwrap());
    check(
        &Solid::extrude(&ring, 5.0).unwrap(),
        5.0 * (circle(10.0) - circle(4.0)),
    );
}

#[test]
fn overlaps_and_shared_faces() {
    let cube = block(10.0, 10.0, 10.0);
    // Half inside, with four sides in the same planes.
    let side = cube.clone().moved([5.0, 0.0, 0.0]);
    let both = vec![cube.clone(), side.clone()];
    check(&Solid::join(both.clone()).unwrap(), 1500.0);
    check(&Solid::common(both).unwrap(), 500.0);
    check(&cube.clone().cut(vec![side]), 500.0);
    // The same place, a shared side, and nothing left.
    check(
        &Solid::join(vec![cube.clone(), cube.clone()]).unwrap(),
        1000.0,
    );
    let beside = cube.clone().moved([10.0, 0.0, 0.0]);
    let joined = check(
        &Solid::join(vec![cube.clone(), beside.clone()]).unwrap(),
        2000.0,
    );
    assert!(joined.triangles.len() <= 28);
    check(&cube.clone().cut(vec![beside.clone()]), 1000.0);
    assert!(
        Solid::common(vec![cube.clone(), beside])
            .unwrap()
            .build()
            .unwrap()
            .triangles
            .is_empty()
    );
    assert!(
        cube.clone()
            .cut(vec![cube.clone()])
            .build()
            .unwrap()
            .triangles
            .is_empty()
    );
    // A shared edge and a shared corner.
    for by in [[10.0, 10.0, 0.0], [10.0, 10.0, 10.0]] {
        let far = cube.clone().moved(by);
        check(&Solid::join(vec![cube.clone(), far]).unwrap(), 2000.0);
    }
    // A hollow space inside.
    let core = block(4.0, 4.0, 4.0).moved([0.0, 0.0, 3.0]);
    check(&cube.cut(vec![core]), 936.0);
}

#[test]
fn three_solids_meet_in_points() {
    // Bars along all axes through the middle of each other.
    let bar = |axis| {
        block(30.0, 6.0, 6.0)
            .moved([0.0, 0.0, -3.0])
            .turned(axis, 90.0)
    };
    let bars = vec![
        block(30.0, 6.0, 6.0).moved([0.0, 0.0, -3.0]),
        bar(Axis::Y),
        bar(Axis::Z),
    ];
    let one = 30.0 * 36.0;
    check(&Solid::join(bars.clone()).unwrap(), 3.0 * one - 2.0 * 216.0);
    check(&Solid::common(bars.clone()).unwrap(), 216.0);
    // The same with every solid turned, so that nothing lies on the grid.
    let tilt = |solid: Solid| solid.turned(Axis::X, 17.3).turned(Axis::Z, 41.9);
    let tilted: Vec<_> = bars.into_iter().map(tilt).collect();
    check(
        &Solid::join(tilted.clone()).unwrap(),
        3.0 * one - 2.0 * 216.0,
    );
    check(&Solid::common(tilted).unwrap(), 216.0);
}

#[test]
fn crossing_cylinders() {
    let radius = 5.0;
    let pipe = Solid::cylinder(radius, 40.0)
        .unwrap()
        .moved([0.0, 0.0, -20.0]);
    let other = pipe.clone().turned(Axis::X, 90.0);
    let model = Solid::common(vec![pipe.clone(), other.clone()])
        .unwrap()
        .build()
        .unwrap();
    assert!(model.is_closed());
    // The common part of two equal cylinders has a volume of 16/3 r³.
    assert!((model.volume() / (16.0 / 3.0 * radius.powi(3)) - 1.0).abs() < 0.01);
    let common = model.volume();
    check(
        &Solid::join(vec![pipe, other]).unwrap(),
        2.0 * 40.0 * circle(radius) - common,
    );
}

#[test]
fn many_holes() {
    let hole = Solid::cylinder(2.5, 20.0).unwrap().moved([0.0, 0.0, -5.0]);
    let count = 20;
    let holes = (0..count * count)
        .map(|i| {
            let place = |i: i32| f64::from(i) * 10.0 - f64::from(count - 1) * 5.0;
            hole.clone()
                .moved([place(i % count), place(i / count), 0.0])
        })
        .collect();
    check(
        &block(210.0, 210.0, 5.0).cut(holes),
        5.0 * (210.0 * 210.0 - 400.0 * circle(2.5)),
    );
}

#[test]
fn mirrored_and_turned_parts_keep_their_size() {
    let corner = block(10.0, 10.0, 10.0).cut(vec![block(10.0, 10.0, 10.0).moved([5.0, 5.0, 5.0])]);
    for solid in [
        corner.clone(),
        corner.clone().mirrored(Axis::X),
        corner.clone().mirrored(Axis::Y).turned(Axis::Y, 33.0),
        corner.turned(Axis::Z, -90.0),
    ] {
        check(&solid, 875.0);
    }
}

#[test]
fn wrong_sizes_are_explained() {
    let message = |result: voxy_cad::Result<Solid>| result.unwrap_err().to_string();
    assert_eq!(
        message(Solid::cylinder(0.0, 5.0)),
        "a radius must be greater than 0, not 0"
    );
    assert_eq!(
        message(Solid::block([10.0, 4.0, 1.0], 3.0)),
        "corners of 3 mm do not fit in 10 x 4 mm"
    );
    let bow = Profile::polygon(vec![[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 8.0]]).unwrap();
    assert_eq!(
        message(Solid::extrude(&bow, 1.0)),
        "the outlines of a profile touch or cross"
    );
}
