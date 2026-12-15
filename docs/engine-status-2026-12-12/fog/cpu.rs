use std::{hint::black_box, time::Instant};
use voxy_render::*;
fn main() {
    let cam = SceneCamera {
        eye: glam::Vec3::Z * 3.,
        target: glam::Vec3::ZERO,
        up: glam::Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: 1.1,
            aspect: 16. / 9.,
            near: 0.1,
            far: 1000.,
        },
    };
    let grid = ExtinctionGridView {
        shape: [1; 3],
        origin: [-6., -3., -6.],
        spacing: [12., 6., 12.],
        extinction_m_inverse: &[0.08],
    };
    let limit = 128 * 1024 * 1024;
    let light = DirectionalScatteringOptions {
        direction_to_light: [0.7, 1., 0.2],
        irradiance_rgb: [2.; 3],
        albedo: 0.8,
        asymmetry: 0.,
        samples: 24,
    };
    let generate = |w, h| {
        DropletExtinctionSceneInput::new(black_box(grid), cam, w, h, limit)
            .unwrap()
            .with_directional_scattering(light, limit, 1000000000)
            .unwrap()
    };
    let frame = generate(1920, 1080);
    let mut hash = 0u64;
    for &b in frame.bytes() {
        hash = hash.wrapping_mul(1099511628211) ^ b as u64;
    }
    println!("bytes {} {:x}", frame.bytes().len(), hash);
    drop(frame);
    for (w, h, count, batch) in [(1920, 1080, 31, 1), (640, 360, 101, 1), (16, 16, 501, 50)] {
        for i in 0..(count + 5) {
            let start = Instant::now();
            for _ in 0..batch {
                drop(black_box(generate(w, h)));
            }
            let us = start.elapsed().as_secs_f64() * 1e6 / f64::from(batch);
            if i >= 5 {
                println!("{w} {us}");
            }
        }
    }
}
