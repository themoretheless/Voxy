//! CPU-only 3D AABB rigid-box stack with sleeping.
use physics::rigid_3d::{Body3D, StaticBox3D, step_bodies_3d};

fn main() {
    let floor = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.8).expect("floor");
    let mut bodies = [
        Body3D::new([0.0, 0.5, 0.0], [0.5; 3], 1.0, 0.0, 0.6).expect("body"),
        Body3D::new([0.0, 2.5, 0.0], [0.5; 3], 1.0, 0.0, 0.6).expect("body"),
    ];
    for _ in 0..240 {
        step_bodies_3d(&mut bodies, &[floor], [0.0, -9.81, 0.0], 1.0 / 60.0, 12).expect("step");
    }
    assert!(bodies.iter().all(|body| body.sleeping));
    println!(
        "rigid3d: y0={:.3} y1={:.3} sleeping={:?}",
        bodies[0].center[1],
        bodies[1].center[1],
        bodies.map(|body| body.sleeping)
    );
}
