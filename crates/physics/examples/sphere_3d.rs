//! CPU-only 3D sphere stack/contact check.
use physics::rigid_3d::StaticBox3D;
use physics::sphere_3d::{SphereBody3D, step_spheres_3d};

fn main() {
    let floor = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.7).expect("floor");
    let mut bodies = [
        SphereBody3D::new([-0.6, 2.0, 0.0], 0.5, 1.0, 0.0, 0.6).expect("sphere"),
        SphereBody3D::new([0.6, 4.0, 0.0], 0.5, 1.0, 0.0, 0.6).expect("sphere"),
    ];
    for _ in 0..240 {
        step_spheres_3d(&mut bodies, &[floor], &[], [0.0, -9.81, 0.0], 1.0 / 60.0, 8)
            .expect("step");
    }
    assert!(bodies.iter().all(|body| body.sleeping));
    assert!(bodies[0].center[0] < bodies[1].center[0]);
    println!(
        "sphere3d: positions={:?} sleeping={:?}",
        bodies.map(|body| body.center),
        bodies.map(|body| body.sleeping)
    );
}
