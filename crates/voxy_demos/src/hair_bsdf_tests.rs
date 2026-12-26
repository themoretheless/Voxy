//! CPU reference and Metal GPU consistency tests for the hair BSDF.
//!
//! Split from `hair_bsdf.rs` to keep both files below the 1500-line limit.
use super::*;

fn vec3(v: [f32; 3]) -> Vec3 {
    Vec3::from_array(v)
}

#[test]
fn pigment_inversion_recovers_published_presets() {
    // (name, eumelanin, pheomelanin, gray, expected inverted E, P, tolerance)
    let presets = [
        ("default-brown", 0.80, 0.20, 0.0, 0.80, 0.20, 2e-3),
        ("jet-black", 0.97, 0.05, 0.0, 0.97, 0.05, 2e-2),
        ("chestnut", 0.62, 0.42, 0.0, 0.62, 0.42, 2e-2),
        ("copper-red", 0.28, 0.85, 0.0, 0.28, 0.85, 2e-2),
        ("honey-blonde", 0.25, 0.42, 0.0, 0.25, 0.42, 2e-2),
        ("ash-blonde", 0.16, 0.10, 0.0, 0.16, 0.10, 2e-2),
    ];
    for (name, e, p, gray, expect_e, expect_p, tol) in presets {
        let colour = pigment_contract_colour(e, p, gray);
        let [got_e, got_p] = pigment_from_fibre_colour(colour);
        assert!(
            (got_e - expect_e).abs() < tol && (got_p - expect_p).abs() < tol,
            "{name}: colour {colour:?} -> E {got_e} P {got_p}, expected {expect_e} {expect_p}"
        );
    }
    // Shade multipliers from the canonical groom stay within pigment bounds.
    for shade in [0.8, 0.84, 0.88, 0.92, 0.96, 1.0, 1.04] {
        let c = vec3(HAIR_CANONICAL) * shade;
        let [e, p] = pigment_from_fibre_colour(c.to_array());
        assert!((0.6..=1.0).contains(&e), "shade {shade}: E {e}");
        assert!((0.0..=0.4).contains(&p), "shade {shade}: P {p}");
    }
    // Any neutral/grey fibre colour clamps to a valid pigment pair.
    for colour in [[0.2, 0.2, 0.21], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]] {
        let [e, p] = pigment_from_fibre_colour(colour);
        assert!(e.is_finite() && p.is_finite());
        assert!((0.0..=1.0).contains(&e) && (0.0..=1.0).contains(&p));
    }
}

#[test]
fn melanin_absorption_matches_reference_and_spectral_order() {
    for (eu, ph) in [(0.0, 0.0), (1.0, 0.5), (8.0, 1.0), (2.8, 4.25), (10.0, 0.0)] {
        let expected = voxy_render::hair_melanin_absorption_sigma_a(eu, ph);
        let actual = melanin_sigma_a(eu, ph);
        for c in 0..3 {
            assert!((expected[c] - actual[c]).abs() < 1e-6);
        }
        if eu > 0.0 {
            assert!(actual[0] <= actual[1] && actual[1] <= actual[2]);
        }
    }
    // More eumelanin darkens all channels; pheomelanin keeps red brighter
    // relative to blue than eumelanin does.
    let light = melanin_sigma_a(1.0, 0.0);
    let dark = melanin_sigma_a(10.0, 0.0);
    assert!(dark[0] > light[0] && dark[2] > light[2]);
    let eu_col = melanin_sigma_a(5.0, 0.0);
    let ph_col = melanin_sigma_a(0.0, 5.0);
    assert!(ph_col[2] / ph_col[0] > eu_col[2] / eu_col[0]);
}

#[test]
fn longitudinal_and_azimuthal_lobes_match_cpu_references() {
    for tilt in [-0.052, -0.03, 0.0, 0.04] {
        for beta in [0.05, 0.155, 0.3, 0.5] {
            for step in -20..=20 {
                let theta_h = step as f32 * 0.05;
                let expected =
                    crate::female_hair::marschner_longitudinal_lobes(theta_h, tilt, beta);
                let actual = longitudinal_lobes(theta_h, tilt, beta);
                for lobe in 0..3 {
                    assert!(
                        (expected[lobe] - actual[lobe]).abs() < 1e-6,
                        "tilt {tilt} beta {beta} theta {theta_h}: {expected:?} vs {actual:?}"
                    );
                }
            }
        }
    }
    // Peak ordering: each lobe peaks at its own centre (R at 2*alpha,
    // TT at -alpha, TRT at -3*alpha); R at its centre dominates the R lobe.
    let alpha = HAIR_CUTICLE_TILT;
    let r = longitudinal_lobes(2.0 * alpha, alpha, 0.155);
    let tt = longitudinal_lobes(-alpha, alpha, 0.155);
    let trt = longitudinal_lobes(-3.0 * alpha, alpha, 0.155);
    let off = 0.2;
    assert!(r[0] > longitudinal_lobes(2.0 * alpha + off, alpha, 0.155)[0]);
    assert!(tt[1] > longitudinal_lobes(-alpha + off, alpha, 0.155)[1]);
    assert!(trt[2] > longitudinal_lobes(-3.0 * alpha + off, alpha, 0.155)[2]);
    // R and TT peaks are separated; TRT peaks on the far side of TT.
    assert!(r[0] > longitudinal_lobes(-alpha, alpha, 0.155)[0]);
    assert!(trt[2] > longitudinal_lobes(-alpha, alpha, 0.155)[2]);
    // TT is the narrowest lobe and TRT the broadest.
    let off = 0.05;
    let r_off = longitudinal_lobes(2.0 * alpha + off, alpha, 0.155)[0];
    let tt_off = longitudinal_lobes(-alpha + off, alpha, 0.155)[1];
    let trt_off = longitudinal_lobes(-3.0 * alpha + off, alpha, 0.155)[2];
    assert!(tt_off / tt[1] < r_off / r[0] && r_off / r[0] < trt_off / trt[2]);

    for beta in [0.05, 0.235, 0.6, 1.0] {
        for step in 0..=64 {
            let c = -1.0 + step as f32 / 32.0;
            let expected = voxy_render::marschner_azimuthal_scattering_n(c, beta);
            let actual = azimuthal_n(c, beta);
            for lobe in 0..3 {
                assert!((expected[lobe] - actual[lobe]).abs() < 1e-5);
            }
        }
        // R peaks at c = 1 (Delta phi = 0), TT at c = 0 (backscatter),
        // TRT at |c| = 0.5 (Delta phi ~ 120 deg).
        assert!(azimuthal_n(1.0, beta)[0] >= azimuthal_n(0.0, beta)[0]);
        assert!(azimuthal_n(0.0, beta)[1] >= azimuthal_n(1.0, beta)[1]);
        assert!(azimuthal_n(0.5, beta)[2] >= azimuthal_n(0.0, beta)[2]);
    }
}

#[test]
fn glint_dual_scattering_and_fresnel_match_references() {
    for ratio in [0.55, 0.7, 0.84, 0.95, 1.0] {
        for step in -16..=16 {
            let phi = step as f32 * 0.125;
            let expected = crate::female_hair::elliptical_fiber_eccentricity_glint(phi, ratio);
            let actual = eccentricity_glint(phi, ratio);
            assert!((expected - actual).abs() < 1e-6);
        }
    }
    // Elliptical fibre glints at phi = 0 and is neutral for a round fibre.
    assert!(eccentricity_glint(0.0, 0.84) > eccentricity_glint(0.0, 1.0));
    assert!((eccentricity_glint(0.0, 1.0) - 1.0).abs() < 1e-6);
    assert!((eccentricity_glint(std::f32::consts::FRAC_PI_4, 0.84) - 1.0).abs() < 1e-5);

    for (a_f, density, depth) in [
        (0.82, 0.75, 0.0),
        (0.82, 0.75, 1.0),
        (0.82, 0.75, 3.15),
        (0.82, 0.75, 10.0),
        (0.5, 1.2, 4.0),
        (0.0, 1.0, 4.0),
    ] {
        let expected = voxy_render::dual_scattering_hair_attenuation(a_f, density, depth);
        let actual = dual_scattering(a_f, density, depth);
        assert!((expected - actual).abs() < 1e-6);
    }
    assert_eq!(dual_scattering(0.82, 0.75, 0.0), 1.0);
    let shallow = dual_scattering(0.82, 0.75, 1.0);
    let deep = dual_scattering(0.82, 0.75, 10.0);
    assert!(shallow > deep && deep >= 0.0);

    // Fresnel: F0 at normal incidence, monotone to 1 as incidence grazes.
    assert!((fresnel(1.0) - HAIR_F0).abs() < 1e-6);
    assert!(fresnel(0.0) > 0.99);
    let mut prior = 0.0;
    for step in 0..=20 {
        // Iterate from normal incidence (c = 1) toward grazing (c = 0).
        let c = 1.0 - step as f32 / 20.0;
        let f = fresnel(c);
        assert!((0.0..=1.0).contains(&f) && f >= prior - 1e-6);
        prior = f;
    }
}

#[test]
fn assembled_shading_orders_pigment_geometry_and_exposure() {
    let light = [-0.4, 0.7, 0.6];
    let view = [0.0, 0.0, 1.0];
    let normal = [0.0, 0.0, 1.0];
    // A strand perpendicular to the half vector receives the R-lobe sheen.
    let tangent = [1.0, 0.2, 0.0];
    let presets = [
        ("jet-black", 0.97, 0.05, 0.0),
        ("default-brown", 0.80, 0.20, 0.0),
        ("honey-blonde", 0.25, 0.42, 0.0),
        ("ash-blonde", 0.16, 0.10, 0.0),
    ];
    let mut luma = Vec::new();
    for (name, e, p, gray) in presets {
        let colour = pigment_contract_colour(e, p, gray);
        let out = shade(tangent, normal, light, view, colour, 1.0, 0.5);
        assert!(
            out.iter()
                .all(|c| c.is_finite() && (0.0..=0.98).contains(c)),
            "{name}: {out:?}"
        );
        luma.push((name, 0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2]));
    }
    // Brighter pigments stay brighter in the assembled response.
    assert!(
        luma[3].1 > luma[2].1 && luma[2].1 > luma[1].1 && luma[1].1 > luma[0].1,
        "{luma:?}"
    );

    // Red hair keeps a larger red/green ratio than brown under diffuse +
    // ambient dominated geometry (vertical strand, light from above-front).
    let red = pigment_contract_colour(0.28, 0.85, 0.0);
    let brown = pigment_contract_colour(0.80, 0.20, 0.0);
    let vertical = [0.0, -1.0, 0.0];
    let red_out = shade(vertical, normal, light, view, red, 1.0, 0.5);
    let brown_out = shade(vertical, normal, light, view, brown, 1.0, 0.5);
    assert!(red_out[0] / red_out[1] > 1.15 * brown_out[0] / brown_out[1]);

    // Exposure/AO scales the response monotonically and zero exposure is black.
    let colour = pigment_contract_colour(0.8, 0.2, 0.0);
    let dark = shade(tangent, normal, light, view, colour, 0.25, 0.5);
    let mid = shade(tangent, normal, light, view, colour, 0.6, 0.5);
    let full = shade(tangent, normal, light, view, colour, 1.0, 0.5);
    assert!(dark.iter().sum::<f32>() < mid.iter().sum::<f32>());
    assert!(mid.iter().sum::<f32>() < full.iter().sum::<f32>());
    assert_eq!(
        shade(tangent, normal, light, view, colour, 0.0, 0.5),
        [0.0; 3]
    );

    // Deterministic and within bounds across a sweep of geometries and
    // highlight-heavy orientations (no plastic white clipping).
    let mut peak: f32 = 0.0;
    for t in -4..=4 {
        for n in -2..=2 {
            for arc in [0.0, 0.33, 0.75, 1.0] {
                let out = shade(
                    [t as f32 * 0.25, 1.0 - 0.1 * n as f32, 0.2],
                    [n as f32 * 0.3, 0.2, 1.0],
                    light,
                    view,
                    colour,
                    if (t + n) % 2 == 0 { 1.0 } else { 0.7 },
                    arc,
                );
                assert!(
                    out.iter()
                        .all(|c| c.is_finite() && (0.0..=0.98).contains(c))
                );
                peak = peak.max(out.iter().copied().fold(0.0, f32::max));
                let again = shade(
                    [t as f32 * 0.25, 1.0 - 0.1 * n as f32, 0.2],
                    [n as f32 * 0.3, 0.2, 1.0],
                    light,
                    view,
                    colour,
                    if (t + n) % 2 == 0 { 1.0 } else { 0.7 },
                    arc,
                );
                assert_eq!(out, again);
            }
        }
    }
    assert!(peak > 0.08, "BSDF must produce a visible response: {peak}");
    assert!(
        peak < 0.98,
        "soft shoulder must keep highlights off white: {peak}"
    );
}

#[test]
fn component_profiles_and_shoulder_are_bounded() {
    // Kajiya-Kay response: 1.0 perpendicular to the light, 0.25 along it.
    assert!((kajiya_diffuse(1.0) - 1.0).abs() < 1e-6);
    assert!((kajiya_diffuse(0.0) - 0.25).abs() < 1e-6);
    // Soft shoulder is identity below the start, monotone, and asymptotic.
    for v in [0.0, 0.1, 0.42, 0.6, 1.0, 2.0, 10.0, 1e4] {
        let out = tone_shoulder([v, v, v]);
        assert!(
            out.iter()
                .all(|c| c.is_finite() && (0.0..=0.98).contains(c))
        );
    }
    assert_eq!(tone_shoulder([0.2, 0.3, 0.42]), [0.2, 0.3, 0.42]);
    assert!(tone_shoulder([0.6, 0.6, 0.6])[0] < 0.6);
    assert!(tone_shoulder([1.0, 1.0, 1.0])[0] < 1.0);
    assert!(tone_shoulder([10.0, 10.0, 10.0])[0] <= 0.98);
    // Hash stays in [0, 1) and changes with the fibre seed.
    for i in 0..64 {
        let h = hash31([i as f32 * 0.37, i as f32 * 0.81 + 0.3, 0.5]);
        assert!((0.0..=1.0).contains(&h));
    }
    assert_ne!(hash31([0.1, 0.2, 0.3]), hash31([0.3, 0.2, 0.1]));
    // Unit normalisation is safe for degenerate inputs.
    let degenerate = bsdf_eval(
        [0.0; 3],
        [0.0; 3],
        [0.0; 3],
        [0.0; 3],
        [0.055, 0.022, 0.009],
        1.0,
        -0.052,
        0.155,
        0.235,
        0.84,
    );
    assert!(degenerate.iter().all(|c| c.is_finite()));
}

/// Evaluates the real WGSL module on the GPU and compares it against this
/// Rust mirror. Skips when no GPU adapter is available.
struct Probe {
    source: String,
    expected: Vec<f32>,
    sources: Vec<String>,
}
impl Probe {
    fn new() -> Self {
        Self {
            source: String::new(),
            expected: Vec::new(),
            sources: Vec::new(),
        }
    }
    fn scalar(&mut self, wgsl: &str, cpu: f32, tol: f32) {
        let index = self.expected.len() / 2;
        let _ = writeln!(self.source, "out[{index}]=f32({wgsl});");
        self.sources.push(wgsl.to_owned());
        self.expected.push(cpu);
        self.expected.push(tol);
    }
    fn vector(&mut self, wgsl: &str, cpu: [f32; 3], tol: f32) {
        for c in 0..3 {
            let index = self.expected.len() / 2;
            let _ = writeln!(self.source, "out[{index}]=({wgsl})[{c}];");
            self.sources.push(wgsl.to_owned());
            self.expected.push(cpu[c]);
            self.expected.push(tol);
        }
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "single table-driven GPU probe for every BSDF component"
)]
fn wgsl_bsdf_matches_cpu_reference_on_gpu() {
    let mut probe = Probe::new();

    for (e, p) in [
        (0.8, 0.2),
        (0.97, 0.05),
        (0.28, 0.85),
        (0.16, 0.10),
        (0.25, 0.42),
        (0.5, 0.15),
    ] {
        let colour = pigment_contract_colour(e, p, 0.0);
        let v = format!(
            "hair_pigment_from_colour(vec3<f32>({:.6},{:.6},{:.6}))",
            colour[0], colour[1], colour[2]
        );
        let cpu = pigment_from_fibre_colour(colour);
        probe.scalar(&format!("{v}.x"), cpu[0], 5e-4);
        probe.scalar(&format!("{v}.y"), cpu[1], 5e-4);
    }
    for (eu, ph) in [(4.8, 1.0), (9.7, 0.25), (2.8, 4.25), (0.0, 0.0)] {
        let v = format!("hair_melanin_sigma_a({eu},{ph})");
        probe.vector(&v, melanin_sigma_a(eu, ph), 5e-5);
    }
    for (theta_h, tilt, beta) in [
        (-0.104, -0.052, 0.155),
        (0.052, -0.052, 0.155),
        (0.156, -0.052, 0.155),
        (0.37, -0.04, 0.08),
        (-0.5, 0.03, 0.4),
    ] {
        let v = format!("hair_longitudinal_lobes({theta_h},{tilt},{beta})");
        probe.vector(&v, longitudinal_lobes(theta_h, tilt, beta), 2e-5);
    }
    for (c, beta) in [
        (0.0, 0.235),
        (0.25, 0.235),
        (0.5, 0.235),
        (1.0, 0.235),
        (0.7, 0.08),
        (0.3, 0.7),
    ] {
        let v = format!("hair_azimuthal_n({c},{beta})");
        probe.vector(&v, azimuthal_n(c, beta), 2e-5);
    }
    for c in [0.0, 0.25, 0.5, 0.75, 0.95, 1.0] {
        let v = format!("hair_fresnel({c})");
        probe.scalar(&v, fresnel(c), 2e-6);
    }
    for (phi, ratio) in [
        (0.0, 0.84),
        (0.4, 0.84),
        (0.785, 0.84),
        (1.2, 0.7),
        (0.0, 1.0),
    ] {
        let v = format!("hair_eccentricity_glint({phi},{ratio})");
        probe.scalar(&v, eccentricity_glint(phi, ratio), 2e-5);
    }
    for (a_f, density, depth) in [
        (0.82, 0.75, 3.15),
        (0.82, 0.75, 1.0),
        (0.82, 0.75, 9.0),
        (0.5, 1.2, 4.0),
    ] {
        let v = format!("hair_dual_scattering({a_f},{density},{depth})");
        probe.scalar(&v, dual_scattering(a_f, density, depth), 5e-5);
    }
    for v in [0.0, 0.25, 0.5, 1.0, 2.0, 5.0] {
        let expr = format!("hair_tone_shoulder(vec3<f32>({v}))");
        probe.vector(&expr, tone_shoulder([v, v, v]), 2e-5);
    }

    // Assembled BSDF at explicit fibre parameters and per-fibre variation.
    let geo = [
        (
            [1.0, 0.2, 0.0],
            [0.0, 0.0, 1.0],
            1.0,
            -0.052,
            0.155,
            0.235,
            0.84,
        ),
        (
            [0.0, -1.0, 0.0],
            [0.0, 0.3, 0.95],
            1.0,
            -0.04,
            0.12,
            0.2,
            0.8,
        ),
        ([0.2, 0.9, 0.3], [0.3, 0.2, 0.9], 0.7, -0.06, 0.18, 0.3, 0.9),
        (
            [-0.3, 0.5, -0.8],
            [0.1, 0.6, 0.7],
            1.0,
            -0.03,
            0.1,
            0.15,
            0.75,
        ),
    ];
    let light = [-0.4f32, 0.7, 0.6];
    let view = [0.0f32, 0.0, 1.0];
    for (gi, (t, n, ao, tilt, bl, bn, aspect)) in geo.iter().enumerate() {
        for (pi, colour) in [
            pigment_contract_colour(0.8, 0.2, 0.0),
            pigment_contract_colour(0.28, 0.85, 0.0),
            pigment_contract_colour(0.16, 0.10, 0.0),
        ]
        .into_iter()
        .enumerate()
        {
            let eval_expr = format!(
                "hair_bsdf_eval(vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({:.6},{:.6},{:.6}),{}, {}, {}, {}, {})",
                t[0],
                t[1],
                t[2],
                n[0],
                n[1],
                n[2],
                light[0],
                light[1],
                light[2],
                view[0],
                view[1],
                view[2],
                colour[0],
                colour[1],
                colour[2],
                ao,
                tilt,
                bl,
                bn,
                aspect
            );
            let cpu = bsdf_eval(*t, *n, light, view, colour, *ao, *tilt, *bl, *bn, *aspect);
            probe.vector(&eval_expr, cpu, 5e-3);
            let arc = 0.31 + 0.17 * gi as f32 + 0.11 * pi as f32;
            let shade_expr = format!(
                "hair_shade(vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({:.6},{:.6},{:.6}),{}, {})",
                t[0],
                t[1],
                t[2],
                n[0],
                n[1],
                n[2],
                light[0],
                light[1],
                light[2],
                view[0],
                view[1],
                view[2],
                colour[0],
                colour[1],
                colour[2],
                ao,
                arc
            );
            let cpu_shade = shade(*t, *n, light, view, colour, *ao, arc);
            probe.vector(&shade_expr, cpu_shade, 5e-3);
        }
    }

    let source = format!(
        "{}\n@group(0) @binding(0) var<storage, read_write> out: array<f32>;\n@compute @workgroup_size(1) fn main() {{\n{}\n}}\n",
        include_str!("hair_bsdf.wgsl"),
        probe.source
    );
    let Some(actual) = run_gpu_probe(&source, probe.expected.len() / 2) else {
        eprintln!("no GPU adapter; skipped WGSL hair BSDF consistency");
        return;
    };
    let outputs = probe.expected.len() / 2;
    let mut worst = 0.0f32;
    let mut worst_source = String::new();
    for (i, chunk) in probe.expected.chunks_exact(2).enumerate() {
        let expected = chunk[0];
        let tol = chunk[1];
        let got = actual[i];
        let error = (got - expected).abs();
        let scaled = error / expected.abs().max(1.0);
        if scaled > worst {
            worst = scaled;
            worst_source = format!("{} expected {expected} got {got}", probe.sources[i]);
        }
        assert!(
            got.is_finite() && scaled <= tol,
            "WGSL vs CPU mismatch at {i} ({}): expected {expected}, got {got}, error {error} > tol {tol}",
            probe.sources[i]
        );
    }
    eprintln!(
        "hair BSDF WGSL/CPU consistency: {outputs} outputs, worst relative error {worst:.2e} ({worst_source})"
    );
}

fn bytemuck_cast(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_ne_bytes(c.try_into().expect("four bytes")))
        .collect()
}

/// Compiles `source` (a full WGSL module with a `main` compute entry writing to
/// `out: array<f32>`) and returns the evaluated outputs, or `None` without a
/// GPU adapter.
fn run_gpu_probe(source: &str, outputs: usize) -> Option<Vec<f32>> {
    use wgpu::util::DeviceExt;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("hair BSDF consistency"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("hair BSDF consistency"),
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let size = (outputs * 4) as u64;
    let storage = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("hair BSDF outputs"),
        contents: &vec![0u8; outputs * 4],
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hair BSDF readback"),
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("hair BSDF bind"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: storage.as_entire_binding(),
        }],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&storage, 0, &readback, 0, size);
    queue.submit([encoder.finish()]);
    readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("GPU poll for hair BSDF consistency");
    let data = readback
        .slice(..)
        .get_mapped_range()
        .expect("map hair BSDF");
    let actual: Vec<f32> = bytemuck_cast(&data);
    drop(data);
    readback.unmap();
    Some(actual)
}

fn assert_outputs_match(probe: &Probe, actual: &[f32], label: &str) {
    let mut worst = 0.0f32;
    let mut worst_source = String::new();
    for (i, chunk) in probe.expected.chunks_exact(2).enumerate() {
        let expected = chunk[0];
        let tol = chunk[1];
        let got = actual[i];
        let error = (got - expected).abs();
        let scaled = error / expected.abs().max(1.0);
        if scaled > worst {
            worst = scaled;
            worst_source = format!("{} expected {expected} got {got}", probe.sources[i]);
        }
        assert!(
            got.is_finite() && scaled <= tol,
            "{label}: WGSL vs CPU mismatch at {i} ({}): expected {expected}, got {got}, error {error} > tol {tol}",
            probe.sources[i]
        );
    }
    eprintln!(
        "hair BSDF {label}: {} outputs, worst relative error {worst:.2e} ({worst_source})",
        probe.expected.len() / 2
    );
}

/// Material mapping and WGSL composition: default controls reproduce round-28
/// constants byte-for-byte; non-default controls inject changed constants while
/// preserving the material ABI and entry points.
#[test]
fn material_mapping_and_composer_are_consistent() {
    use crate::hair_parameters::{HairParameters, HairSurfaceMaterial};
    let default_material = HairParameters::default().surface_material();
    assert_eq!(
        HairMaterial::from_surface_material(&default_material),
        HairMaterial::default()
    );
    assert_eq!(
        HairMaterial::from_controls(0.35, 0.5),
        HairMaterial::default()
    );
    assert_eq!(
        HairMaterial::from_controls(f32::NAN, f32::INFINITY),
        HairMaterial::default()
    );
    // Documented ranges across the whole control square.
    for r in [0.0, 0.05, 0.12, 0.35, 0.6, 0.9, 1.0] {
        for c in [0.0, 0.1, 0.5, 0.9, 1.0] {
            let m = HairMaterial::from_controls(r, c);
            assert!((0.05..=0.50).contains(&m.az_roughness), "{r}/{c} {m:?}");
            assert!((0.05..=0.25).contains(&m.long_roughness), "{r}/{c}");
            assert!((0.026..=0.078).contains(&m.cuticle_tilt.abs()), "{r}/{c}");
            assert!((0.50..=1.50).contains(&m.glint_strength), "{r}/{c}");
            assert!((0.70..=0.90).contains(&m.dual_forward), "{r}/{c}");
            assert!((0.45..=1.05).contains(&m.dual_density), "{r}/{c}");
            assert!((3.6..=8.4).contains(&m.dual_depth), "{r}/{c}");
            assert!((0.33..=6.24).contains(&m.r_gain), "{r}/{c}");
            assert!((0.12..=9.19).contains(&m.tt_gain), "{r}/{c}");
            assert!((0.36..=48.63).contains(&m.trt_gain), "{r}/{c}");
            assert!(m.key_radiance.iter().all(|v| v.is_finite()));
            assert!((0.006..=0.018).contains(&m.cuticle_path_mm), "{r}/{c}");
        }
    }
    // Monotone control trends.
    let low = HairMaterial::from_controls(0.12, 0.5);
    let high = HairMaterial::from_controls(0.80, 0.5);
    let default = HairMaterial::default();
    assert!(low.az_roughness < default.az_roughness && default.az_roughness < high.az_roughness);
    assert!(low.long_roughness < high.long_roughness);
    assert!(low.dual_density < high.dual_density && low.dual_depth < high.dual_depth);
    assert!(low.dual_forward < default.dual_forward && default.dual_forward < high.dual_forward);
    let cut_low = HairMaterial::from_controls(0.35, 0.1);
    let cut_high = HairMaterial::from_controls(0.35, 0.9);
    assert!(cut_low.cuticle_tilt.abs() < default.cuticle_tilt.abs());
    assert!(cut_high.cuticle_tilt.abs() > default.cuticle_tilt.abs());
    assert!(cut_low.r_gain < cut_high.r_gain && cut_low.trt_gain < cut_high.trt_gain);
    assert!(cut_low.glint_strength < cut_high.glint_strength);
    assert!(cut_low.cuticle_path_mm < cut_high.cuticle_path_mm);

    // Default composition is byte-identical to the published default shaders.
    assert_eq!(
        hair_bsdf_shader_with_material(&default_material),
        crate::HAIR_BSDF_SHADER
    );
    assert_eq!(
        hair_material_shader(&default_material),
        crate::FEMALE_HAIR_MATERIAL_SHADER
    );
    assert_eq!(
        hair_material_tangent_shader(&default_material),
        crate::FEMALE_HAIR_MATERIAL_TANGENT_SHADER
    );
    // Non-default material changes only the material block.
    let custom = HairSurfaceMaterial {
        roughness: 0.12,
        cuticle: 0.85,
        strand_radius_m: 40e-6,
        fibre_color_linear: HAIR_CANONICAL,
    };
    let base = hair_material_shader(&custom);
    let tangent = hair_material_tangent_shader(&custom);
    assert!(
        base.contains("const HAIR_AZ_ROUGHNESS: f32 = 0.068571;"),
        "{base}"
    );
    assert!(base.contains("const HAIR_LONG_ROUGHNESS: f32 = 0.050000;"));
    assert!(base.contains("const HAIR_CUTICLE_TILT: f32 = -0.070200;"));
    assert!(base.contains("const HAIR_GLINT_STRENGTH: f32 = 1.350000;"));
    assert!(base.contains("const HAIR_R_GAIN: f32 = 5.751900;"));
    assert!(base.contains("const HAIR_TT_GAIN: f32 = 8.268749;"));
    assert!(base.contains("const HAIR_TRT_GAIN: f32 = 40.761871;"));
    assert!(base.contains("const HAIR_AO_STRENGTH: f32 = 1.000000;"));
    assert!(base.contains("fn hair_shade(") && base.contains("struct Transform"));
    assert!(!base.contains("const HAIR_AZ_ROUGHNESS: f32 = 0.20;"));
    assert!(tangent.contains("fn hair_shade(") && tangent.contains("location(6) tangent"));
    // AO-strength override is injectable for A/B evidence without a new field.
    let mut ao_off = HairMaterial::from_surface_material(&default_material);
    ao_off.ao_strength = 0.0;
    let ao_off_shader = hair_material_shader_with_params(&ao_off);
    assert!(ao_off_shader.contains("const HAIR_AO_STRENGTH: f32 = 0.000000;"));
    // The non-default tangent composition still validates structurally: the
    // naga test covers the default template; Metal compiles non-default in
    // `wgsl_material_parameters_match_cpu_on_gpu`.
}

/// CPU sweep: roughness/cuticle/AO/multiple-scattering controls actually move
/// the assembled response in the expected direction and stay bounded.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one sweep across roughness, cuticle, AO, dual and glint controls"
)]
fn material_controls_change_shading() {
    let light = [-0.4, 0.7, 0.6];
    let view = [0.0, 0.0, 1.0];
    let normal = [0.0, 0.0, 1.0];
    let colour = pigment_contract_colour(0.8, 0.2, 0.0);
    let geometries = [
        [1.0, 0.2, 0.0],
        [0.6, 0.8, 0.0],
        [0.2, 1.0, 0.0],
        [0.4, 0.6, 0.3],
        [-0.3, 0.9, 0.2],
        [0.8, -0.2, 0.1],
        [0.1, 0.5, 0.8],
        [0.0, 1.0, 0.0],
    ];
    let luma = |out: [f32; 3]| 0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2];
    let default = HairMaterial::default();
    // Roughness: low roughness narrows and sharpens the R lobe; high roughness
    // spreads it into the off-peak tail while lobe-energy compensation keeps
    // the overall exposure roughly stable.
    let low = HairMaterial::from_controls(0.12, 0.5);
    let high = HairMaterial::from_controls(0.80, 0.5);
    let peak_geometry = [1.0, 0.2, 0.0];
    let tail_geometry = [0.2, 0.95, 0.2];
    let low_peak = shade_with_material(peak_geometry, normal, light, view, colour, 1.0, 0.5, &low);
    let high_peak =
        shade_with_material(peak_geometry, normal, light, view, colour, 1.0, 0.5, &high);
    let low_tail = shade_with_material(tail_geometry, normal, light, view, colour, 1.0, 0.5, &low);
    let high_tail =
        shade_with_material(tail_geometry, normal, light, view, colour, 1.0, 0.5, &high);
    for out in [low_peak, high_peak, low_tail, high_tail] {
        assert!(
            out.iter()
                .all(|c| c.is_finite() && (0.0..=0.98).contains(c))
        );
    }
    assert!(
        luma(low_peak) > luma(high_peak),
        "low roughness must sharpen the on-peak highlight: {} vs {}",
        luma(low_peak),
        luma(high_peak)
    );
    assert!(
        luma(high_tail) > luma(low_tail),
        "high roughness must raise the off-peak tail: {} vs {}",
        luma(high_tail),
        luma(low_tail)
    );
    let mut roughness_differed = false;
    for tangent in geometries {
        let l = shade_with_material(tangent, normal, light, view, colour, 1.0, 0.5, &low);
        let h = shade_with_material(tangent, normal, light, view, colour, 1.0, 0.5, &high);
        assert!(
            l.iter()
                .chain(h.iter())
                .all(|c| c.is_finite() && (0.0..=0.98).contains(c))
        );
        roughness_differed |= l != h;
    }
    assert!(roughness_differed, "roughness must affect shading");
    // Cuticle: stronger R/TRT/glint raises the highlight energy.
    let cut_low = HairMaterial::from_controls(0.35, 0.10);
    let cut_high = HairMaterial::from_controls(0.35, 0.90);
    let (mut cut_low_sum, mut cut_high_sum) = (0.0, 0.0);
    for tangent in geometries {
        let l = shade_with_material(tangent, normal, light, view, colour, 1.0, 0.5, &cut_low);
        let h = shade_with_material(tangent, normal, light, view, colour, 1.0, 0.5, &cut_high);
        assert!(
            l.iter()
                .chain(h.iter())
                .all(|c| c.is_finite() && (0.0..=0.98).contains(c))
        );
        cut_low_sum += luma(l);
        cut_high_sum += luma(h);
    }
    assert!(
        cut_high_sum > cut_low_sum,
        "stronger cuticle must raise highlight energy: {cut_low_sum} vs {cut_high_sum}"
    );
    // AO from vertex colour alpha: strength 1 dims occluded fibres, strength 0
    // ignores alpha entirely and equals the fully exposed response.
    let tangent = [0.6, 0.8, 0.0];
    let ao_off = HairMaterial {
        ao_strength: 0.0,
        ..HairMaterial::default()
    };
    let exposed = shade_with_material(tangent, normal, light, view, colour, 1.0, 0.5, &default);
    let occluded_on =
        shade_with_material(tangent, normal, light, view, colour, 0.35, 0.5, &default);
    let occluded_off =
        shade_with_material(tangent, normal, light, view, colour, 0.35, 0.5, &ao_off);
    assert!(
        luma(occluded_on) < luma(occluded_off),
        "AO must dim occluded fibres: {} vs {}",
        luma(occluded_on),
        luma(occluded_off)
    );
    assert_eq!(
        occluded_off, exposed,
        "AO strength 0 must ignore vertex alpha"
    );
    assert_eq!(
        shade_with_material(tangent, normal, light, view, colour, 1.0, 0.5, &ao_off),
        exposed
    );
    // Multiple scattering: dual density/depth change the response.
    let thin = HairMaterial {
        dual_density: 0.3,
        dual_depth: 2.0,
        ..HairMaterial::default()
    };
    let dense = HairMaterial {
        dual_density: 1.2,
        dual_depth: 10.0,
        ..HairMaterial::default()
    };
    let mut dual_differed = false;
    for tangent in geometries {
        let a = shade_with_material(tangent, normal, light, view, colour, 1.0, 0.5, &thin);
        let b = shade_with_material(tangent, normal, light, view, colour, 1.0, 0.5, &dense);
        assert!(
            a.iter()
                .chain(b.iter())
                .all(|c| c.is_finite() && (0.0..=0.98).contains(c))
        );
        dual_differed |= a != b;
    }
    assert!(
        dual_differed,
        "dual-scattering constants must affect shading"
    );
    // Glint strength: zero removes the elliptical caustic modulation.
    let glint_off = HairMaterial {
        glint_strength: 0.0,
        ..HairMaterial::default()
    };
    let mut glint_differed = false;
    for tangent in geometries {
        let a = shade_with_material(tangent, normal, light, view, colour, 1.0, 0.5, &default);
        let b = shade_with_material(tangent, normal, light, view, colour, 1.0, 0.5, &glint_off);
        glint_differed |= a != b;
    }
    assert!(
        glint_differed,
        "glint strength must affect the caustic response"
    );
}

/// Roughness mapping: no high-r exposure boost and stable pixel-mean luminance.
///
/// The mapping combines per-lobe width compensation (R with `long`, TT/TRT with
/// `long*az`) with a deliberate extra softening attenuation for `r > default`
/// (`(r/0.35)^-0.45`) because a broader unit-peak sheen covers more pixels.
/// Integrated outgoing energy (view-sphere integral) therefore stays near the
/// default at low/mid roughness and is deliberately *reduced* at high roughness
/// instead of boosting it; rendered pixel-mean luminance is checked offscreen
/// (see `rendering.md` A/B table and `evidence/host-paths/README.md`: hair
/// close-up mean luma stays within ~12% of default for r=0.12..0.80).
#[test]
fn roughness_does_not_boost_high_r_energy() {
    let light = [-0.4f32, 0.7, 0.6];
    let normal = [0.0f32, 0.0, 1.0];
    let tangent = [0.2f32, 1.0, 0.2];
    let colour = pigment_contract_colour(0.8, 0.2, 0.0);
    let luma = |out: [f32; 3]| 0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2];
    // Fibonacci sphere of view directions (uniform solid-angle sampling).
    let samples = 512usize;
    let golden = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
    let directions: Vec<[f32; 3]> = (0..samples)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / samples as f32;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let theta = golden * i as f32;
            [r * theta.cos(), y, r * theta.sin()]
        })
        .collect();
    let energy = |material: &HairMaterial| -> f32 {
        let mut total = 0.0;
        for view in &directions {
            let out = bsdf_eval_with_material(
                tangent,
                normal,
                light,
                *view,
                colour,
                1.0,
                material.cuticle_tilt,
                material.long_roughness,
                material.az_roughness,
                material.aspect_ratio,
                material,
            );
            total += luma(out);
        }
        total / samples as f32
    };
    let default_energy = energy(&HairMaterial::default());
    let mut ratios = Vec::new();
    for roughness in [0.12f32, 0.22, 0.35, 0.60, 0.80, 1.0] {
        let material = HairMaterial::from_controls(roughness, 0.5);
        let ratio = energy(&material) / default_energy;
        eprintln!("ROUGHNESS ENERGY r={roughness:.2} ratio={ratio:.3}");
        ratios.push((roughness, ratio));
    }
    let ratio_at = |target: f32| {
        ratios
            .iter()
            .find(|(r, _)| (*r - target).abs() < 1e-6)
            .unwrap()
            .1
    };
    // Low roughness: exact per-lobe width compensation (upper clamps now equal
    // the exact ratios at r=0.12) -> within ~15% of default integrated energy.
    let low = ratio_at(0.12);
    assert!((0.80..=1.15).contains(&low), "r=0.12 energy ratio {low:.3}");
    for r in [0.22, 0.35] {
        let ratio = ratio_at(r);
        assert!(
            (0.80..=1.10).contains(&ratio),
            "r={r:.2} energy ratio {ratio:.3}"
        );
    }
    // High roughness: deliberately attenuated below default (no exposure boost;
    // the broad sheen covers more pixels, so pixel-mean luminance stays near
    // default while integrated energy falls).
    for r in [0.60, 0.80, 1.0] {
        let ratio = ratio_at(r);
        assert!(
            (0.40..=0.85).contains(&ratio),
            "r={r:.2} energy ratio {ratio:.3} must be held below default"
        );
    }
    assert!(
        ratio_at(0.80) < low,
        "high roughness must not exceed low-roughness integrated energy"
    );
}

/// `sync_hair_material` recompiles on shader-consuming constants only: the
/// derived `HairMaterial` ignores geometry/colour fields (`strand_radius_m`,
/// `fibre_color_linear`) and changes with roughness/cuticle (or an AO override).
#[test]
fn hair_material_recompile_key_uses_only_shader_constants() {
    use crate::hair_parameters::HairParameters;
    let base = HairParameters::default().surface_material();
    let base_key = HairMaterial::from_surface_material(&base);
    let mut geometry_only = base;
    geometry_only.strand_radius_m *= 1.5;
    geometry_only.fibre_color_linear = [0.11, 0.22, 0.33];
    assert_eq!(
        base_key,
        HairMaterial::from_surface_material(&geometry_only),
        "geometry/colour-only changes must not recompile the hair shader"
    );
    let mut rough = base;
    rough.roughness = 0.60;
    assert_ne!(base_key, HairMaterial::from_surface_material(&rough));
    let mut cuticle = base;
    cuticle.cuticle = 0.70;
    assert_ne!(base_key, HairMaterial::from_surface_material(&cuticle));
    let mut ao_off = base_key;
    ao_off.ao_strength = 0.0;
    assert_ne!(base_key, ao_off, "AO strength override changes the key");
}

/// Prelit host composer (task-188): default material is byte-identical to
/// `female_material.wgsl`; geometry/colour-only changes do not alter the
/// shader; roughness/cuticle/AO overrides inject constants into the prelit
/// block only and keep the early-return default path intact.
#[test]
fn prelit_shader_default_is_byte_identical_and_injects_constants() {
    use crate::hair_parameters::{HairParameters, HairSurfaceMaterial};
    let default_material = HairParameters::default().surface_material();
    assert_eq!(
        female_prelit_shader(&default_material),
        crate::female_eyes::MATERIAL_SHADER,
        "default prelit shader must be byte-identical to female_material.wgsl"
    );
    let default_template = crate::female_eyes::MATERIAL_SHADER;
    assert!(default_template.contains("// >>> MATERIAL CONSTANTS"));
    assert!(default_template.contains("// <<< MATERIAL CONSTANTS"));
    assert!(default_template.contains("if sheen_weight <= 0.0"));
    for name in [
        "HAIR_CUTICLE_TILT",
        "HAIR_LONG_ROUGHNESS",
        "HAIR_AO_STRENGTH",
        "HAIR_R_GAIN",
        "HAIR_GLINT_STRENGTH",
    ] {
        assert_eq!(
            default_template.matches(&format!("const {name}:")).count(),
            1,
            "{name} must be declared once in female_material.wgsl"
        );
    }
    // Geometry/colour-only differences do not change the prelit material.
    let mut geometry_only = default_material;
    geometry_only.strand_radius_m *= 1.5;
    geometry_only.fibre_color_linear = [0.11, 0.22, 0.33];
    assert_eq!(
        female_prelit_shader(&geometry_only),
        female_prelit_shader(&default_material)
    );
    // Non-default roughness/cuticle inject the derived constants.
    let custom = HairSurfaceMaterial {
        roughness: 0.80,
        cuticle: 0.90,
        strand_radius_m: default_material.strand_radius_m,
        fibre_color_linear: default_material.fibre_color_linear,
    };
    let shader = female_prelit_shader(&custom);
    assert_ne!(shader, default_template);
    assert!(
        shader.contains("const HAIR_LONG_ROUGHNESS: f32 = 0.240000;"),
        "{shader}"
    );
    assert!(shader.contains("const HAIR_CUTICLE_TILT: f32 = -0.072800;"));
    assert!(shader.contains("const HAIR_AO_STRENGTH: f32 = 1.000000;"));
    // The default-material early return and the analytic sheen branch remain.
    assert!(shader.contains("if sheen_weight <= 0.0"));
    assert!(shader.contains("min(color, vec3<f32>(0.94))"));
    // Smooth/high-cuticle composition changes the opposite way.
    let smooth = HairSurfaceMaterial {
        roughness: 0.10,
        cuticle: 0.10,
        ..custom
    };
    let smooth_shader = female_prelit_shader(&smooth);
    assert!(smooth_shader.contains("const HAIR_LONG_ROUGHNESS: f32 = 0.050000;"));
    assert!(smooth_shader.contains("const HAIR_CUTICLE_TILT: f32 = -0.031200;"));
    assert_ne!(smooth_shader, shader);
    // AO strength is injectable through the HairMaterial override.
    let mut ao_off = HairMaterial::from_surface_material(&default_material);
    ao_off.ao_strength = 0.0;
    let ao_off_shader = female_prelit_shader_with_params(&ao_off);
    assert!(ao_off_shader.contains("const HAIR_AO_STRENGTH: f32 = 0.000000;"));
    assert_ne!(ao_off_shader, default_template);
}

/// Runs the real WGSL composer output for the default material and two
/// non-default materials through Metal and compares `hair_shade` /
/// `hair_bsdf_eval` against the Rust mirror, including AO values below 1.
#[test]
#[expect(clippy::too_many_lines, reason = "material parameter GPU parity table")]
fn wgsl_material_parameters_match_cpu_on_gpu() {
    let materials = [
        ("default", HairMaterial::default()),
        (
            "rough0.85-cuticle0.9",
            HairMaterial::from_controls(0.85, 0.90),
        ),
        ("rough0.1-cuticle0.1-ao-off", {
            let mut m = HairMaterial::from_controls(0.10, 0.10);
            m.ao_strength = 0.0;
            m
        }),
    ];
    let light = [-0.4f32, 0.7, 0.6];
    let view = [0.0f32, 0.0, 1.0];
    let normal = [0.0f32, 0.0, 1.0];
    let tangents = [
        [1.0f32, 0.2, 0.0],
        [0.0, -1.0, 0.0],
        [0.4, 0.6, 0.3],
        [-0.3, 0.5, -0.8],
    ];
    let colours = [
        pigment_contract_colour(0.8, 0.2, 0.0),
        pigment_contract_colour(0.28, 0.85, 0.0),
        pigment_contract_colour(0.16, 0.10, 0.0),
    ];
    let exposures = [0.25f32, 0.6, 1.0];
    for (label, material) in materials {
        let mut probe = Probe::new();
        for (gi, tangent) in tangents.iter().enumerate() {
            let exposure = exposures[gi % exposures.len()];
            for (ci, colour) in colours.iter().enumerate() {
                let arc = 0.23 + 0.19 * gi as f32 + 0.13 * ci as f32;
                let shade_expr = format!(
                    "hair_shade(vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({:.6},{:.6},{:.6}),{}, {})",
                    tangent[0],
                    tangent[1],
                    tangent[2],
                    normal[0],
                    normal[1],
                    normal[2],
                    light[0],
                    light[1],
                    light[2],
                    view[0],
                    view[1],
                    view[2],
                    colour[0],
                    colour[1],
                    colour[2],
                    exposure,
                    arc
                );
                let cpu = shade_with_material(
                    *tangent, normal, light, view, *colour, exposure, arc, &material,
                );
                probe.vector(&shade_expr, cpu, 6e-3);
                let eval_expr = format!(
                    "hair_bsdf_eval(vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({},{},{}),vec3<f32>({:.6},{:.6},{:.6}),{}, {}, {}, {}, {})",
                    tangent[0],
                    tangent[1],
                    tangent[2],
                    normal[0],
                    normal[1],
                    normal[2],
                    light[0],
                    light[1],
                    light[2],
                    view[0],
                    view[1],
                    view[2],
                    colour[0],
                    colour[1],
                    colour[2],
                    exposure,
                    material.cuticle_tilt,
                    material.long_roughness,
                    material.az_roughness,
                    material.aspect_ratio
                );
                let cpu_eval = bsdf_eval_with_material(
                    *tangent,
                    normal,
                    light,
                    view,
                    *colour,
                    exposure,
                    material.cuticle_tilt,
                    material.long_roughness,
                    material.az_roughness,
                    material.aspect_ratio,
                    &material,
                );
                probe.vector(&eval_expr, cpu_eval, 6e-3);
            }
        }
        let outputs = probe.expected.len() / 2;
        let source = format!(
            "{}\n@group(0) @binding(0) var<storage, read_write> out: array<f32>;\n@compute @workgroup_size(1) fn main() {{\n{}\n}}\n",
            hair_bsdf_shader_with_params(&material),
            probe.source
        );
        let Some(actual) = run_gpu_probe(&source, outputs) else {
            eprintln!("no GPU adapter; skipped material parameter parity");
            return;
        };
        assert_outputs_match(&probe, &actual, label);
    }
}

/// Task-192 lighting: a back/rim light with transmission-weighted lobes and
/// forward-scattered translucency, plus an injectable horizon->zenith sky
/// gradient. Checks direction/ordering, AO (self-shadow) consumption,
/// determinism, bounds and that the default is calibrated near the round-30
/// look (same key light, rim off + legacy sky is the round-30 reference).
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one lighting calibration/ordering sweep over views and constants"
)]
fn rim_backlight_and_sky_gradient_are_calibrated_and_bounded() {
    let light = [-0.4f32, 0.7, 0.6];
    let normal = [0.0f32, 0.0, 1.0];
    let tangent = [0.2f32, 1.0, 0.2];
    let colour = pigment_contract_colour(0.8, 0.2, 0.0);
    let luma = |out: [f32; 3]| 0.2126 * out[0] + 0.7152 * out[1] + 0.0722 * out[2];
    let default = HairMaterial::default();
    let legacy_lighting = HairMaterial {
        rim_gain: 0.0,
        sky_horizon: [0.10, 0.11, 0.13],
        sky_zenith: [0.46, 0.52, 0.62],
        sky_gradient: 1.0,
        sky_gain: 1.0,
        ..default
    };
    assert_ne!(legacy_lighting, default);
    let rim_off = HairMaterial {
        rim_gain: 0.0,
        ..default
    };
    let eval = |material: &HairMaterial, view: [f32; 3], exposure: f32| -> [f32; 3] {
        bsdf_eval_with_material(
            tangent,
            normal,
            light,
            view,
            colour,
            exposure,
            material.cuticle_tilt,
            material.long_roughness,
            material.az_roughness,
            material.aspect_ratio,
            material,
        )
    };
    // Fibonacci-sphere view sweep (uniform solid angle).
    let samples = 512usize;
    let golden = std::f32::consts::PI * (3.0 - 5.0f32.sqrt());
    let views: Vec<[f32; 3]> = (0..samples)
        .map(|i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / samples as f32;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let theta = golden * i as f32;
            [r * theta.cos(), y, r * theta.sin()]
        })
        .collect();
    let sweep = |material: &HairMaterial| -> (f32, f32) {
        let mut sum = 0.0;
        let mut peak = 0.0_f32;
        for view in &views {
            let out = eval(material, *view, 1.0);
            let l = luma(out);
            sum += l;
            peak = peak.max(l);
            assert!(out.iter().all(|v| v.is_finite() && *v >= 0.0), "{out:?}");
            assert!(
                out.iter().all(|v| *v <= 0.98 + 1e-5),
                "shoulder bound {out:?}"
            );
        }
        (sum / samples as f32, peak)
    };
    let (old_mean, old_peak) = sweep(&legacy_lighting);
    let (new_mean, new_peak) = sweep(&default);
    let (no_rim_mean, _) = sweep(&rim_off);
    let (no_rim_peak, _) = sweep(&rim_off);
    eprintln!(
        "LIGHTING SWEEP round30_mean={old_mean:.4} peak={old_peak:.4} | new_default_mean={new_mean:.4} peak={new_peak:.4} | rim_off_newsky_mean={no_rim_mean:.4} peak={no_rim_peak:.4}"
    );
    // Calibration: new default (rim + gradient sky) stays within a modest
    // window of the round-30 key+legacy-sky look, and never clips.
    assert!(
        (0.85..=1.20).contains(&(new_mean / old_mean)),
        "new lighting mean {new_mean:.4} vs round-30 {old_mean:.4}"
    );
    assert!(
        new_peak < 0.94 && old_peak < 0.94,
        "peak {new_peak} {old_peak}"
    );
    // The default rim light materially raises the backlit side relative to
    // rim-off (translucent rim strands), while the front-lit side changes less.
    let rim_dir = [HAIR_RIM_DIR[0], HAIR_RIM_DIR[1], HAIR_RIM_DIR[2]];
    let backlit = [-rim_dir[0], -rim_dir[1], -rim_dir[2]];
    let toward_rim = rim_dir;
    let back_on = luma(eval(&default, backlit, 1.0));
    let back_off = luma(eval(&rim_off, backlit, 1.0));
    let front_on = luma(eval(&default, toward_rim, 1.0));
    let front_off = luma(eval(&rim_off, toward_rim, 1.0));
    eprintln!(
        "RIM LIGHT backlit on/off={back_on:.4}/{back_off:.4} front on/off={front_on:.4}/{front_off:.4}"
    );
    assert!(back_on > back_off * 1.10, "backlit rim must be visible");
    assert!(
        (back_on / back_off) > (front_on / front_off.max(1e-6)),
        "rim must favour backlit views"
    );
    // Determinism: identical inputs produce identical output.
    assert_eq!(eval(&default, backlit, 1.0), eval(&default, backlit, 1.0));
    // AO/directional self-shadow from exposure attenuates the rim too: a
    // shadowed strand is darker than an exposed one at the same backlit view.
    let exposed = luma(eval(&default, backlit, 1.0));
    let shadowed = luma(eval(&default, backlit, 0.35));
    assert!(
        shadowed < exposed * 0.75,
        "AO must darken rim: {shadowed} vs {exposed}"
    );
    // AO strength 0 disables the exposure response (flat 1.0).
    let ao_off = HairMaterial {
        ao_strength: 0.0,
        ..default
    };
    assert_eq!(
        eval(&ao_off, backlit, 0.35),
        eval(&ao_off, backlit, 1.0),
        "ao_strength=0 must ignore exposure"
    );
    // Sky gradient, isolated from the key/rim/diffuse terms: with only the
    // ambient sky fill active (key/rim/lobe/diffuse gains zero, ambient 1.0,
    // multiple 0) the output is exactly tint * sky * ambient_gain. Zenith is
    // brighter than the horizon; gradient 1.5 vs 1.0 darkens the mid sky
    // (0.75^1.5 < 0.75) while the endpoints stay unchanged.
    let sky_material = |horizon: [f32; 3], zenith: [f32; 3], gradient: f32| HairMaterial {
        rim_gain: 0.0,
        key_radiance: [0.0; 3],
        r_gain: 0.0,
        tt_gain: 0.0,
        trt_gain: 0.0,
        diffuse_gain: 0.0,
        ambient_gain: 1.0,
        ms_gain: 0.0,
        sky_horizon: horizon,
        sky_zenith: zenith,
        sky_gradient: gradient,
        sky_gain: 1.0,
        ..default
    };
    let eval_n = |material: &HairMaterial, n: [f32; 3]| -> [f32; 3] {
        bsdf_eval_with_material(
            tangent,
            n,
            light,
            [0.0, 0.0, 1.0],
            colour,
            1.0,
            material.cuticle_tilt,
            material.long_roughness,
            material.az_roughness,
            material.aspect_ratio,
            material,
        )
    };
    let grad_linear = sky_material([0.0; 3], [1.0; 3], 1.0);
    let grad_steep = sky_material([0.0; 3], [1.0; 3], 1.5);
    let up = luma(eval_n(&grad_linear, [0.0, 1.0, 0.0]));
    let mid = luma(eval_n(&grad_linear, [0.0, 0.5, 0.866_025_4]));
    let side = luma(eval_n(&grad_linear, [0.0, 0.0, 1.0]));
    let down = luma(eval_n(&grad_linear, [0.0, -1.0, 0.0]));
    assert!(
        up > mid && mid > side && side > down,
        "zenith gradient ordering {up} {mid} {side} {down}"
    );
    let mid_linear = luma(eval_n(&grad_linear, [0.0, 0.5, 0.866_025_4]));
    let mid_steep = luma(eval_n(&grad_steep, [0.0, 0.5, 0.866_025_4]));
    assert!(
        mid_steep < mid_linear,
        "gradient exponent must darken mid sky"
    );
    assert_eq!(
        eval_n(&grad_linear, [0.0, 1.0, 0.0]),
        eval_n(&grad_steep, [0.0, 1.0, 0.0]),
        "zenith endpoint is gradient independent"
    );
    let no_sky = sky_material([0.0; 3], [0.0; 3], 1.0);
    assert_eq!(eval_n(&no_sky, [0.0, 1.0, 0.0]), [0.0; 3]);
    // Material-constant injection: the new lighting constants are part of the
    // injected block; a rim_off override changes only that block.
    let custom = HairMaterial {
        rim_gain: 0.0,
        sky_gradient: 1.0,
        ..default
    };
    let shader = hair_material_shader_with_params(&custom);
    assert!(
        shader.contains("const HAIR_RIM_GAIN: f32 = 0.000000;"),
        "{shader}"
    );
    assert!(shader.contains("const HAIR_SKY_GRADIENT: f32 = 1.000000;"));
    let default_shader = hair_material_shader_with_params(&HairMaterial::default());
    assert!(default_shader.contains("const HAIR_RIM_GAIN: f32 = 1.0;"));
    assert!(
        default_shader
            .contains("const HAIR_RIM_DIR: vec3<f32> = vec3<f32>(0.3495, 0.5493, -0.7590);")
    );
    assert!(
        default_shader
            .contains("const HAIR_SKY_HORIZON: vec3<f32> = vec3<f32>(0.12, 0.125, 0.15);")
    );
    assert!(
        default_shader.contains("const HAIR_SKY_ZENITH: vec3<f32> = vec3<f32>(0.40, 0.50, 0.68);")
    );
    // default-material composer stays byte-identical to the published shader
    assert_eq!(default_shader, crate::FEMALE_HAIR_MATERIAL_SHADER);
}

#[test]
fn straight_fibre_has_continuous_highlights_along_the_arc() {
    let sample = |arc| {
        vec3(shade(
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [-0.4, 0.7, 0.6],
            [0.2, 0.0, 1.0],
            HAIR_CANONICAL,
            0.85,
            arc,
        ))
    };
    let mut previous = sample(0.0);
    let mut variation = 0.0;
    for i in 1..=512 {
        let current = sample(i as f32 / 512.0);
        let change = current.distance(previous);
        assert!(change < 0.004, "discontinuous highlight at {i}: {change}");
        variation += change;
        previous = current;
    }
    assert!(variation > 0.001);
}
