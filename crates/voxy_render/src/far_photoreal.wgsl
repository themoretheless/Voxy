// Far-LOD macro chunk shader for the photoreal / bodycam HDR capture pass.
//
// Geometry matches `far_lod.wgsl` (macro cells scaled by `origin.w`; `macro_origin` is the
// camera-relative block origin), but the camera is the 320-byte `PhotorealCamera` uniform
// used by `voxel_photoreal.wgsl`, and the output is linear HDR (`Rgba16Float`).
//
// Fidelity: this shader now follows `voxel_photoreal.wgsl` for everything that does not
// need a per-voxel light volume: CIE overcast sky + cloud-break sun, rock/moss/soil/water
// palette with macro/medium/fine FBM detail, porous wet darkening, dual-lobe wet clearcoat
// (sun + flashlight + environment Fresnel), Tokuyoshi/Kaplanyan screen-space specular AA,
// puddle mask + concentric rain ripples, sky reflection approximation with Lagarde specular
// occlusion, IES tactical flashlight (hotspot/spill/ring + GGX/clearcoat), Henyey-Greenstein
// volumetric dust cone and overcast aerial-perspective fog.
//
// Coarse far lighting (round 27; documented in `far_lod.rs` / `far-lod.md`): each far quad
// carries a coarse `(sky, block, sun)` light sample in its `macro_light` vertex word.
// Sky/block light comes from transported derived chunk light (`LightVolume` nibbles) when
// available, otherwise from bounded coarse occupancy/emissive search; `sun` is a bounded
// macro horizon/occupancy march along the shared near sun direction (no per-voxel rays).
// `macro_light == 0` (legacy/no-light macros) selects the exact pre-round-27 formulas:
// sky exposure from coarse AO only, no block light, sun visibility from AO + sky exposure.
// Still far-only omissions: per-voxel light-field trilinear/bent-normal/ray-marched voxel
// sun shadow and puddle wall ray-march, and skin/hair/eye coat paths.

struct PhotorealCamera {
    view_proj: mat4x4<f32>,
    camera_eye: vec4<f32>,        // xyz: eye position, w: elapsed_seconds
    flashlight_pos: vec4<f32>,    // xyz: flashlight world pos, w: enabled (1.0 or 0.0)
    flashlight_dir: vec4<f32>,    // xyz: flashlight unit dir, w: wetness (0.0 .. 1.0)
    subject_spheres: array<vec4<f32>, 12>,
    viewport: vec4<f32>,
};

@group(0) @binding(0) var<uniform> camera: PhotorealCamera;
@group(1) @binding(0) var materials: texture_2d_array<f32>;
@group(1) @binding(1) var material_sampler: sampler;

const PI: f32 = 3.14159265359;

struct VertexInput {
    @builtin(vertex_index) vertex_index: u32,
    @location(0) origin: vec4<u32>,
    @location(1) extent_face: vec4<u32>,
    @location(2) material_layer: vec2<u32>,
    @location(3) ao_diagonal: vec4<u32>,
    @location(4) macro_origin: vec4<i32>,
    @location(5) macro_light: u32,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) material: u32,
    @location(2) normal: vec3<f32>,
    @location(3) ao: f32,
    @location(4) world_pos: vec3<f32>,
    @location(5) @interpolate(flat) light: vec4<f32>,
};

fn face_normal(face: u32) -> vec3<f32> {
    switch face {
        case 0u: { return vec3<f32>(-1.0, 0.0, 0.0); }
        case 1u: { return vec3<f32>( 1.0, 0.0, 0.0); }
        case 2u: { return vec3<f32>(0.0, -1.0, 0.0); }
        case 3u: { return vec3<f32>(0.0,  1.0, 0.0); }
        case 4u: { return vec3<f32>(0.0, 0.0, -1.0); }
        default: { return vec3<f32>(0.0, 0.0, 1.0); }
    }
}

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    let corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let flipped_corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let face = input.extent_face.z;
    var v_idx = input.vertex_index;
    if (face == 1u || face == 3u || face == 4u) {
        if (v_idx == 1u) { v_idx = 2u; }
        else if (v_idx == 2u) { v_idx = 1u; }
        else if (v_idx == 4u) { v_idx = 5u; }
        else if (v_idx == 5u) { v_idx = 4u; }
    }
    let corner = select(corners[v_idx], flipped_corners[v_idx],
        (input.ao_diagonal.w & 0x80u) != 0u);
    var axis_u = vec3<f32>(1.0, 0.0, 0.0);
    var axis_v = vec3<f32>(0.0, 1.0, 0.0);
    if (face == 0u || face == 1u) {
        axis_u = vec3<f32>(0.0, 0.0, 1.0);
        axis_v = vec3<f32>(0.0, 1.0, 0.0);
    } else if (face == 2u || face == 3u) {
        axis_u = vec3<f32>(1.0, 0.0, 0.0);
        axis_v = vec3<f32>(0.0, 0.0, 1.0);
    }
    let cell = f32(input.origin.w);
    let extent = vec2<f32>(f32(input.extent_face.x), f32(input.extent_face.y)) * cell;
    let local = vec3<f32>(input.macro_origin.xyz)
        + vec3<f32>(input.origin.xyz) * cell
        + axis_u * corner.x * extent.x
        + axis_v * corner.y * extent.y;
    let ao_values = vec4<f32>(input.ao_diagonal & vec4<u32>(0x7fu)) / 3.0;
    let ao = select(
        select(ao_values.x, ao_values.y, corner.x > 0.5),
        select(ao_values.w, ao_values.z, corner.x > 0.5),
        corner.y > 0.5,
    );
    var output: VertexOutput;
    output.position = camera.view_proj * vec4<f32>(local, 1.0);
    output.uv = corner * extent;
    output.material = input.material_layer.x;
    output.normal = face_normal(face);
    output.ao = ao;
    output.world_pos = local;
    // Coarse far light word (bits 0..8 sky, 8..16 block, 16..24 sun, bit 24 valid).
    let encoded = input.macro_light;
    output.light = vec4<f32>(
        f32(encoded & 0xFFu) / 255.0,
        f32((encoded >> 8u) & 0xFFu) / 255.0,
        f32((encoded >> 16u) & 0xFFu) / 255.0,
        f32((encoded >> 24u) & 0x1u),
    );
    return output;
}

// ============================================================================
// Procedural Detail, BRDF, Specular AA and Flashlight Helpers
// (same formulas as voxel_photoreal.wgsl so far and near terrain match)
// ============================================================================

fn hash31(p3_in: vec3<f32>) -> f32 {
    var p3 = fract(p3_in * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn value_noise_3d(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash31(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));
    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);
    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);
    return mix(nxy0, nxy1, u.z);
}

fn fbm3(p_in: vec3<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var amp = 0.5;
    for (var i: i32 = 0; i < 4; i = i + 1) {
        v += amp * value_noise_3d(p);
        p = p * 2.07 + vec3<f32>(13.1, 7.7, 19.3);
        amp *= 0.5;
    }
    return v;
}

fn gtao_multibounce(visibility: f32, albedo: vec3<f32>) -> vec3<f32> {
    let a = 2.0404 * albedo - 0.3324;
    let b = -4.7951 * albedo + 0.6417;
    let c = 2.7552 * albedo + 0.6903;
    let x = vec3<f32>(visibility);
    return max(x, ((x * a + b) * x + c) * x);
}

fn compute_specular_occlusion(n_dot_v: f32, ao: f32, roughness: f32) -> f32 {
    return clamp(pow(n_dot_v + ao, exp2(-16.0 * roughness - 1.0)) - 1.0 + ao, 0.0, 1.0);
}

fn geometric_specular_aa(normal: vec3<f32>, base_roughness: f32) -> f32 {
    let dndx = dpdx(normal);
    let dndy = dpdy(normal);
    let variance = 0.25 * (dot(dndx, dndx) + dot(dndy, dndy));
    let kernel_roughness2 = min(2.0 * variance, 0.18);
    let alpha = base_roughness * base_roughness;
    let filtered_alpha2 = clamp(alpha * alpha + kernel_roughness2, 0.0016, 1.0);
    return sqrt(sqrt(filtered_alpha2));
}

fn d_ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 1e-6);
}

fn v_smith_ggx_correlated(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    let a2 = roughness * roughness * roughness * roughness;
    let gv = n_dot_l * sqrt(n_dot_v * n_dot_v * (1.0 - a2) + a2);
    let gl = n_dot_v * sqrt(n_dot_l * n_dot_l * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1e-5);
}

fn f_schlick(v_dot_h: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - v_dot_h, 0.0, 1.0), 5.0);
}

fn hg_phase(cos_theta: f32, g: f32) -> f32 {
    let g2 = g * g;
    let denom = pow(max(1.0 + g2 - 2.0 * g * cos_theta, 1e-4), 1.5);
    return (1.0 - g2) / (4.0 * PI * denom);
}

fn evaluate_flashlight(
    world_pos: vec3<f32>,
    normal: vec3<f32>,
    view_dir: vec3<f32>,
    albedo: vec3<f32>,
    roughness: f32,
    f0: vec3<f32>,
    clearcoat_weight: f32,
) -> vec3<f32> {
    if (camera.flashlight_pos.w < 0.5) {
        return vec3<f32>(0.0);
    }
    let to_light = camera.flashlight_pos.xyz - world_pos;
    let dist_sq = dot(to_light, to_light);
    let dist = sqrt(dist_sq);
    let l = to_light / max(dist, 1e-4);
    let spot_cos = dot(-l, normalize(camera.flashlight_dir.xyz));
    let hotspot = pow(smoothstep(0.955, 0.996, spot_cos), 2.2) * 3.8;
    let spill = pow(smoothstep(0.58, 0.94, spot_cos), 1.35) * 0.48;
    let ring = smoothstep(0.62, 0.66, spot_cos) * (1.0 - smoothstep(0.66, 0.71, spot_cos)) * 0.14;
    let range = 38.0;
    let window = pow(max(1.0 - pow(dist / range, 4.0), 0.0), 2.0);
    let attenuation = window / (dist_sq + 0.35);
    let led_radiance = vec3<f32>(0.94, 0.97, 1.05) * 26.0 * (hotspot + spill + ring) * attenuation;
    let n_dot_l = max(dot(normal, l), 0.0);
    if (n_dot_l <= 0.0) {
        return vec3<f32>(0.0);
    }
    let n_dot_v = max(dot(normal, view_dir), 1e-4);
    let h = normalize(view_dir + l);
    let n_dot_h = max(dot(normal, h), 0.0);
    let v_dot_h = max(dot(view_dir, h), 0.0);
    let spec = d_ggx(n_dot_h, roughness) * v_smith_ggx_correlated(n_dot_v, n_dot_l, roughness)
        * f_schlick(v_dot_h, f0);
    // Clearcoat water film specular lobe
    let clearcoat_spec = d_ggx(n_dot_h, 0.045)
        * v_smith_ggx_correlated(n_dot_v, n_dot_l, 0.045)
        * f_schlick(v_dot_h, vec3<f32>(0.02)) * clearcoat_weight;
    let kd = (vec3<f32>(1.0) - f_schlick(v_dot_h, f0)) * (1.0 - clearcoat_weight * 0.25);
    let diffuse = kd * albedo / PI;
    return (diffuse + spec + clearcoat_spec) * led_radiance * n_dot_l;
}

fn flashlight_dust(ray_origin: vec3<f32>, surface_pos: vec3<f32>, steps: i32) -> vec3<f32> {
    if (camera.flashlight_pos.w < 0.5) {
        return vec3<f32>(0.0);
    }
    let to_surface = surface_pos - ray_origin;
    let max_dist = min(length(to_surface), 16.0);
    if (max_dist <= 0.65) {
        return vec3<f32>(0.0);
    }
    let ray_dir = to_surface / max(length(to_surface), 1e-4);
    let light_dir = normalize(camera.flashlight_dir.xyz);
    var accum = vec3<f32>(0.0);
    let start_dist = 0.65;
    let step_len = (max_dist - start_dist) / f32(steps);
    for (var i: i32 = 0; i < steps; i = i + 1) {
        let t = start_dist + (f32(i) + 0.5) * step_len;
        let sample_p = ray_origin + ray_dir * t;
        let l_vec = camera.flashlight_pos.xyz - sample_p;
        let d2 = dot(l_vec, l_vec);
        let d = sqrt(d2);
        let l = l_vec / max(d, 1e-4);
        let spot_cos = dot(-l, light_dir);
        let cone = pow(smoothstep(0.84, 0.992, spot_cos), 2.4);
        if (cone > 0.001) {
            let phase = hg_phase(dot(-ray_dir, l), 0.72);
            let dust = 0.45 + 0.85 * value_noise_3d(
                sample_p * 2.8 + vec3<f32>(0.0, camera.camera_eye.w * 0.15, 0.0));
            let atten = cone / (d2 + 1.85);
            accum += vec3<f32>(0.90, 0.95, 1.05) * atten * phase * dust * step_len;
        }
    }
    return accum * 0.11;
}

fn shade_far(input: VertexOutput) -> vec4<f32> {
    let tex_sample = textureSample(materials, material_sampler, input.uv, i32(input.material));
    let geom_n = normalize(input.normal);
    let raw_ao = clamp(input.ao, 0.0, 1.0);

    // Multi-scale world-space FBM detail (same palette/relief calibration as near).
    // `camera.viewport.z > 0.5` selects the opt-in far-detail LOD (`--far-photoreal-fast`):
    // single-octave macro/fine noise, a one-octave analytic normal gradient, no mineral
    // stain and a 2-step dust cone instead of 4-octave FBM + 3x finite differences + 8
    // dust steps. Palette, puddles/clearcoat, reflection, flashlight and fog stay shared.
    let fast = camera.viewport.z > 0.5;
    let p_fine = input.world_pos * 6.5;
    var detail_fine = 0.0;
    var detail_micro = 0.5;
    var detail_macro = 0.0;
    var detail_stain = 0.5;
    var fbm_grad = vec3<f32>(0.0);
    if (fast) {
        detail_macro = value_noise_3d(input.world_pos * 0.42);
        detail_fine = value_noise_3d(p_fine * 0.62);
        let lp = input.world_pos * 3.4;
        let ln0 = value_noise_3d(lp);
        let leps = 0.09;
        fbm_grad = vec3<f32>(
            value_noise_3d(lp + vec3<f32>(leps, 0.0, 0.0)) - ln0,
            value_noise_3d(lp + vec3<f32>(0.0, leps, 0.0)) - ln0,
            value_noise_3d(lp + vec3<f32>(0.0, 0.0, leps)) - ln0
        ) / leps * 0.55;
    } else {
        detail_fine = fbm3(p_fine);
        detail_micro = value_noise_3d(input.world_pos * 26.0);
        detail_macro = fbm3(input.world_pos * 0.42);
        detail_stain = fbm3(input.world_pos * vec3<f32>(0.85, 2.2, 0.85));
        let eps = 0.035;
        let df_dx = (fbm3(p_fine + vec3<f32>(eps, 0.0, 0.0)) - detail_fine)
            + 0.32 * (value_noise_3d((input.world_pos + vec3<f32>(eps * 0.25, 0.0, 0.0)) * 26.0) - detail_micro);
        let df_dy = (fbm3(p_fine + vec3<f32>(0.0, eps, 0.0)) - detail_fine)
            + 0.32 * (value_noise_3d((input.world_pos + vec3<f32>(0.0, eps * 0.25, 0.0)) * 26.0) - detail_micro);
        let df_dz = (fbm3(p_fine + vec3<f32>(0.0, 0.0, eps)) - detail_fine)
            + 0.32 * (value_noise_3d((input.world_pos + vec3<f32>(0.0, 0.0, eps * 0.25)) * 26.0) - detail_micro);
        fbm_grad = vec3<f32>(df_dx, df_dy, df_dz) / eps;
    }

    let tex_luma = dot(tex_sample.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let tex_mod = clamp(0.78 + 0.35 * (tex_luma - 0.5), 0.55, 1.25);
    var base_albedo = vec3<f32>(0.32, 0.31, 0.30);
    var base_roughness = 0.78;
    var wetness = clamp(camera.flashlight_dir.w, 0.0, 1.0);
    if (input.material == 4u) {
        wetness = 1.0;
    }

    if (input.material == 1u) {
        let rock_cold = vec3<f32>(0.20, 0.22, 0.21);
        let rock_warm = vec3<f32>(0.37, 0.32, 0.25);
        let minerals = smoothstep(0.62, 0.86, detail_stain);
        let tint = mix(rock_cold, rock_warm, detail_macro);
        base_albedo = tint * (0.77 + 0.38 * detail_fine) * (0.90 + 0.18 * detail_micro);
        base_albedo = mix(base_albedo, vec3<f32>(0.35, 0.34, 0.29), minerals * 0.18);
        base_roughness = clamp(0.82 + detail_micro * 0.12 - minerals * 0.08, 0.70, 0.97);
    } else if (input.material == 2u) {
        let moss_dark = vec3<f32>(0.09, 0.15, 0.07);
        let moss_olive = vec3<f32>(0.25, 0.29, 0.14);
        base_albedo = mix(moss_dark, moss_olive, detail_macro) * tex_mod * (0.72 + 0.48 * detail_fine);
        base_roughness = clamp(0.86 - 0.15 * detail_fine, 0.45, 0.96);
    } else if (input.material == 3u) {
        let soil_dark = vec3<f32>(0.07, 0.045, 0.025);
        let soil_light = vec3<f32>(0.23, 0.16, 0.085);
        base_albedo = mix(soil_dark, soil_light, detail_macro)
            * (0.72 + 0.48 * detail_fine) * (0.85 + 0.30 * detail_micro);
        base_roughness = clamp(0.88 + 0.10 * detail_fine, 0.85, 0.99);
    } else if (input.material == 4u) {
        base_albedo = vec3<f32>(0.05, 0.07, 0.08) * (0.85 + 0.3 * detail_fine);
        base_roughness = 0.03;
    } else {
        base_albedo = vec3<f32>(0.30, 0.29, 0.28) * tex_mod * (0.80 + 0.36 * detail_fine);
        base_roughness = 0.72;
    }

    // Upward-facing surfaces accumulate rain puddles in low macro-noise pockets.
    let up_facing = clamp(geom_n.y, 0.0, 1.0);
    let puddle_mask = up_facing * smoothstep(0.40, 0.64, 1.0 - detail_macro) * wetness;
    let surface_wetness = clamp(wetness * 0.40 + puddle_mask * 0.90, 0.0, 1.0);

    // Concentric capillary raindrop ripples on standing water / puddles.
    if (!fast && (puddle_mask > 0.15 || input.material == 4u)) {
        let ripple_cell = floor(input.world_pos.xz * 1.8);
        let ripple_center = (ripple_cell + vec2<f32>(0.5, 0.5)) / 1.8;
        let ripple_dist = length(input.world_pos.xz - ripple_center);
        let ripple_phase = fract(camera.camera_eye.w * 0.85 + hash31(vec3<f32>(ripple_cell, 3.7)));
        let ring_wave = sin((ripple_dist - ripple_phase * 0.45) * 48.0)
            * exp(-ripple_dist * 9.0) * (1.0 - ripple_phase);
        let dir_xz = normalize(input.world_pos.xz - ripple_center + vec2<f32>(1e-4));
        fbm_grad += vec3<f32>(dir_xz.x, 0.0, dir_xz.y) * ring_wave * 0.35;
    }

    // Project FBM gradient onto the tangent plane; flatten relief over puddles.
    let tangent_grad = fbm_grad - geom_n * dot(fbm_grad, geom_n);
    let relief_scale = (1.0 - puddle_mask * 0.88) * 0.105;
    let n = normalize(geom_n - tangent_grad * relief_scale);

    // Porous dielectric darkening in water film, puddle roughness -> water mirror.
    let porous_albedo = pow(max(base_albedo, vec3<f32>(0.001)), vec3<f32>(1.38)) * 0.54;
    let albedo = mix(base_albedo, porous_albedo, surface_wetness);
    let raw_roughness = mix(base_roughness, 0.030, puddle_mask);
    var roughness = raw_roughness;
    if (!fast) {
        roughness = geometric_specular_aa(n, raw_roughness);
    }
    let clearcoat_weight = smoothstep(0.20, 0.80, surface_wetness);

    let to_cam = camera.camera_eye.xyz - input.world_pos;
    let cam_dist = length(to_cam);
    let view_dir = to_cam / max(cam_dist, 1e-4);
    let n_dot_v = max(dot(n, view_dir), 1e-4);
    let f0 = vec3<f32>(0.04);
    let multibounce_ao = gtao_multibounce(raw_ao, albedo);

    // Legacy fallback: overcast sky exposure from coarse AO only (exact pre-round-27).
    let fallback_sky_exposure = clamp(0.62 + 0.38 * raw_ao, 0.0, 1.0);
    let has_coarse_light = input.light.w > 0.5;
    let sky_exposure = select(
        fallback_sky_exposure,
        clamp(input.light.x, 0.05, 1.0),
        has_coarse_light,
    );
    let zenith_radiance = vec3<f32>(1.52, 1.70, 1.96) * (0.14 + 0.86 * sky_exposure);
    let ground_bounce = vec3<f32>(0.25, 0.21, 0.17) * (0.16 + 0.84 * sky_exposure);
    let cie_factor = (1.0 + 2.0 * max(n.y, 0.0)) / 3.0;
    let sky_irradiance = mix(ground_bounce, zenith_radiance, clamp(0.30 + 0.70 * cie_factor, 0.0, 1.0));

    // Cloud-break sun: coarse horizon/occupancy shadow sample multiplies the AO/sky term;
    // no-light quads keep the exact legacy AO + sky-exposure visibility.
    let sun_dir = normalize(vec3<f32>(0.42, 0.82, 0.38));
    let sun_visibility = select(
        smoothstep(0.34, 0.86, fallback_sky_exposure) * raw_ao,
        smoothstep(0.34, 0.86, sky_exposure) * raw_ao * input.light.z,
        has_coarse_light,
    );
    let sun_radiance = vec3<f32>(2.95, 2.76, 2.48) * sun_visibility;
    let n_dot_l = max(dot(n, sun_dir), 0.0);
    let h_sun = normalize(view_dir + sun_dir);
    let sun_spec = d_ggx(max(dot(n, h_sun), 0.0), roughness)
        * v_smith_ggx_correlated(n_dot_v, max(n_dot_l, 1e-4), roughness)
        * f_schlick(max(dot(view_dir, h_sun), 0.0), f0)
        * n_dot_l;
    let sun_direct = (albedo / PI * n_dot_l + sun_spec) * sun_radiance;

    // Sky reflection approximation with Lagarde specular occlusion (no puddle ray-march).
    let refl_dir = reflect(-view_dir, n);
    let spec_ao = compute_specular_occlusion(n_dot_v, raw_ao, roughness);
    let sky_refl_luma = (1.0 + 2.0 * max(refl_dir.y, 0.0)) / 3.0;
    let env_radiance = mix(ground_bounce * 0.70, zenith_radiance * 1.72, sky_refl_luma);
    let env_fresnel = f_schlick(n_dot_v, mix(f0, vec3<f32>(0.025), clearcoat_weight * 0.68));
    let env_specular = env_radiance * env_fresnel * spec_ao * (1.0 - roughness * 0.68);

    // Tactical flashlight (dual-lobe GGX + wet clearcoat) and volumetric dust cone.
    let flashlight_direct = evaluate_flashlight(
        input.world_pos, n, view_dir, albedo, roughness, f0, clearcoat_weight)
        * mix(0.42, 1.0, raw_ao);
    let dust_steps = select(8, 2, fast);
    let volumetric_beam = flashlight_dust(camera.camera_eye.xyz, input.world_pos, dust_steps);

    // Coarse warm block light (same near emission curve) when a coarse light sample exists;
    // legacy/no-light quads add nothing (exact pre-round-27 output).
    let block_light = select(
        vec3<f32>(0.0),
        pow(clamp(input.light.y, 0.0, 1.0), 1.45) * vec3<f32>(3.35, 2.15, 1.08),
        has_coarse_light,
    );
    var hdr_color = albedo * (sky_irradiance + block_light) * multibounce_ao
        + sun_direct + env_specular + flashlight_direct + volumetric_beam;

    // Same atmospheric overcast aerial perspective as the near photoreal shader.
    let fog_factor = 1.0 - exp(-max(cam_dist - 4.0, 0.0) * 0.0055);
    hdr_color = mix(hdr_color, vec3<f32>(1.18, 1.28, 1.44), clamp(fog_factor, 0.0, 0.75));

    let alpha = select(tex_sample.a, 0.85, input.material == 4u);
    return vec4<f32>(max(hdr_color, vec3<f32>(0.0)), alpha);
}

@fragment
fn fs_opaque(input: VertexOutput) -> @location(0) vec4<f32> {
    let shaded = shade_far(input);
    return vec4<f32>(shaded.rgb, 1.0);
}

@fragment
fn fs_cutout(input: VertexOutput) -> @location(0) vec4<f32> {
    let albedo = textureSample(materials, material_sampler, input.uv, i32(input.material));
    if (albedo.a < 0.5) {
        discard;
    }
    let shaded = shade_far(input);
    return vec4<f32>(shaded.rgb, 1.0);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return shade_far(input);
}
