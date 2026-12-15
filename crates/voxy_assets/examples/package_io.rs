//! Release measurements for the same VPAK in both directions.
//! See tools/benchmark_packages.py for the paired workload and admission checks.
use std::{hint::black_box, time::Instant};
use voxy_assets::{PROJECT_PACKAGE_LIMITS as LIMITS, ResourcePackage, SourcePath};

fn main() {
    let mut args = std::env::args_os().skip(1);
    let fixture = args.next().expect("game.vpak");
    let count: usize = args.next().unwrap().to_str().unwrap().parse().unwrap();
    assert!((1..=1000).contains(&count) && args.next().is_none());
    assert!(std::fs::metadata(&fixture).unwrap().len() <= LIMITS.max_document_bytes as u64);
    let bytes = std::fs::read(fixture).unwrap();
    let input = ResourcePackage::from_bytes(&bytes, LIMITS).unwrap();
    let paths: Vec<_> = input
        .paths()
        .map(|path| SourcePath::new(path).unwrap())
        .collect();
    let descriptor = input.open_project_descriptor().unwrap();
    let publish = || {
        let captured =
            ResourcePackage::capture(&paths, LIMITS, |id, limit| input.read(id, limit)).unwrap();
        captured.value().to_bytes(LIMITS).unwrap()
    };
    let encode = || input.to_bytes(LIMITS).unwrap();
    let open = || ResourcePackage::from_bytes(&bytes, LIMITS).unwrap();
    let identical = |data: &Vec<u8>| assert_eq!(data.as_slice(), bytes.as_slice());
    let verify = |package: &ResourcePackage| {
        assert_eq!(package.open_project_descriptor().unwrap(), descriptor);
        assert!(input.paths().eq(package.paths()));
        for path in &paths {
            let key = path.observation_id();
            let cap = LIMITS.max_payload_bytes;
            assert_eq!(
                input.fingerprint(&key, cap).unwrap(),
                package.fingerprint(&key, cap).unwrap()
            );
        }
    };
    let results = serde_json::json!({
        "entries": paths.len(), "bytes": bytes.len(),
        "blake3": blake3::hash(&bytes).to_hex().as_str(),
        "publish": measure(count, publish, identical),
        "open": measure(count, open, verify),
        "encode": measure(count, encode, identical)
    });
    println!("{results}");
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn cpu_ns() -> Option<i128> {
    use rustix::time::{ClockId, clock_gettime};
    let time = clock_gettime(ClockId::ThreadCPUTime);
    Some(i128::from(time.tv_sec) * 1_000_000_000 + i128::from(time.tv_nsec))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn cpu_ns() -> Option<i128> {
    None
}

fn measure<T>(count: usize, run: impl Fn() -> T, verify: impl Fn(&T)) -> serde_json::Value {
    verify(&run());
    let mut wall = Vec::with_capacity(count);
    let mut cpu = Vec::with_capacity(count);
    for _ in 0..count {
        let before = cpu_ns();
        let start = Instant::now();
        let output = black_box(run());
        wall.push(start.elapsed().as_nanos());
        if let Some((end, begin)) = cpu_ns().zip(before) {
            cpu.push(end - begin);
        }
        verify(&output);
    }
    serde_json::json!({"thread_cpu_ns":cpu, "wall_ns":wall})
}
