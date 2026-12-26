//! How long a plate with many holes takes.

use std::time::Instant;
use voxy_cad::Solid;

fn main() {
    for side in [2, 5, 8, 20, 32] {
        let size = 10.0 * f64::from(side);
        let hole = Solid::cylinder(2.5, 10.0).unwrap().moved([0.0, 0.0, -2.0]);
        let holes = (0..side * side)
            .map(|i| {
                let place = |i: i32| 10.0 * f64::from(i) + 5.0 - size / 2.0;
                hole.clone().moved([place(i % side), place(i / side), 0.0])
            })
            .collect();
        let plate = Solid::block([size, size, 6.0], 0.0).unwrap().cut(holes);
        let mut times: Vec<_> = (0..9)
            .map(|_| {
                let start = Instant::now();
                let model = plate.build().unwrap();
                assert!(model.is_closed());
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let triangles = plate.build().unwrap().triangles.len();
        println!(
            "{} holes: {:.2} ms, {triangles} triangles",
            side * side,
            times[4]
        );
    }
}
