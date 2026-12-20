use super::*;
use crate::{LodPolicy, SceneError, SceneRenderer, SceneVertex};
use std::collections::BTreeMap;

fn grid(n: usize) -> SceneMesh {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for y in 0..=n {
        for x in 0..=n {
            let a = vertices.len() as u32;
            let b = a + n as u32 + 1;
            let xy = [x as f32 / n as f32, y as f32 / n as f32];
            vertices.push(SceneVertex {
                position: [xy[0], xy[1], 0.],
                color: [1.; 4],
                uv: xy,
            });
            if x < n && y < n {
                indices.extend([a, a + 1, b, b, a + 1, b + 1]);
            }
        }
    }
    SceneMesh::new(vertices, indices).unwrap()
}

fn boundary(indices: &[u32]) -> Vec<(u32, u32)> {
    let mut edges = BTreeMap::new();
    for t in indices.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let pair = edges.entry((a.min(b), a.max(b))).or_insert([0_u32; 2]);
            pair[usize::from(a < b)] += 1;
            assert!(pair[0] <= 1 && pair[1] <= 1 && a != b);
        }
    }
    edges
        .into_iter()
        .filter(|(_, counts)| counts[0] + counts[1] == 1)
        .map(|(e, _)| e)
        .collect()
}

#[test]
fn deterministic_shared_streams_preserve_boundary_winding_and_domain() {
    let mesh = grid(48);
    let generated = generate(&mesh).unwrap();
    assert_eq!(generated.indices, generate(&mesh).unwrap().indices);
    assert!(generated.metadata.len() >= 4, "{:?}", generated.metadata);
    let outer = boundary(mesh.indices());
    for (indices, levels) in generated.indices.iter().zip(generated.metadata.windows(2)) {
        assert_eq!(outer, boundary(indices));
        assert!(
            levels[0].index_count > levels[1].index_count
                && levels[0].object_error <= levels[1].object_error
        );
        assert_eq!(indices.len(), levels[1].index_count as usize);
        for t in indices.chunks_exact(3) {
            let [a, b, c] =
                [t[0], t[1], t[2]].map(|i| Vec3::from(mesh.vertices()[i as usize].position));
            assert!((b - a).cross(c - a).z > 0.);
        }
    }
}

#[test]
fn budgets_fallback_and_streaming_residency_do_not_claim_certification() {
    let mesh = grid(32);
    let (device, _) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let renderer = SceneRenderer::new_lambert(&device, wgpu::TextureFormat::Rgba8Unorm);
    let mut bundle = renderer
        .upload_streaming_auto_lod_mesh(&device, &mesh)
        .unwrap()
        .unwrap();
    assert!(!bundle.has_certified_geometric_errors());
    let base = bundle.allocation_bytes();
    assert_eq!(base, SceneRenderer::mesh_allocation_bytes(&mesh));
    let last = bundle.level_count() - 1;
    assert!(last > 1);
    let extra = u64::from(bundle.level_metadata(last).unwrap().index_count) * 4;
    assert_eq!(
        renderer.ensure_lod_level(&device, &mut bundle, last, base + extra - 1),
        Err(SceneError::GeometryCapacityExceeded)
    );
    let policy = LodPolicy {
        target_pixels: 1.,
        hysteresis: 0.15,
    };
    assert_eq!(bundle.select(policy, 1., 0.1, None).unwrap().0, 0);
    assert!(
        renderer
            .ensure_lod_level(&device, &mut bundle, last, base + extra)
            .unwrap()
    );
    assert_eq!(bundle.select(policy, 1., 0.1, None).unwrap().0, last);
    assert_eq!(bundle.select(policy, 1., 4096., None).unwrap().0, 0);
    assert_eq!(bundle.allocation_bytes(), base + extra);
    assert!(bundle.evict_level(last).unwrap());
    assert_eq!(bundle.allocation_bytes(), base);
}

#[test]
fn small_translucent_nonmanifold_and_color_seams_remain_exact() {
    assert!(generate(&grid(8)).is_none());
    let mesh = grid(24);
    let mut vertices = mesh.vertices().to_vec();
    vertices[1].color[3] = 0.4;
    assert!(
        generate(&SceneMesh::new(vertices.clone(), mesh.indices().to_vec()).unwrap()).is_none()
    );
    for v in &mut vertices {
        v.color = [v.uv[0], v.uv[1], 0., 1.];
    }
    assert!(generate(&SceneMesh::new(vertices, mesh.indices().to_vec()).unwrap()).is_none());
    let duplicate = SceneMesh::new(mesh.vertices().to_vec(), mesh.indices().repeat(2)).unwrap();
    assert!(generate(&duplicate).is_none());
}

#[test]
fn a_shallow_ridge_survives_simplification_on_both_flanks() {
    let n = 24;
    let source = grid(n);
    let mut vertices = source.vertices().to_vec();
    for v in &mut vertices {
        v.position[2] = (v.position[0] - 0.5).abs() * 0.32;
    }
    let mesh = SceneMesh::new(vertices, source.indices().to_vec()).unwrap();
    let levels = generate(&mesh).unwrap();
    for level in levels.indices {
        for y in 0..=n {
            let ridge = (y * (n + 1) + n / 2) as u32;
            assert!(level.contains(&ridge));
        }
    }
}

#[test]
fn selection_after_budget_reconciliation_refuses_foreign_bundle_and_remembers_fallback() {
    use crate::{SceneCamera, SceneLodHistory, SceneProjection};
    let mesh = grid(32);
    let (device, _) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let renderer = SceneRenderer::new_lambert(&device, wgpu::TextureFormat::Rgba8Unorm);
    let mut bundle = renderer
        .upload_streaming_auto_lod_mesh(&device, &mesh)
        .unwrap()
        .unwrap();
    let camera = SceneCamera {
        eye: Vec3::Z * 10.,
        target: Vec3::ZERO,
        up: Vec3::Y,
        projection: SceneProjection::Orthographic {
            left: -100.,
            right: 100.,
            bottom: -100.,
            top: 100.,
            near: 0.1,
            far: 512.,
        },
    };
    let bounds = camera
        .lod_bounds(glam::Mat4::IDENTITY, Vec3::ZERO, Vec3::ONE)
        .unwrap();
    let policy = LodPolicy {
        target_pixels: 1.,
        hysteresis: 0.15,
    };
    let request = |b: &crate::SceneLodGeometry, history: &SceneLodHistory| {
        b.request_for_camera(camera, bounds, [512, 512], policy, Some(history))
            .unwrap()
    };
    let mut history = SceneLodHistory::default();
    let a = request(&bundle, &history);
    assert!(a.level() > 1);
    renderer
        .ensure_lod_level(&device, &mut bundle, 1, u64::MAX)
        .unwrap();
    assert_eq!(bundle.resolve_request(a, &mut history).unwrap().0, 1);
    assert_eq!(history.previous(), Some(1));
    let other = renderer
        .upload_streaming_auto_lod_mesh(&device, &mesh)
        .unwrap()
        .unwrap();
    assert!(
        other
            .resolve_request(request(&bundle, &history), &mut history)
            .is_err()
    );
    assert_eq!(history.previous(), Some(1));
}

#[test]
#[ignore = "local CPU preparation benchmark"]
fn profile_generated_mesh_preparation() {
    for n in [48, 128, 224, 310] {
        let mesh = grid(n);
        let mut times = Vec::new();
        let mut counts = Vec::new();
        for _ in 0..5 {
            let start = std::time::Instant::now();
            let result = generate(std::hint::black_box(&mesh)).unwrap();
            times.push(start.elapsed().as_secs_f64() * 1e3);
            counts = result
                .metadata
                .iter()
                .map(|level| level.index_count / 3)
                .collect::<Vec<_>>();
        }
        times.sort_unstable_by(f64::total_cmp);
        eprintln!("AUTO {n} {counts:?} p50={:.3}ms", times[2]);
    }
}

#[test]
fn mirrored_and_tiled_charts_simplify_without_flipping_and_pin_folds() {
    let mut mesh = grid(32);
    let original = generate(&mesh).unwrap();
    for v in &mut mesh.vertices {
        v.uv = [2. - 16. * v.uv[0], v.uv[1] * 16. - 5.];
    }
    let mirrored = generate(&mesh).unwrap();
    assert_eq!(mirrored.indices, original.indices);
    for faces in &mirrored.indices {
        for t in faces.chunks_exact(3) {
            let uv = |i: usize| glam::Vec2::from(mesh.vertices[t[i] as usize].uv);
            assert!((uv(1) - uv(0)).perp_dot(uv(2) - uv(0)) < 0.);
        }
    }
    let middle = 16 * 33 + 16;
    mesh.vertices[middle].uv = [10., 7.];
    let folded = generate(&mesh).unwrap();
    for faces in folded.indices {
        assert!(faces.contains(&(middle as u32)));
    }
    for v in &mut mesh.vertices {
        v.uv[1] = 0.;
    }
    assert!(generate(&mesh).is_none());
}

#[test]
fn texture_drift_survives_on_flat_geometry_and_is_invariant_to_atlas_units() {
    let mut mesh = grid(32);
    let ring = [16 * 33 + 17, 17 * 33 + 16, 16 * 33 + 15, 15 * 33 + 16];
    let center = 16 * 33 + 16;
    let mut fan = Fan::default();
    for (i, id) in ring.iter().enumerate() {
        fan.points[i] = Vec3::from(mesh.vertices[*id as usize].position).as_dvec3()
            - Vec3::from(mesh.vertices[center].position).as_dvec3();
    }
    let measure = |m: &SceneMesh| chart::Chart::new(m, center, &ring, &fan).unwrap().deviation;
    assert_eq!(measure(&mesh), 0.);
    mesh.vertices[center].uv[0] += 1. / 64.;
    let deviation = measure(&mesh);
    assert!(deviation >= 0.015);
    for v in &mut mesh.vertices {
        v.uv = [v.uv[0] * 8., v.uv[1] * 8.];
    }
    assert_eq!(measure(&mesh), deviation);
}
