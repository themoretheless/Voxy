//! Tied/updo/braid curve builders and wrap guides.
use super::*;

/// Builds the continuous gather path from a follicle to a tie point.
#[allow(clippy::too_many_arguments)]
fn gather_point(
    root: Vec3,
    polar: f32,
    azim: f32,
    tie_polar: f32,
    tie_azim: f32,
    u: f32,
    puff: f32,
    lift: f32,
    bundle: Vec3,
) -> Vec3 {
    let e = smoothstep(u);
    let p = polar + (tie_polar - polar) * e;
    let a = azim + short_angle(azim, tie_azim) * e;
    let radial = direction(p, a);
    let scale = GATHER_SCALE + puff * (PI * u).sin() + 0.01 * lift;
    let point = envelope(p, a, scale)
        + radial * (0.004 * e + lift * 0.010 * (1.0 - u))
        + bundle * smoothstep((u - 0.25) / 0.75);
    root.lerp(point, ((u * HEAD_RADIUS_MEAN) / 0.012).min(1.0))
}

/// Arc distance along the scalp from a follicle to a tie point.
fn gather_distance(polar: f32, azim: f32, tie_polar: f32, tie_azim: f32) -> f32 {
    let angle = direction(polar, azim).angle_between(direction(tie_polar, tie_azim));
    (HEAD_RADIUS_MEAN * angle).max(0.0)
}

#[allow(clippy::too_many_arguments)]
fn gather_samples(
    points: &mut Vec<Vec3>,
    input: &GuideInput,
    tie_polar: f32,
    tie_azim: f32,
    d_gather: f32,
    puff: f32,
    lift: f32,
    bundle: Vec3,
    length: f32,
) {
    let gather_count = if length <= d_gather {
        CURVE_SAMPLES
    } else {
        ((CURVE_SAMPLES as f32) * (d_gather / length)).round() as usize
    }
    .clamp(2, CURVE_SAMPLES);
    for i in 0..=gather_count {
        let u = i as f32 / gather_count as f32;
        points.push(gather_point(
            input.root,
            input.polar,
            input.azim,
            tie_polar,
            tie_azim,
            u,
            puff,
            lift,
            bundle,
        ));
    }
}

pub(super) fn twin_tails_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
) -> CurveOutput {
    let side_sign = if input.root.x >= 0.0 { 1.0 } else { -1.0 };
    let tie_azim = if side_sign > 0.0 { -0.25 } else { -PI + 0.25 };
    let tie_pol = (1.35 - 0.35 * (input.tie_height - 0.75)).clamp(1.05, 1.65);
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let bundle = bundle_offset(
        input,
        tie_pol,
        tie_azim,
        0.004 + 0.012 * parameters.tie_tightness,
    );
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, Some(d_gather + 0.01));
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tail_len = input.length - d_gather;
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let outward = direction(tie_pol, tie_azim);
    let p1 = tie + outward * 0.045 + Vec3::new(0.0, -0.010, -0.010);
    let p2 = tie + outward * 0.035 + Vec3::new(0.0, -0.110, -0.065);
    let p3 = tie + outward * 0.030 + Vec3::new(0.0, -(tail_len + 0.070), -0.070);
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        points.push(cubic_bezier(tie, p1, p2, p3, u));
    }
    CurveOutput {
        points,
        texture_start: Some(d_gather + 0.01),
        drape: Some((Vec3::new(0.0, 0.0, -1.0), d_gather + 0.015)),
        resample_target: None,
    }
}

pub(super) fn ponytail_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
    high: bool,
) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let bundle = bundle_offset(
        input,
        tie_pol,
        tie_azim,
        0.004 + 0.012 * parameters.tie_tightness,
    );
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, Some(d_gather + 0.01));
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tail_len = input.length - d_gather;
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let outward = direction(tie_pol, tie_azim);
    let tight = parameters.tie_tightness;
    let (p1, p2, p3) = if high {
        (
            tie + outward * 0.045 + Vec3::new(0.0, 0.020, 0.0),
            tie + outward * (0.080 + 0.020 * tight) + Vec3::new(0.0, -0.090, 0.0),
            tie + outward * 0.072 + Vec3::new(0.0, -(tail_len + 0.10), 0.0),
        )
    } else {
        (
            tie + outward * 0.030 + Vec3::new(0.0, -0.020, 0.0),
            tie + outward * (0.038 + 0.015 * tight) + Vec3::new(0.0, -0.100, 0.0),
            tie + outward * 0.030 + Vec3::new(0.0, -(tail_len + 0.06), 0.0),
        )
    };
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        points.push(cubic_bezier(tie, p1, p2, p3, u));
    }
    CurveOutput {
        points,
        texture_start: Some(d_gather + 0.01),
        drape: Some((Vec3::new(0.0, 0.0, -1.0), d_gather + 0.015)),
        resample_target: None,
    }
}

pub(super) fn bun_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let bundle = bundle_offset(
        input,
        tie_pol,
        tie_azim,
        0.004 + 0.012 * parameters.tie_tightness,
    );
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather + 0.02 {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, None);
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let outward = direction(tie_pol, tie_azim);
    let mut e1 = outward.cross(Vec3::Y);
    if e1.length_squared() < 1e-4 {
        e1 = Vec3::X;
    }
    e1 = e1.normalize();
    let e2 = outward.cross(e1).normalize_or_zero();
    let tight = parameters.tie_tightness;
    let ring_center = tie + outward * (0.030 + 0.008 * tight);
    let ring_radius = 0.018 + 0.014 * hash_stream(input.seed, 0x77, 0);
    let axial = (hash_stream(input.seed, 0x79, 0) - 0.5) * 0.020;
    let turns = 1.1 + 1.6 * tight;
    let phase = hash_stream(input.seed, 0x33, 0) * TAU;
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        let blend = smoothstep(u / 0.22);
        let angle = phase + TAU * turns * u;
        let ring =
            ring_center + (e1 * angle.cos() + e2 * angle.sin()) * ring_radius + outward * axial;
        points.push(tie.lerp(ring, blend));
    }
    CurveOutput::head_only(points, None)
}

pub(super) fn braid_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let bundle = bundle_offset(
        input,
        tie_pol,
        tie_azim,
        0.004 + 0.012 * parameters.tie_tightness,
    );
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather + 0.02 {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, Some(d_gather + 0.01));
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let tight = parameters.tie_tightness;
    let plait_len = 0.080 - 0.024 * tight;
    let amplitude = 0.015 + 0.010 * tight;
    let slot = ((input.index as f32 + 0.5) / input.count as f32).sqrt();
    // Explicit 3-strand interleave: strands are 120 degrees apart and weave
    // over/under each other. Each guide stays inside a small bundle around its
    // strand centre so the tail reads as three distinct crossing ropes with
    // gaps between them rather than one solid tube.
    let strand = (input.index % 3) as f32;
    let strand_phase = strand * std::f32::consts::TAU / 3.0;
    let phase = strand_phase + hash_stream(input.seed, 0x55, 0) * 0.30;
    let micro_angle = hash_stream(input.seed, 0x5A, 0) * std::f32::consts::TAU;
    let micro_radius = 0.0030 + 0.0030 * slot;
    let lateral_amp = amplitude * (0.60 + 0.40 * slot);
    let radial_amp = amplitude * (0.42 + 0.30 * slot);
    let tail_len = input.length - d_gather;
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        let a = u * tail_len;
        let center = tie + Vec3::new(0.0, -a, -0.010 - 0.025 * smoothstep(a / 0.15));
        let angle = TAU * a / plait_len + phase;
        let taper = 1.0 - 0.55 * smoothstep((u - 0.82) / 0.18);
        let lateral = lateral_amp * angle.sin() * taper + micro_radius * micro_angle.cos();
        let radial = radial_amp * angle.cos() * taper + micro_radius * micro_angle.sin();
        points.push(center + Vec3::new(lateral, 0.0, radial));
    }
    CurveOutput {
        points,
        texture_start: Some(d_gather + 0.01),
        drape: Some((Vec3::new(0.0, 0.0, -1.0), d_gather + 0.015)),
        resample_target: None,
    }
}

pub(super) fn crown_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
) -> CurveOutput {
    let guide_pol = input.polar;
    let guide_azim = input.azim;
    let band_polar = (1.05 - 0.35 * (input.tie_height - 0.75)).clamp(0.80, 1.35);
    let tight = parameters.tie_tightness;
    let plait_len = 0.078 - 0.022 * tight;
    let slot = ((input.index as f32 + 0.5) / input.count as f32).sqrt();
    // Explicit 3-strand interleave around the crown band: strands sit 120
    // degrees apart, are staggered radially/in polar, and their ridge bumps
    // travel along the band with alternating over/under height. The polar and
    // radial separation leaves visible troughs between the three ropes.
    let strand = (input.index % 3) as f32;
    let strand_phase = strand * std::f32::consts::TAU / 3.0;
    let phase = strand_phase
        + input.index as f32 * 2.399963 * 0.18
        + hash_stream(input.seed, 0x55, 0) * 0.30;
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    for i in 0..=CURVE_SAMPLES {
        let d = input.length * i as f32 / CURVE_SAMPLES as f32;
        let transition = (d / 0.012).min(1.0);
        let approach = smoothstep(d / 0.06);
        let polar_d = (guide_pol + (band_polar - guide_pol) * approach).clamp(0.35, 2.10);
        let sweep_angle = ((d - 0.04).max(0.0)) / 0.105;
        let azim_d = guide_azim + sweep_angle;
        let wobble_arc = (d - 0.04).max(0.0);
        let wobble = TAU * wobble_arc / plait_len + phase;
        let wobble_gate = approach * smoothstep(wobble_arc / 0.05);
        // Strand centres sit on a 120-degree weaving wave; the ridge is high
        // (over) for the strand at the crest and tucks toward the scalp for the
        // strands at the trough.
        let ridge = 0.5 + 0.5 * wobble.cos();
        let polar_amp = 0.055 + 0.035 * slot;
        let polar_w = (polar_d + polar_amp * wobble.sin() * wobble_gate).clamp(0.35, 2.10);
        let scale = 0.988
            + strand * 0.008 * wobble_gate
            + (0.045 + 0.030 * slot) * tight * ridge * wobble_gate
            + 0.018 * lift;
        let radial = direction(polar_w, azim_d);
        let radial_offset = 0.004
            + 0.010 * slot
            + strand * 0.0045 * wobble_gate
            + (0.016 + 0.010 * slot) * tight * ridge * wobble_gate
            + lift * 0.012 * (1.0 - approach);
        let point = envelope(polar_w, azim_d, scale) + radial * radial_offset;
        points.push(input.root.lerp(point, transition));
    }
    CurveOutput::head_only(points, None)
}

pub(super) fn fishtail_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let bundle = bundle_offset(
        input,
        tie_pol,
        tie_azim,
        0.003 + 0.008 * parameters.tie_tightness,
    );
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather + 0.02 {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, Some(d_gather + 0.01));
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let tight = parameters.tie_tightness;
    let plait_len = 0.068 - 0.020 * tight;
    let amplitude = 0.012 + 0.007 * tight;
    let slot = ((input.index as f32 + 0.5) / input.count as f32).sqrt();
    let strand = (input.index % 2) as f32;
    let phase = strand * std::f32::consts::PI + hash_stream(input.seed, 0x55, 0) * 0.45;
    let micro_angle = hash_stream(input.seed, 0x5B, 0) * std::f32::consts::TAU;
    let micro_radius = 0.0020 + 0.0020 * slot;
    let lateral_amp = amplitude * (0.55 + 0.45 * slot);
    let tail_len = input.length - d_gather;
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        let a = u * tail_len;
        let center = tie + Vec3::new(0.0, -a, -0.010 - 0.025 * smoothstep(a / 0.15));
        let angle = TAU * a / plait_len + phase;
        let taper = 1.0 - 0.55 * smoothstep((u - 0.82) / 0.18);
        // Two-strand herringbone: the strands cross laterally with a radial
        // over/under stagger and a small bundle around each strand centre.
        let lateral = lateral_amp * angle.sin() * taper + micro_radius * micro_angle.cos();
        let radial = (lateral_amp * 0.45 * angle.cos() + strand * 0.0028) * taper
            + micro_radius * micro_angle.sin();
        points.push(center + Vec3::new(lateral, 0.0, radial));
    }
    CurveOutput {
        points,
        texture_start: Some(d_gather + 0.01),
        drape: Some((Vec3::new(0.0, 0.0, -1.0), d_gather + 0.015)),
        resample_target: None,
    }
}

pub(super) fn space_buns_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
) -> CurveOutput {
    let side = if input.root.x >= 0.0 { 1.0 } else { -1.0 };
    let tie_pol = (0.95 - 0.30 * (input.tie_height - 0.75)).clamp(0.70, 1.20);
    let tie_azim = if side > 0.0 { 0.65 } else { PI - 0.65 };
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let bundle = bundle_offset(
        input,
        tie_pol,
        tie_azim,
        0.004 + 0.010 * parameters.tie_tightness,
    );
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather + 0.02 {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, None);
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let outward = direction(tie_pol, tie_azim);
    let mut e1 = outward.cross(Vec3::Y);
    if e1.length_squared() < 1e-4 {
        e1 = Vec3::X;
    }
    e1 = e1.normalize();
    let e2 = outward.cross(e1).normalize_or_zero();
    let tight = parameters.tie_tightness;
    let ring_center = tie + outward * (0.030 + 0.006 * tight);
    let ring_radius = 0.020 + 0.012 * hash_stream(input.seed, 0x77, 0);
    let axial = (hash_stream(input.seed, 0x79, 0) - 0.5) * 0.016;
    let turns = 1.3 + 1.2 * tight;
    let phase = hash_stream(input.seed, 0x33, 0) * TAU;
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        let blend = smoothstep(u / 0.22);
        let angle = phase + TAU * turns * u;
        let ring =
            ring_center + (e1 * angle.cos() + e2 * angle.sin()) * ring_radius + outward * axial;
        points.push(tie.lerp(ring, blend));
    }
    CurveOutput::head_only(points, None)
}

/// French/Dutch braid: 3-strand plait gathered at a high crown/back tie and
/// hanging down the back. `dutch = true` uses a wider, raised/inverted weave
/// (strands lift outward more, like a Dutch braid); `dutch = false` is the
/// tighter French weave. A scalp-stitched French braid (roots joining along the
/// braid line) was not admission-stable under head motion, so both variants use
/// the stable crown-tie topology with distinct weave/tie height.
pub(super) fn french_braid_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
    dutch: bool,
) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let tight = parameters.tie_tightness;
    let bundle = bundle_offset(input, tie_pol, tie_azim, 0.004 + 0.012 * tight);
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather + 0.02 {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, Some(d_gather + 0.01));
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let plait_len = if dutch {
        0.092 - 0.024 * tight
    } else {
        0.080 - 0.022 * tight
    };
    let amplitude = if dutch {
        0.015 + 0.007 * tight
    } else {
        0.014 + 0.007 * tight
    };
    let slot = ((input.index as f32 + 0.5) / input.count as f32).sqrt();
    let strand = (input.index % 3) as f32;
    let strand_phase = strand * std::f32::consts::TAU / 3.0;
    let phase = strand_phase + hash_stream(input.seed, 0x55, 0) * 0.28;
    let micro_angle = hash_stream(input.seed, 0x5C, 0) * std::f32::consts::TAU;
    let micro_radius = 0.0030 + 0.0030 * slot;
    let lateral_amp = amplitude * (0.60 + 0.40 * slot);
    let radial_amp = amplitude * (0.42 + 0.28 * slot);
    let ridge_sign = if dutch { 1.0 } else { 0.75 };
    let tail_len = input.length - d_gather;
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        let a = u * tail_len;
        let center = tie + Vec3::new(0.0, -a, -0.010 - 0.025 * smoothstep(a / 0.15));
        let angle = TAU * a / plait_len + phase;
        let taper = 1.0 - 0.55 * smoothstep((u - 0.82) / 0.18);
        let lateral = lateral_amp * angle.sin() * taper + micro_radius * micro_angle.cos();
        let radial = (ridge_sign * radial_amp * angle.cos() + strand * 0.0025 * ridge_sign) * taper
            + micro_radius * micro_angle.sin();
        points.push(center + Vec3::new(lateral, 0.0, radial));
    }
    CurveOutput {
        points,
        texture_start: Some(d_gather + 0.01),
        drape: Some((Vec3::new(0.0, 0.0, -1.0), d_gather + 0.015)),
        resample_target: None,
    }
}

/// Braided bun: 3-strand braid coiled around a bun ring at the back tie.
pub(super) fn braided_bun_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let tight = parameters.tie_tightness;
    let bundle = bundle_offset(input, tie_pol, tie_azim, 0.004 + 0.010 * tight);
    let total_len = input.length.max(d_gather + 0.05);
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather + 0.03 {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, None);
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        total_len,
    );
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let outward = direction(tie_pol, tie_azim);
    let mut e1 = outward.cross(Vec3::Y);
    if e1.length_squared() < 1e-4 {
        e1 = Vec3::X;
    }
    e1 = e1.normalize();
    let e2 = outward.cross(e1).normalize_or_zero();
    let ring_center = tie + outward * (0.034 + 0.008 * tight);
    let ring_radius = 0.021 + 0.010 * hash_stream(input.seed, 0x77, 0);
    let axial = (hash_stream(input.seed, 0x79, 0) - 0.5) * 0.018;
    let turns = 1.2 + 1.2 * tight;
    let phase = hash_stream(input.seed, 0x33, 0) * TAU;
    let plait_len = 0.062 - 0.016 * tight;
    // Keep the braid over/under wiggle modest: the coil is a short, stiff
    // held-groom ring and large radial waves create contact-driven strain.
    let amplitude = 0.005 + 0.004 * tight;
    let slot = ((input.index as f32 + 0.5) / input.count as f32).sqrt();
    let strand = (input.index % 3) as f32;
    let strand_phase = strand * std::f32::consts::TAU / 3.0;
    let phase0 = hash_stream(input.seed, 0x55, 0) * 0.3;
    let micro_angle = hash_stream(input.seed, 0x5D, 0) * std::f32::consts::TAU;
    let micro_radius = 0.0018 + 0.0018 * slot;
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        let blend = smoothstep(u / 0.22);
        let angle = phase + TAU * turns * u;
        let arc = TAU * turns * ring_radius * u;
        let braid_angle = TAU * arc / plait_len + strand_phase + phase0;
        let radial = e1 * angle.cos() + e2 * angle.sin();
        let tangent = -e1 * angle.sin() + e2 * angle.cos();
        let over = (amplitude * (0.55 + 0.45 * slot) * braid_angle.sin()
            + micro_radius * micro_angle.cos())
            * blend;
        let across = (amplitude * 0.50 * braid_angle.cos() + strand * 0.0018) * blend
            + micro_radius * micro_angle.sin();
        let ring = ring_center
            + radial * (ring_radius + over)
            + tangent * across
            + outward * (axial + strand * 0.0015 * blend);
        points.push(tie.lerp(ring, blend));
    }
    CurveOutput::head_only(points, None)
}

/// Half-up bun: high bun coil for gathered top roots (lower hair stays loose).
pub(super) fn half_up_bun_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.12;
    let tight = parameters.tie_tightness;
    let bundle = bundle_offset(input, tie_pol, tie_azim, 0.004 + 0.010 * tight);
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather + 0.03 {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, None);
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let outward = direction(tie_pol, tie_azim);
    let mut e1 = outward.cross(Vec3::Y);
    if e1.length_squared() < 1e-4 {
        e1 = Vec3::X;
    }
    e1 = e1.normalize();
    let e2 = outward.cross(e1).normalize_or_zero();
    let ring_center = tie + outward * (0.030 + 0.008 * tight);
    let ring_radius = 0.016 + 0.011 * hash_stream(input.seed, 0x77, 0);
    let axial = (hash_stream(input.seed, 0x79, 0) - 0.5) * 0.016;
    let turns = 1.2 + 1.4 * tight;
    let phase = hash_stream(input.seed, 0x33, 0) * TAU;
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        let blend = smoothstep(u / 0.22);
        let angle = phase + TAU * turns * u;
        let ring =
            ring_center + (e1 * angle.cos() + e2 * angle.sin()) * ring_radius + outward * axial;
        points.push(tie.lerp(ring, blend));
    }
    CurveOutput::head_only(points, None)
}

/// Low loose chignon: larger, softer coil at the nape with a slight off-centre
/// tilt and one and a half visible turns.
pub(super) fn chignon_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
) -> CurveOutput {
    let tie_pol = tie_polar(input.tie_height);
    let tie_azim = -FRAC_PI_2;
    let d_gather = gather_distance(input.polar, input.azim, tie_pol, tie_azim);
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - parameters.tie_tightness) * 0.14;
    let tight = parameters.tie_tightness;
    let bundle = bundle_offset(input, tie_pol, tie_azim, 0.004 + 0.012 * tight);
    let mut points = Vec::with_capacity(CURVE_SAMPLES + 1);
    if input.length <= d_gather + 0.03 {
        gather_samples(
            &mut points,
            input,
            tie_pol,
            tie_azim,
            d_gather,
            puff,
            lift,
            bundle,
            input.length,
        );
        return CurveOutput::head_only(points, None);
    }
    gather_samples(
        &mut points,
        input,
        tie_pol,
        tie_azim,
        d_gather,
        puff,
        lift,
        bundle,
        input.length,
    );
    let tie = tie_point(tie_pol, tie_azim) + bundle;
    let outward = direction(tie_pol, tie_azim);
    let mut e1 = outward.cross(Vec3::Y);
    if e1.length_squared() < 1e-4 {
        e1 = Vec3::X;
    }
    e1 = e1.normalize();
    let e2 = outward.cross(e1).normalize_or_zero();
    let ring_center = tie + outward * (0.034 + 0.008 * tight) + e2 * 0.008;
    let ring_radius = 0.024 + 0.014 * hash_stream(input.seed, 0x77, 0);
    let axial = (hash_stream(input.seed, 0x79, 0) - 0.5) * 0.026;
    let turns = 1.0 + 1.0 * tight;
    let phase = hash_stream(input.seed, 0x33, 0) * TAU;
    let tail_samples = CURVE_SAMPLES - points.len() + 1;
    for i in 1..=tail_samples {
        let u = i as f32 / tail_samples as f32;
        let blend = smoothstep(u / 0.26);
        let angle = phase + TAU * turns * u;
        let ring =
            ring_center + (e1 * angle.cos() + e2 * angle.sin()) * ring_radius + outward * axial;
        points.push(tie.lerp(ring, blend));
    }
    CurveOutput::head_only(points, None)
}

/// Ring frame for a tie wrap: `(center, axis, base_radius)`.
fn wrap_frame(
    tie: TieStyle,
    tie_pol: f32,
    tie_azim: f32,
    tie_height: f32,
    tight: f32,
) -> (Vec3, Vec3, f32) {
    let radial = direction(tie_pol, tie_azim);
    let t = tie_point(tie_pol, tie_azim);
    match tie {
        TieStyle::Ponytail | TieStyle::HighPonytail | TieStyle::LowPonytail | TieStyle::HalfUp => {
            let p1 = if tie_height > 0.45 {
                t + radial * 0.045 + Vec3::new(0.0, 0.020, 0.0)
            } else {
                t + radial * 0.030 + Vec3::new(0.0, -0.020, 0.0)
            };
            let axis = (p1 - t).normalize_or_zero();
            (t + axis * 0.016, axis, 0.016 + 0.004 * tight)
        }
        TieStyle::Bun | TieStyle::LowBun | TieStyle::BraidedBun => {
            (t + radial * 0.032, radial, 0.026 + 0.004 * tight)
        }
        TieStyle::Chignon => (t + radial * 0.038, radial, 0.030 + 0.004 * tight),
        TieStyle::Braid | TieStyle::FishtailBraid => {
            let axis = Vec3::new(0.0, -1.0, -0.25).normalize();
            (t + axis * 0.016, axis, 0.015 + 0.004 * tight)
        }
        TieStyle::TwinTails => {
            let p1 = t + radial * 0.045 + Vec3::new(0.0, -0.010, -0.010);
            let axis = (p1 - t).normalize_or_zero();
            (t + axis * 0.014, axis, 0.015 + 0.004 * tight)
        }
        TieStyle::SpaceBuns => (t + radial * 0.034, radial, 0.024 + 0.004 * tight),
        TieStyle::HalfUpBun => {
            let p1 = t + radial * 0.045 + Vec3::new(0.0, 0.020, 0.0);
            let axis = (p1 - t).normalize_or_zero();
            (t + axis * 0.016, axis, 0.017 + 0.004 * tight)
        }
        _ => (t, Vec3::NEG_Z, 0.016),
    }
}

/// Plans the wrap/tie-band guides for a tied style: for each tie group the
/// guides with the shortest gather distance become short wrap coils that encircle
/// the gathered bundle at the tie (two staggered rows, full 360-degree coverage).
pub(super) fn plan_wraps(
    parameters: &HairParameters,
    recipe: &Recipe,
    tie_height: f32,
    follicles: &[Follicle],
) -> Vec<Option<WrapInput>> {
    let tie = parameters.resolved_tie();
    let mut plans = vec![None; follicles.len()];
    if matches!(
        tie,
        TieStyle::None
            | TieStyle::Auto
            | TieStyle::BraidedCrown
            | TieStyle::FrenchBraid
            | TieStyle::DutchBraid
    ) {
        return plans;
    }
    let count = follicles.len();
    let tight = parameters.tie_tightness;
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let puff = (1.0 - tight) * 0.12;
    let mut candidates: Vec<(u8, f32, usize, f32, f32, f32, f32)> = Vec::new();
    for (index, follicle) in follicles.iter().enumerate() {
        let local = (follicle.root - HEAD_CENTER) / HEAD_RADII;
        let local_len = local.length().max(1e-6);
        let polar = (local.y / local_len).clamp(-1.0, 1.0).acos();
        let azim = if local.x.abs() + local.z.abs() < 0.05 {
            -FRAC_PI_2
        } else {
            local.z.atan2(local.x)
        };
        let side = if follicle.root.x >= 0.0 { 1.0 } else { -1.0 };
        let (group, tie_pol, tie_azim, eligible) = match tie {
            TieStyle::Ponytail
            | TieStyle::HighPonytail
            | TieStyle::LowPonytail
            | TieStyle::Bun
            | TieStyle::LowBun
            | TieStyle::Braid
            | TieStyle::FishtailBraid
            | TieStyle::BraidedBun
            | TieStyle::Chignon => (0u8, tie_polar(tie_height), -FRAC_PI_2, true),
            TieStyle::HalfUp | TieStyle::HalfUpBun => {
                (0u8, tie_polar(tie_height), -FRAC_PI_2, polar < 0.95)
            }
            TieStyle::TwinTails => (
                if side > 0.0 { 1 } else { 2 },
                (1.35 - 0.35 * (tie_height - 0.75)).clamp(1.05, 1.65),
                if side > 0.0 { -0.25 } else { -PI + 0.25 },
                true,
            ),
            TieStyle::SpaceBuns => (
                if side > 0.0 { 1 } else { 2 },
                (0.95 - 0.30 * (tie_height - 0.75)).clamp(0.70, 1.20),
                if side > 0.0 { 0.65 } else { PI - 0.65 },
                true,
            ),
            _ => continue,
        };
        if !eligible {
            continue;
        }
        let d_gather = gather_distance(polar, azim, tie_pol, tie_azim);
        candidates.push((group, d_gather, index, polar, azim, tie_pol, tie_azim));
    }
    for group in [0u8, 1, 2] {
        let quota = if group == 0 { 12usize } else { 6 };
        let mut items: Vec<_> = candidates
            .iter()
            .filter(|(g, ..)| *g == group)
            .copied()
            .collect();
        items.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
        items.truncate(quota);
        let n = items.len();
        for (rank, (_, _, index, _, _, tie_pol, tie_azim)) in items.iter().enumerate() {
            let h1 = hash_stream((*index as u32) ^ 0x51a7, 0x77, 0);
            let h2 = hash_stream((*index as u32) ^ 0x51a7, 0x79, 0);
            let phase = rank as f32 * std::f32::consts::TAU / n as f32 + (h1 - 0.5) * 0.35;
            let turns = 0.62 + 0.28 * h2;
            let row = (rank % 2) as f32;
            let (center, axis, base_radius) =
                wrap_frame(tie, *tie_pol, *tie_azim, tie_height, tight);
            let (_, e1, e2) = tie_basis(*tie_pol, *tie_azim);
            let fraction = ((*index as f32 + 0.5) / count as f32).sqrt();
            let angle = *index as f32 * 2.399963;
            let bundle_radius = 0.004 + 0.012 * tight;
            let bundle = e1 * (bundle_radius * fraction * angle.cos())
                + e2 * (bundle_radius * fraction * angle.sin());
            plans[*index] = Some(WrapInput {
                tie_polar: *tie_pol,
                tie_azim: *tie_azim,
                center,
                axis,
                radius: base_radius * (0.88 + 0.24 * h1),
                axial: row * 0.006 + 0.001,
                phase,
                turns,
                puff,
                lift,
                bundle,
            });
        }
    }
    plans
}

/// Builds a wrap/tie-band guide: root → gather to the tie → spiral ring around
/// the bundle. The ring arc length overrides the style guide length.
pub(super) fn wrap_curve(
    parameters: &HairParameters,
    recipe: &Recipe,
    input: &GuideInput,
    wrap: WrapInput,
) -> CurveOutput {
    let lift = (recipe.lift + parameters.volume_lift).clamp(0.0, 1.0);
    let gather_count = 24usize;
    let ring_count = 56usize;
    let mut points = Vec::with_capacity(gather_count + ring_count + 2);
    for i in 0..=gather_count {
        let u = i as f32 / gather_count as f32;
        points.push(gather_point(
            input.root,
            input.polar,
            input.azim,
            wrap.tie_polar,
            wrap.tie_azim,
            u,
            wrap.puff,
            wrap.lift.max(lift * 0.5),
            wrap.bundle,
        ));
    }
    let mut e1 = wrap.axis.cross(Vec3::Y);
    if e1.length_squared() < 1e-4 {
        e1 = Vec3::X;
    }
    e1 = e1.normalize();
    let e2 = wrap.axis.cross(e1).normalize_or_zero();
    let ring_center = wrap.center + wrap.axis * wrap.axial;
    for i in 0..=ring_count {
        let v = i as f32 / ring_count as f32;
        let angle = wrap.phase + std::f32::consts::TAU * wrap.turns * v;
        let radius = wrap.radius * smoothstep(v / 0.18);
        points.push(ring_center + (e1 * angle.cos() + e2 * angle.sin()) * radius);
    }
    let mut arc = 0.0f32;
    for pair in points.windows(2) {
        arc += pair[0].distance(pair[1]);
    }
    let target = arc.max(0.08);
    CurveOutput {
        points,
        texture_start: None,
        drape: None,
        resample_target: Some(target),
    }
}
