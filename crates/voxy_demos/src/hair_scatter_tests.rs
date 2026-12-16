//! Round-30 scatter/GPU-parity, hairline-fuzz and LOD stream tests.
use super::*;
use voxy_render::SceneVertex;

#[test]
fn append_lod_preserves_ao_alpha_and_colour() {
    let body = body();
    let parameters = custom(serde_json::json!({
        "style": "soft-waves", "length_m": 0.42, "density": 0.40, "fringe_length_m": 0.0,
    }));
    let key = |v: &SceneVertex| -> [u32; 9] {
        [
            v.position[0].to_bits(),
            v.position[1].to_bits(),
            v.position[2].to_bits(),
            v.uv[0].to_bits(),
            v.uv[1].to_bits(),
            v.color[0].to_bits(),
            v.color[1].to_bits(),
            v.color[2].to_bits(),
            v.color[3].to_bits(),
        ]
    };
    let hair = build(&body, &parameters);
    let mut full = Vec::new();
    let mut full_indices = Vec::new();
    hair.append(&mut full, &mut full_indices);
    let mut lod = Vec::new();
    let mut lod_indices = Vec::new();
    hair.append_lod(&mut lod, &mut lod_indices, 0.0008);
    assert!(!lod.is_empty(), "LOD stream is empty");
    assert!(
        lod.len() < full.len(),
        "LOD did not simplify: {} vs {} full vertices",
        lod.len(),
        full.len()
    );
    assert!(
        lod.len().is_multiple_of(FOLLOWERS_PER_GUIDE * 4),
        "LOD must keep whole follower sections: {}",
        lod.len()
    );
    assert!(lod_indices.len().is_multiple_of(6));
    assert!(
        lod_indices
            .iter()
            .all(|index| (*index as usize) < lod.len()),
        "LOD index out of range"
    );
    // Every LOD vertex is bit-identical (position, uv, RGB and AO alpha) to a
    // vertex of the full stream; AO therefore survives simplification.
    let full_set: std::collections::HashSet<[u32; 9]> = full.iter().map(key).collect();
    assert!(
        lod.iter().all(|vertex| full_set.contains(&key(vertex))),
        "LOD vertex differs from the full stream"
    );
    let alphas: Vec<f32> = lod.iter().map(|vertex| vertex.color[3]).collect();
    assert!(
        alphas.iter().all(|alpha| (0.15..=1.0).contains(alpha)),
        "LOD AO alpha outside [0.15, 1.0]"
    );
    assert!(
        alphas.iter().any(|alpha| *alpha < 0.8),
        "LOD stream lost the AO darkening"
    );
    assert!(lod.iter().all(|vertex| vertex.uv[0] == -7.0));
    // ao_strength = 0: the LOD stream carries flat alpha 1.0 and still simplifies.
    let no_ao_params = parameters
        .patched(&serde_json::json!({"ao_strength": 0.0}))
        .unwrap();
    let no_ao = build(&body, &no_ao_params);
    let mut lod_off = Vec::new();
    let mut lod_off_indices = Vec::new();
    no_ao.append_lod(&mut lod_off, &mut lod_off_indices, 0.0008);
    assert!(!lod_off.is_empty() && lod_off.len() < full.len());
    assert!(
        lod_off.iter().all(|vertex| vertex.color[3] == 1.0),
        "ao_strength = 0 must restore flat 1.0 in the LOD stream"
    );
    assert_ne!(lod_indices, full_indices);
}

#[test]
fn baby_hairs_add_short_hairline_guides() {
    let body = body();
    let base = custom(serde_json::json!({
        "style": "straight", "length_m": 0.40, "density": 0.36,
        "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
    }));
    let plain = build(&body, &base);
    let plain_rods = plain.system.rods().len();
    let plain_positions: Vec<_> = plain
        .system
        .rods()
        .iter()
        .map(|rod| rod.positions().to_vec())
        .collect();
    assert!(
        !base
            .patched(&serde_json::json!({"baby_hair_strength": 0.5}))
            .unwrap()
            .geometry_is_default()
    );
    let params = base
        .patched(&serde_json::json!({"baby_hair_strength": 0.5, "baby_hair_length_m": 0.028}))
        .unwrap();
    let baby = build(&body, &params);
    baby.verify(Mat4::IDENTITY).unwrap();
    assert_eq!(
        baby.system.rods().len() - plain_rods,
        24,
        "baby_hair_strength=0.5 must add round(0.5*48)=24 short guides"
    );
    let short: Vec<usize> = baby
        .system
        .rods()
        .iter()
        .enumerate()
        .filter(|(_, rod)| guide_arc(rod) < 0.055)
        .map(|(index, _)| index)
        .collect();
    assert!(
        short.len() >= 24,
        "expected 24 short hairline guides, got {}",
        short.len()
    );
    for index in &short {
        let rod = &baby.system.rods()[*index];
        let arc = guide_arc(rod);
        assert!(
            (0.012..=0.050).contains(&arc),
            "baby guide {index} arc {arc:.4} outside hairline range"
        );
        let root = baby.roots[*index];
        let at_hairline = root.z > 0.02 || root.x.abs() > 0.06 || root.y < 0.88;
        assert!(
            at_hairline,
            "baby guide {index} root not at hairline: {root:?}"
        );
    }
    // All baby guides are non-wrap and stay outside the body at rest.
    for (index, rod) in baby.system.rods().iter().enumerate() {
        if guide_arc(rod) < 0.055 {
            assert!(!baby.wrap_guides[index], "baby guide flagged as wrap");
            for point in rod.rest_positions().iter().skip(1) {
                let (signed, _) = baby.collider.signed_distance_closed(*point).unwrap();
                assert!(signed >= 0.001 - 1e-6, "baby clearance {signed:.6}");
            }
        }
    }
    // Deterministic rebuild.
    let again = build(&body, &params);
    assert_eq!(again.system.rods().len(), baby.system.rods().len());
    for (a, b) in again.system.rods().iter().zip(baby.system.rods().iter()) {
        assert_eq!(a.positions(), b.positions());
    }
    // Strength 0 ignores baby_hair_length_m: identical to the plain groom.
    let off = base
        .patched(&serde_json::json!({"baby_hair_strength": 0.0, "baby_hair_length_m": 0.045}))
        .unwrap();
    let off_hair = build(&body, &off);
    assert_eq!(off_hair.system.rods().len(), plain_rods);
    for (a, b) in off_hair.system.rods().iter().zip(plain_positions.iter()) {
        assert_eq!(a.positions(), b.as_slice());
    }
    // Appended vertices carry AO/colour for short guides too.
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    baby.append(&mut vertices, &mut indices);
    assert_eq!(
        vertices.len(),
        baby.system.rods().len() * 21 * FOLLOWERS_PER_GUIDE * 4
    );
    assert!(vertices.iter().all(|v| (0.15..=1.0).contains(&v.color[3])));
}

#[test]
#[allow(clippy::too_many_lines)]
fn gpu_scatter_carries_ao_gradient_and_wrap_darkening() {
    let body = body();
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let frame_rgb = |frame: &voxy_render::FiberSurfaceFrame| {
        [frame.u_red[3], frame.v_green[3], frame.w_blue[3]]
    };
    let canonical = build(&body, &HairParameters::default());
    let parameters = canonical.hair_parameters().clone();
    let frames = canonical.gpu_surface_frames();
    assert_eq!(frames.len(), canonical.system.rods().len() * 21);
    let default_base = hair_fibre_base_color(&parameters, 0, 0.0);
    for frame in frames.iter().step_by(311) {
        let rgb = frame_rgb(frame);
        for channel in 0..3 {
            assert!(
                (rgb[channel] - default_base[channel]).abs() < 1e-7,
                "canonical GPU base colour drifted: {rgb:?} vs {default_base:?}"
            );
        }
    }
    // Per-fibre AO travels in the exposure stream and equals the CPU formula.
    let input = canonical.gpu_surface_input().unwrap();
    assert_eq!(
        input.vertex_count() as usize,
        canonical.system.rods().len() * 21 * FOLLOWERS_PER_GUIDE * 4
    );
    let mut min_ao = f32::INFINITY;
    let mut max_ao = 0.0f32;
    for guide in [0usize, 40, 200, canonical.system.rods().len() - 1] {
        let root = canonical.system.rods()[guide].positions()[0].map(|x| x as f32);
        for node in [0usize, 7, 13, 20] {
            let t = node as f32 / 20.0;
            for fibre in [0usize, 7, 31, 59] {
                let follower = (guide * 21 + node) * FOLLOWERS_PER_GUIDE + fibre;
                let offset = canonical.render_offsets[guide][node * FOLLOWERS_PER_GUIDE + fibre];
                let expected =
                    hair_fibre_exposure(&parameters, guide, fibre, t, offset.length(), root);
                let actual = input.exposure_value(follower).unwrap();
                assert!(
                    (actual - expected).abs() < 1e-7,
                    "GPU exposure mismatch guide {guide} node {node} fibre {fibre}: {actual} vs {expected}"
                );
                min_ao = min_ao.min(actual);
                max_ao = max_ao.max(actual);
            }
        }
    }
    assert!(min_ao < 0.7, "GPU AO never darkens: {min_ao}");
    assert!(
        max_ao > 0.98,
        "GPU AO never reaches full exposure: {max_ao}"
    );
    // ao_strength = 0 disables AO in the GPU exposure stream too.
    let no_ao = build(&body, &custom(serde_json::json!({"ao_strength": 0.0})));
    let no_ao_input = no_ao.gpu_surface_input().unwrap();
    for follower in (0..no_ao_input.vertex_count() as usize / 4).step_by(997) {
        assert_eq!(no_ao_input.exposure_value(follower), Some(1.0));
    }
    // Ombre gradient: frame w-components carry root→tip lightening and match
    // `hair_fibre_base_color` at every sampled node.
    let ombre_params = HairParameters::from_file(preset_dir().join("brown-to-blonde-ombre.json"))
        .unwrap()
        .patched(&serde_json::json!({"density": 0.36, "baby_hair_strength": 0.0}))
        .unwrap();
    let ombre = build(&body, &ombre_params);
    let ombre_frames = ombre.gpu_surface_frames();
    let root_l = luma(frame_rgb(&ombre_frames[0]));
    let tip_l = luma(frame_rgb(&ombre_frames[20]));
    assert!(
        tip_l > root_l * 1.5,
        "GPU ombre frames lack root→tip gradient: root {root_l} tip {tip_l}"
    );
    for (guide, node) in [(0usize, 5usize), (13, 15), (30, 20)] {
        let expected = hair_fibre_base_color(&ombre_params, guide, node as f32 / 20.0);
        let actual = frame_rgb(&ombre_frames[guide * 21 + node]);
        for channel in 0..3 {
            assert!(
                (actual[channel] - expected[channel]).abs() < 1e-6,
                "GPU base colour mismatch at guide {guide} node {node}"
            );
        }
    }
    // Wrap-band darkening reaches both the GPU base colour and the CPU append RGB.
    let braid0 = HairParameters::from_file(preset_dir().join("braid.json"))
        .unwrap()
        .patched(&serde_json::json!({
            "density": 0.36, "baby_hair_strength": 0.0, "wrap_band_darkness": 0.0,
        }))
        .unwrap();
    let braid1 = braid0
        .patched(&serde_json::json!({"wrap_band_darkness": 0.9}))
        .unwrap();
    let hair0 = build(&body, &braid0);
    let hair1 = build(&body, &braid1);
    let wrap_guide = hair0
        .wrap_guides
        .iter()
        .position(|flag| *flag)
        .expect("braid must have wrap guides");
    assert!(hair1.wrap_guides[wrap_guide]);
    let expected_ratio = 1.0 - 0.35 * 0.9;
    let gpu0 = hair0.gpu_surface_frames();
    let gpu1 = hair1.gpu_surface_frames();
    let base0 = luma(frame_rgb(&gpu0[wrap_guide * 21 + 3]));
    let base1 = luma(frame_rgb(&gpu1[wrap_guide * 21 + 3]));
    assert!(
        (base1 / base0 - expected_ratio).abs() < 0.02,
        "GPU wrap base ratio {} vs {expected_ratio}",
        base1 / base0
    );
    let first_vertex = wrap_guide * 21 * FOLLOWERS_PER_GUIDE * 4;
    let mut v0 = Vec::new();
    let mut v1 = Vec::new();
    let mut i0 = Vec::new();
    let mut i1 = Vec::new();
    hair0.append(&mut v0, &mut i0);
    hair1.append(&mut v1, &mut i1);
    for channel in 0..3 {
        let ratio = v1[first_vertex].color[channel] / v0[first_vertex].color[channel];
        assert!(
            (ratio - expected_ratio).abs() < 1e-4,
            "CPU wrap channel {channel} ratio {ratio} vs {expected_ratio}"
        );
    }
    // Non-wrap guides are unaffected by wrap_band_darkness.
    let regular_guide = hair0
        .wrap_guides
        .iter()
        .position(|flag| !*flag)
        .expect("braid must have regular guides");
    let regular_vertex = regular_guide * 21 * FOLLOWERS_PER_GUIDE * 4;
    assert_eq!(v0[regular_vertex].color, v1[regular_vertex].color);
}
