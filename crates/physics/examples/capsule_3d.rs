//! CPU-only 3D capsule rest/contact check.
use physics::capsule_3d::{CapsuleBody3D, step_capsules_3d};
use physics::rigid_3d::StaticBox3D;

fn main() {
    let floor = StaticBox3D::new([0.0, -0.5, 0.0], [10.0, 0.5, 10.0], 0.0, 0.7).expect("floor");
    let mut bodies =
        [CapsuleBody3D::new([0.0, 3.0, 0.0], 0.3, 0.5, 1.0, 0.0, 0.6).expect("capsule")];
    for _ in 0..180 {
        step_capsules_3d(
            &mut bodies,
            &[floor],
            &[],
            &[],
            [0.0, -9.81, 0.0],
            1.0 / 60.0,
            8,
        )
        .expect("step");
    }
    assert!(bodies[0].sleeping);
    println!(
        "capsule3d: center={:?} sleeping={}",
        bodies[0].center, bodies[0].sleeping
    );
}
