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
    // With default self_shadow_strength = 1.0 the sampled non-flyaway fibres
    // carry directional occlusion, so the sampled maximum stays below 1.0.
    assert!(
        max_ao > 0.85,
        "GPU AO never reaches high exposure: {max_ao}"
    );
    // self_shadow_strength = 0: GPU exposure equals the legacy round-30 AO
    // (which reaches > 0.98 on lit fibres) and the default differs on the
    // back/shadow side.
    let legacy = build(
        &body,
        &custom(serde_json::json!({"self_shadow_strength": 0.0})),
    );
    let legacy_parameters = legacy.hair_parameters().clone();
    let legacy_input = legacy.gpu_surface_input().unwrap();
    let mut legacy_max = 0.0f32;
    let mut self_shadow_delta = 0.0f32;
    for guide in [0usize, 40, 200] {
        let root = legacy.system.rods()[guide].positions()[0].map(|x| x as f32);
        for node in [0usize, 7, 13, 20] {
            let t = node as f32 / 20.0;
            for fibre in [0usize, 7, 31, 59] {
                let follower = (guide * 21 + node) * FOLLOWERS_PER_GUIDE + fibre;
                let offset = legacy.render_offsets[guide][node * FOLLOWERS_PER_GUIDE + fibre];
                let expected =
                    hair_fibre_exposure(&legacy_parameters, guide, fibre, t, offset.length(), root);
                let actual = legacy_input.exposure_value(follower).unwrap();
                assert!(
                    (actual - expected).abs() < 1e-7,
                    "legacy GPU exposure mismatch: {actual} vs {expected}"
                );
                legacy_max = legacy_max.max(actual);
                let default_actual = input.exposure_value(follower).unwrap();
                self_shadow_delta = self_shadow_delta.max((actual - default_actual).abs());
            }
        }
    }
    assert!(
        legacy_max > 0.98,
        "self_shadow_strength=0 must reproduce legacy full exposure: {legacy_max}"
    );
    assert!(
        self_shadow_delta > 0.02,
        "default self-shadow did not change GPU exposure: delta {self_shadow_delta}"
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

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "end-to-end hairline/wispy-baby-hair assertions share one fixture"
)]
fn hairline_shaping_controls_and_wispy_baby_hairs() {
    let body = body();
    let defaults = HairParameters::default();
    assert!(defaults.geometry_is_default());
    let base = serde_json::json!({
        "style": "straight", "length_m": 0.40, "density": 0.60,
        "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
        "baby_hair_strength": 0.0,
    });
    let with = |patch: serde_json::Value| -> HairParameters {
        let mut merged = base.clone();
        for (key, value) in patch.as_object().unwrap() {
            merged[key] = value.clone();
        }
        custom(merged)
    };
    // Widow's peak: a strong peak lowers the centre front hairline and adds
    // lower centre-front roots; a receded centre removes them.
    let receded = with(serde_json::json!({"widow_peak": 0.15}));
    let peaked = with(serde_json::json!({"widow_peak": 1.0}));
    let hair_receded = build(&body, &receded);
    let hair_peaked = build(&body, &peaked);
    assert_ne!(
        hair_receded.roots, hair_peaked.roots,
        "widow_peak did not change scalp follicles"
    );
    let centre_front = |hair: &FemaleHair| -> usize {
        hair.roots
            .iter()
            .filter(|r| r.x.abs() < 0.040 && r.z > 0.080 && r.y < 0.782)
            .count()
    };
    let low_receded = centre_front(&hair_receded);
    let low_peaked = centre_front(&hair_peaked);
    assert!(
        low_peaked > low_receded,
        "widow peak should add lower centre-front roots: receded {low_receded} peaked {low_peaked}"
    );
    // Hairline irregularity: changes follicle placement, deterministic, and
    // wispier baby hairs (per-guide length variation).
    let smooth = with(serde_json::json!({"hairline_irregularity": 0.0}));
    let rough = with(serde_json::json!({"hairline_irregularity": 0.85}));
    let hair_smooth = build(&body, &smooth);
    let hair_rough = build(&body, &rough);
    assert_ne!(hair_smooth.roots, hair_rough.roots);
    let hair_rough_again = build(&body, &rough);
    assert_eq!(hair_rough.roots, hair_rough_again.roots);
    let baby = with(serde_json::json!({
        "density": 0.45,
        "hairline_irregularity": 0.75,
        "baby_hair_strength": 0.5,
        "baby_hair_length_m": 0.030,
    }));
    let hair_baby = build(&body, &baby);
    hair_baby.verify(Mat4::IDENTITY).unwrap();
    let baby_arcs: Vec<f32> = hair_baby
        .system
        .rods()
        .iter()
        .zip(&hair_baby.wrap_guides)
        .filter(|(_, wrap)| !**wrap)
        .filter(|(rod, _)| guide_arc(rod) < 0.056)
        .map(|(rod, _)| guide_arc(rod) as f32)
        .collect();
    assert!(
        baby_arcs.len() >= 20,
        "expected 24 wispy baby guides, got {}",
        baby_arcs.len()
    );
    let min_arc = baby_arcs.iter().copied().fold(f32::INFINITY, f32::min);
    let max_arc = baby_arcs.iter().copied().fold(0.0f32, f32::max);
    assert!(
        max_arc > min_arc * 1.25,
        "baby hairs not wispy (lengths {min_arc:.4}..{max_arc:.4})"
    );
    assert!(
        baby_arcs.iter().all(|arc| (0.014..=0.052).contains(arc)),
        "baby hair arcs outside bounded range: {min_arc}..{max_arc}"
    );
    for (rod, _) in hair_baby
        .system
        .rods()
        .iter()
        .zip(&hair_baby.wrap_guides)
        .filter(|(_, wrap)| !**wrap)
    {
        if guide_arc(rod) < 0.056 {
            for point in rod.rest_positions().iter().skip(1) {
                let (signed, _) = hair_baby.collider.signed_distance_closed(*point).unwrap();
                assert!(signed >= 0.001 - 1e-6, "wispy baby clearance {signed:.6}");
            }
        }
    }
    // Part width: wider part excludes more roots along the part line.
    let base_part = serde_json::json!({
        "style": "straight", "length_m": 0.40, "density": 0.70,
        "fringe_length_m": 0.0, "layering": 0.0, "volume_lift": 0.0,
        "parting": "left", "parting_depth": 0.85, "baby_hair_strength": 0.0,
    });
    let part_with = |width: f32| -> HairParameters {
        let mut merged = base_part.clone();
        merged["part_width"] = serde_json::json!(width);
        custom(merged)
    };
    let narrow_part = build(&body, &part_with(0.0));
    let wide_part = build(&body, &part_with(1.0));
    assert_ne!(narrow_part.roots, wide_part.roots);
    let near_part = |hair: &FemaleHair| -> usize {
        hair.roots
            .iter()
            .filter(|r| r.z > 0.030 && (r.x - 0.022).abs() < 0.006)
            .count()
    };
    let narrow_count = near_part(&narrow_part);
    let wide_count = near_part(&wide_part);
    assert!(
        wide_count < narrow_count,
        "wider part did not remove roots: narrow {narrow_count} wide {wide_count}"
    );
    // Defaults stay exact canonical geometry values.
    assert!(
        defaults
            .patched(&serde_json::json!({"widow_peak": 0.5, "hairline_irregularity": 0.0, "part_width": 0.5}))
            .unwrap()
            .geometry_is_default()
    );
}

fn append_vertices(hair: &FemaleHair) -> Vec<voxy_render::SceneVertex> {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    hair.append(&mut vertices, &mut indices);
    vertices
}

fn guide_node_range(guide: usize, node: usize) -> std::ops::Range<usize> {
    let stride = FOLLOWERS_PER_GUIDE * 4;
    let start = guide * 21 * stride + node * stride;
    start..start + stride
}

#[test]
fn photoreal_colour_and_ao_reach_the_vertex_stream() {
    let body = body();
    let luma = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let mean_rgb = |vertices: &[voxy_render::SceneVertex], range: std::ops::Range<usize>| {
        let mut sum = [0.0f32; 3];
        for vertex in &vertices[range.clone()] {
            for c in 0..3 {
                sum[c] += vertex.color[c];
            }
        }
        let n = range.len() as f32;
        [sum[0] / n, sum[1] / n, sum[2] / n]
    };
    let mean_alpha = |vertices: &[voxy_render::SceneVertex], range: std::ops::Range<usize>| {
        vertices[range].iter().map(|v| v.color[3]).sum::<f32>() / (FOLLOWERS_PER_GUIDE * 4) as f32
    };

    // Default canonical groom: AO is active (not flat 1.0), root darker than tip,
    // bounded and deterministic.
    let canonical = build(&body, &HairParameters::default());
    let first = append_vertices(&canonical);
    let second = append_vertices(&canonical);
    assert_eq!(first.len(), second.len());
    assert_eq!(
        first.len(),
        canonical.system.rods().len() * 21 * FOLLOWERS_PER_GUIDE * 4
    );
    for guide in [0usize, 17, 91] {
        for (a, b) in first
            .iter()
            .zip(&second)
            .skip(guide * 21 * FOLLOWERS_PER_GUIDE * 4)
            .take(21 * FOLLOWERS_PER_GUIDE * 4)
        {
            assert_eq!(a.color, b.color, "AO/colour must be deterministic");
        }
    }
    let alphas: Vec<f32> = first.iter().map(|v| v.color[3]).collect();
    assert!(
        alphas.iter().all(|a| (0.15..=1.0).contains(a)),
        "canonical AO outside [0.15, 1.0]"
    );
    let min_alpha = alphas.iter().copied().fold(f32::INFINITY, f32::min);
    let max_alpha = alphas.iter().copied().fold(0.0f32, f32::max);
    assert!(
        min_alpha < 0.7,
        "canonical AO has no dark roots/undersides: {min_alpha}"
    );
    assert!(
        max_alpha > 0.98,
        "canonical AO never reaches full exposure: {max_alpha}"
    );
    for guide in [0usize, 40, 200] {
        let root_alpha = mean_alpha(&first, guide_node_range(guide, 0));
        let tip_alpha = mean_alpha(&first, guide_node_range(guide, 20));
        assert!(
            root_alpha < tip_alpha,
            "guide {guide}: root AO {root_alpha} not darker than tip AO {tip_alpha}"
        );
    }

    // ao_strength = 0 disables AO exactly and leaves RGB bit-identical.
    let no_ao = build(&body, &custom(serde_json::json!({"ao_strength": 0.0})));
    assert!(no_ao.hair_parameters().geometry_is_default());
    let no_ao_vertices = append_vertices(&no_ao);
    assert!(no_ao_vertices.iter().all(|v| v.color[3] == 1.0));
    for (a, b) in first.iter().zip(&no_ao_vertices) {
        assert_eq!(a.position, b.position, "AO controls changed geometry");
        assert_eq!(a.color[..3], b.color[..3], "AO controls changed RGB");
    }

    // Ombre preset: root darker than tip in RGB and AO, tips much lighter.
    let ombre_params =
        HairParameters::from_file(preset_dir().join("brown-to-blonde-ombre.json")).unwrap();
    let ombre = build(&body, &ombre_params);
    let ombre_vertices = append_vertices(&ombre);
    let mut root_l = 0.0;
    let mut tip_l = 0.0;
    let mut count = 0usize;
    for guide in (0..ombre.system.rods().len()).step_by(7) {
        root_l += luma(mean_rgb(&ombre_vertices, guide_node_range(guide, 0)));
        tip_l += luma(mean_rgb(&ombre_vertices, guide_node_range(guide, 20)));
        count += 1;
    }
    root_l /= count as f32;
    tip_l /= count as f32;
    assert!(
        tip_l > root_l * 2.0,
        "ombre tips not lighter than roots: root {root_l} tip {tip_l}"
    );
    let ombre_alphas: Vec<f32> = ombre_vertices.iter().map(|v| v.color[3]).collect();
    assert!(ombre_alphas.iter().all(|a| (0.15..=1.0).contains(a)));
    assert!(ombre_vertices.iter().any(|v| v.color[3] < 0.8));

    // Salt-and-pepper: grey fraction increases toward the tips.
    let pepper = HairParameters::from_file(preset_dir().join("salt-and-pepper.json")).unwrap();
    let pepper_tip = crate::hair_parameters::hair_fibre_pigment(&pepper, 3, 5, 1.0);
    let pepper_root = crate::hair_parameters::hair_fibre_pigment(&pepper, 3, 5, 0.0);
    assert!(
        pepper_tip[2] > pepper_root[2] + 0.2,
        "salt-and-pepper grey does not increase toward tips"
    );
}
