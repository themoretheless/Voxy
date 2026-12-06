//! CPU-only 2D rigid-box check: gravity, floor, friction and stacking.
use physics::rigid_2d::{Body2D, StaticBox2D, step_bodies_2d};

fn main() {
    let floor = StaticBox2D::new([0.0, -0.5], [8.0, 0.5], 0.0, 0.8).expect("floor");
    let mut bodies = [
        Body2D::new([-1.0, 4.0], [0.5, 0.5], 1.0, 0.0, 0.6).expect("body"),
        Body2D::new([0.0, 6.0], [0.5, 0.5], 1.0, 0.0, 0.6).expect("body"),
        Body2D::new([1.0, 8.0], [0.5, 0.5], 1.0, 0.0, 0.6).expect("body"),
    ];
    for _ in 0..360 {
        step_bodies_2d(&mut bodies, &[floor], [0.0, -9.81], 1.0 / 60.0, 12).expect("step");
    }
    for body in &bodies {
        assert!(body.center[1] > 0.4 && body.center[1] < 2.0);
        assert!(body.velocity[1].abs() < 0.1);
    }
    println!(
        "physics2d: y=[{:.3}, {:.3}, {:.3}]",
        bodies[0].center[1], bodies[1].center[1], bodies[2].center[1]
    );
}
