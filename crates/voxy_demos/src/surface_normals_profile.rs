//! Release timing of the normal transport on the actual body. Kept out of
//! `surface_normals.rs`, which an example of another crate also compiles.
use super::surface_normals;
use glam::Vec3;
use voxy_render::SceneVertex;

fn vertex(position: [f32; 3]) -> SceneVertex {
    SceneVertex {
        position,
        uv: [0.; 2],
        color: [1.; 4],
    }
}

#[test]
#[ignore = "release performance measurement on actual body"]
fn actual_body_transport_profile() {
    let asset =
        voxy_render::ObjAsset::parse(super::BODY, voxy_render::ObjLimits::default()).unwrap();
    let rest = asset.mesh.vertices();
    let authored: Vec<_> = asset
        .normals
        .iter()
        .map(|n| Vec3::from_array(n.unwrap_or([0., 1., 0.])))
        .collect();
    let prepared = surface_normals::PreparedNormals::new(rest, asset.mesh.indices());
    let posed: Vec<_> = rest
        .iter()
        .map(|v| {
            vertex([
                v.position[0] * 1.1,
                v.position[1],
                v.position[2] + 0.003 * (v.position[1] * 20.).cos(),
            ])
        })
        .collect();
    let pelvic = crate::female_pelvic::PelvicAnatomy::new(rest, asset.mesh.indices());
    let selected: Vec<_> = pelvic.body_recess_indices().collect();
    assert!(!selected.is_empty());
    let selection = prepared.prepare_selection(rest.len(), selected.iter().copied());
    let selected_triangles = selection.triangle_count();
    let mut selected_samples = Vec::new();
    let mut cached = Vec::new();
    let mut uncached = Vec::new();
    for round in 0..11 {
        let start = std::time::Instant::now();
        let a = std::hint::black_box(prepared.transport(&posed, &authored));
        let first = start.elapsed().as_secs_f64() * 1000.;
        let start = std::time::Instant::now();
        let b = std::hint::black_box(surface_normals::transported(
            rest,
            &posed,
            asset.mesh.indices(),
            &authored,
        ));
        let second = start.elapsed().as_secs_f64() * 1000.;
        let start = std::time::Instant::now();
        let subset =
            std::hint::black_box(prepared.transport_selected(&posed, &authored, &selection));
        let selected_elapsed = start.elapsed().as_secs_f64() * 1000.;
        for &index in &selected {
            assert_eq!(
                subset[index].to_array().map(f32::to_bits),
                a[index].to_array().map(f32::to_bits)
            );
        }
        assert_eq!(a, b);
        if round > 0 {
            cached.push(first);
            selected_samples.push(selected_elapsed);
            uncached.push(second);
        }
    }
    cached.sort_by(f64::total_cmp);
    uncached.sort_by(f64::total_cmp);
    selected_samples.sort_by(f64::total_cmp);
    let report = serde_json::json!({
        "cached_median_ms": cached[5],
        "uncached_median_ms": uncached[5],
        "selected_median_ms": selected_samples[5],
        "cached_samples_ms": cached,
        "uncached_samples_ms": uncached,
        "selected_samples_ms": selected_samples,
        "vertices": rest.len(),
        "triangles": prepared.triangle_count(),
        "selected_vertices": selected.len(),
        "selected_triangles": selected_triangles,
        "bitwise_equal": true,
        "debug_assertions": cfg!(debug_assertions),
        "scope": "normal transport only, no frame rate claim",
    });
    println!("{report}");
    if let Ok(path) = std::env::var("VOXY_NORMAL_TRANSPORT_REPORT") {
        std::fs::write(path, report.to_string()).unwrap();
    }
}
