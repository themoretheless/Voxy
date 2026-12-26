use super::*;
use crate::SkinnedVertex;
use glam::Vec3;

fn vertex(p: Vec3, n: Vec3, tag: f32) -> SkinnedVertex {
    SkinnedVertex {
        position: p.to_array(),
        normal: n.to_array(),
        uv: [230., tag],
        joints: [0; 4],
        weights: [65535, 0, 0, 0],
    }
}

fn ribbons() -> SkinnedMesh {
    let mut vertices = vec![vertex(Vec3::ZERO, Vec3::Y, -10850.); 3];
    let mut indices = vec![0, 1, 2];
    for n in [2, 4, 2, 2] {
        let first = vertices.len() as u32;
        for k in 0..=n {
            for side in [0., 0.5] {
                vertices.push(vertex(
                    Vec3::X,
                    Vec3::Y,
                    -13860.0625 - 0.125 * k as f32 / n as f32 - side,
                ));
            }
            if k < n {
                let a = first + 2 * k;
                indices.extend([
                    a,
                    a + 1,
                    a + 2,
                    a + 1,
                    a + 3,
                    a + 2,
                    a + 2,
                    a + 1,
                    a,
                    a + 2,
                    a + 3,
                    a + 1,
                ]);
            }
        }
    }
    SkinnedMesh::new(vertices, indices, 1).unwrap()
}

#[test]
fn lengths_vary_but_density_steps_never_split_a_strand() {
    let mesh = ribbons();
    let end = mesh.indices().len() as u32;
    let full = Coat::new(&mesh, 3..end).unwrap();
    assert!(Coat::new(&mesh, 3..end - 12).is_none());
    assert!(Coat::new(&mesh, 15..end).is_none());
    assert_eq!(full.select(0., None), (end, 0));
    let p = Some(LodPolicy::model_view());
    assert_eq!(full.select(f32::INFINITY, p), (end, 0));
    let mut last = 0;
    for diameter in 0..1000 {
        let (stop, q) = full.select(diameter as f32, p);
        assert!(stop >= last && [27, 75, 99, 123].contains(&stop));
        assert_eq!(q == 0, stop == end);
        last = stop;
    }
    assert_eq!(last, end);
    let (_, ranges) = crate::skinned::split_fibre_draws(&mesh);
    assert!(Groups::build(&mesh, &ranges, &[end]).is_some());
    for broken in [
        vec![],
        vec![0, end],
        vec![3, end],
        vec![75, end],
        vec![end - 1],
    ] {
        assert!(Groups::build(&mesh, &ranges, &broken).is_none());
    }
}

#[test]
#[ignore = "requires a graphics adapter and resident skinned buffers"]
fn resident_actor_keeps_motion_correspondence_and_discards_stale_groups() {
    let mut r = pollster::block_on(Renderer::new_offscreen(128, 96, Default::default())).unwrap();
    let mesh = ribbons();
    let end = mesh.indices().len() as u32;
    let identity = Mat4::IDENTITY;
    let vp = Mat4::from_translation(Vec3::Z * 0.5) * Mat4::from_scale(Vec3::splat(0.04));
    let selected = |r: &Renderer| match r.actor_draws(vp, [128, 96], true, |_| false) {
        Draws::Full => Some((end, 0)),
        Draws::Hidden => None,
        Draws::Selected(draws) => {
            assert_eq!(draws.len(), 1);
            assert_eq!(draws[0].surface, 0..3);
            Some((draws[0].end, draws[0].scale))
        }
    };
    assert!(!r.set_actor_draw_groups(&[end]));
    r.upload_skinned_mesh(&mesh, &[identity], identity, 0)
        .unwrap();
    assert!(r.set_actor_draw_groups(&[end]));
    let detail = selected(&r);
    if LodPolicy::automatic().is_some() {
        assert_eq!(detail, Some((27, 5 * 256)));
    }
    // A bad regroup and a rejected allocation leave the previous subject live.
    assert!(!r.set_actor_draw_groups(&[3, end]));
    let source = crate::skinned_lod::test_source();
    let pose = || source.prepare(&[identity; 2], identity).unwrap();
    assert!(r.upload_skinned_lod(pose(), 0, 0).is_err());
    assert_eq!(selected(&r), detail);
    r.set_skinned_motion_enabled(true);
    assert_eq!(selected(&r), Some((end, 0)));
    r.update_skin_matrices(&[Mat4::from_translation(Vec3::X * 100.)])
        .unwrap();
    assert_eq!(selected(&r), None);
    r.update_skin_matrices(&[identity]).unwrap();
    r.set_skinned_motion_enabled(false);
    assert_eq!(selected(&r), detail);
    r.upload_skinned_mesh(&mesh, &[identity], identity, 0)
        .unwrap();
    assert!(r.actor_groups.is_none());
    assert_eq!(selected(&r), Some((end, 0)));
    assert!(r.set_actor_draw_groups(&[end]));
    r.upload_skinned_lod(pose(), 0, 1 << 20).unwrap();
    assert!(r.actor_groups.is_none());
    assert!(!r.set_actor_draw_groups(&[6]));
}

// A periodic ring with two differently weighted halves and a protected
// material seam. Check every generated edge has one opposite and that
// winding is consistent with authored normals.
#[test]
fn generated_actor_surfaces_keep_manifold_orientation_and_protected_vertices() {
    const N: u32 = 300;
    const M: u32 = 80;
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for i in 0..N {
        let (su, cu) = (std::f32::consts::TAU * i as f32 / N as f32).sin_cos();
        let axis = Vec3::new(cu, 0., su);
        for j in 0..M {
            let (sv, cv) = (std::f32::consts::TAU * j as f32 / M as f32).sin_cos();
            let n = axis * cv + Vec3::Y * sv;
            let mut v = vertex(axis + 0.27 * n, n, if i == 0 { -12200. } else { -10850. });
            v.joints[0] = u16::from(i > N / 2);
            vertices.push(v);
            let a = i * M + j;
            let b = i * M + (j + 1) % M;
            let c = ((i + 1) % N) * M + j;
            let d = ((i + 1) % N) * M + (j + 1) % M;
            indices.extend([a, b, c, c, b, d]);
        }
    }
    let mesh = SkinnedMesh::new(vertices, indices, 2).unwrap();
    let (level, all) = surface::generate(&mesh, 0..mesh.indices().len() as u32);
    let policy = Some(LodPolicy {
        target_pixels: 1.,
        hysteresis: 0.15,
    });
    assert_eq!(level.select(4000., 0, policy), None);
    let mut previous = mesh.indices().len();
    let mut generated = 0;
    for px in (1..=400).rev() {
        let Some(range) = level.select(px as f32, 0, policy) else {
            continue;
        };
        if range.len() == previous {
            continue;
        }
        assert!(range.len() < previous);
        previous = range.len();
        generated += 1;
        let mut edges = std::collections::BTreeSet::new();
        for f in all[range.start as usize..range.end as usize].chunks_exact(3) {
            let [a, b, c] = std::array::from_fn(|k| mesh.vertices()[f[k] as usize]);
            let area = (Vec3::from(b.position) - Vec3::from(a.position))
                .cross(Vec3::from(c.position) - Vec3::from(a.position));
            assert!(area.dot(Vec3::from(a.normal)) > 0.);
            for i in 0..3 {
                assert!(edges.insert((f[i], f[(i + 1) % 3])));
            }
        }
        assert!(edges.iter().all(|&(a, b)| edges.contains(&(b, a))));
        for i in 0..M {
            assert!(edges.contains(&(i, (i + 1) % M)));
        }
    }
    assert!(generated >= 2);
    assert_eq!(level.select(f32::INFINITY, 0, policy), None);
}
