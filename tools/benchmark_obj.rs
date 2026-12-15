use std::{fs, hint::black_box, time::Instant};
use voxy_render::{SceneMesh, SceneVertex, smooth_normals};
#[rustfmt::skip]
mod baseline;
#[rustfmt::skip]
mod candidate;
type Data = (SceneMesh, Vec<Option<[f32; 3]>>);
fn base(source: &str) -> Data {
    let result = baseline::ObjAsset::parse(source, baseline::ObjLimits::default()).unwrap();
    (result.mesh, result.normals)
}
fn new(source: &str) -> Data {
    let result = candidate::ObjAsset::parse(source, candidate::ObjLimits::default()).unwrap();
    (result.mesh, result.normals)
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let count: usize = args[0].parse().unwrap();
    let batch: usize = args[1].parse().unwrap();
    for path in &args[2..] {
        let raw = fs::read_to_string(path).unwrap();
        let left = base(&raw);
        let right = new(&raw);
        assert_eq!(left.0.vertices(), right.0.vertices());
        assert_eq!(left.0.indices(), right.0.indices());
        assert_eq!(left.1, right.1);
        assert_eq!(left.0.authored_normals(), right.0.authored_normals());
        let repeats = (1_300_000 / raw.len()).clamp(1, 2500) * batch;
        eprintln!(
            "{path} bytes={} vertices={} triangles={} imported={} n={repeats}",
            raw.len(),
            left.0.vertices().len(),
            left.0.indices().len() / 3,
            left.0.authored_normals().is_some()
        );
        let dispatch: [fn(&str) -> Data; 2] = [base, new];
        for i in 0..count + 2 {
            let mut seconds = [0.; 2];
            for index in [i % 2, 1 - i % 2] {
                let start = Instant::now();
                for _ in 0..repeats {
                    let got = dispatch[index](black_box(&raw));
                    black_box(&got);
                }
                seconds[index] = start.elapsed().as_secs_f64();
            }
            println!("{path}\t{i}\t{}\t{}\t{repeats}", seconds[0], seconds[1]);
        }
    }
}
