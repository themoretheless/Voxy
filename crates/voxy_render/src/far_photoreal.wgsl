// Far-LOD macro chunk shader for the photoreal / bodycam HDR capture pass.
//
// Geometry matches `far_lod.wgsl` (macro cells scaled by `origin.w`; `macro_origin` is the
// camera-relative block origin), but the camera is the 320-byte `PhotorealCamera` uniform
// used by `voxel_photoreal.wgsl`, and the output is linear HDR (`Rgba16Float`).
//
// Consistent photoreal subset: the same overcast CIE sky radiance, cloud-break sun
// direction/radiance, material palette (rock/moss/soil/water), porous wet darkening,
// coarse macro AO, tactical flashlight hotspot/spill + GGX specular, and atmospheric fog
// as `voxel_photoreal.wgsl`, without the per-voxel light field / ray-marched sun shadow,
// FBM micro-relief, puddles, sky reflections or volumetric dust beam (far macro chunks
// carry no per-voxel light or fine surface detail).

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
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) material: u32,
    @location(2) normal: vec3<f32>,
    @location(3) ao: f32,
    @location(4) world_pos: vec3<f32>,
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
    return output;
}

fn d_ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 1e-5);
}

fn v_smith_ggx_correlated(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let gv = n_dot_l * sqrt(n_dot_v * n_dot_v * (1.0 - a2) + a2);
    let gl = n_dot_v * sqrt(n_dot_l * n_dot_l * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1e-5);
}

fn f_schlick(v_dot_h: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - v_dot_h, 0.0, 1.0), 5.0);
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
    let clearcoat_spec = d_ggx(n_dot_h, 0.045)
        * v_smith_ggx_correlated(n_dot_v, n_dot_l, 0.045)
        * f_schlick(v_dot_h, vec3<f32>(0.02)) * clearcoat_weight;
    let kd = (vec3<f32>(1.0) - f_schlick(v_dot_h, f0)) * (1.0 - clearcoat_weight * 0.25);
    let diffuse = kd * albedo / PI;
    return (diffuse + spec + clearcoat_spec) * led_radiance * n_dot_l;
}

fn shade_far(input: VertexOutput) -> vec4<f32> {
    let tex_sample = textureSample(materials, material_sampler, input.uv, i32(input.material));
    let n = normalize(input.normal);
    let to_cam = camera.camera_eye.xyz - input.world_pos;
    let cam_dist = length(to_cam);
    let view_dir = to_cam / max(cam_dist, 1e-4);
    let wetness = clamp(camera.flashlight_dir.w, 0.0, 1.0);

    // Terrain material palette shared with voxel_photoreal.wgsl (simplified: no FBM relief).
    let tex_luma = dot(tex_sample.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let tex_mod = clamp(0.78 + 0.35 * (tex_luma - 0.5), 0.55, 1.25);
    var base_albedo = vec3<f32>(0.32, 0.31, 0.30);
    var base_roughness = 0.78;
    var surface_wetness = wetness * 0.40;
    if (input.material == 1u) {
        base_albedo = mix(vec3<f32>(0.20, 0.22, 0.21), vec3<f32>(0.37, 0.32, 0.25), 0.5) * tex_mod;
        base_roughness = 0.86;
    } else if (input.material == 2u) {
        base_albedo = mix(vec3<f32>(0.09, 0.15, 0.07), vec3<f32>(0.25, 0.29, 0.14), 0.5) * tex_mod;
        base_roughness = 0.82;
    } else if (input.material == 3u) {
        base_albedo = mix(vec3<f32>(0.07, 0.045, 0.025), vec3<f32>(0.23, 0.16, 0.085), 0.5) * tex_mod;
        base_roughness = 0.92;
    } else if (input.material == 4u) {
        base_albedo = vec3<f32>(0.05, 0.07, 0.08);
        base_roughness = 0.03;
        surface_wetness = 1.0;
    } else {
        base_albedo = vec3<f32>(0.30, 0.29, 0.28) * tex_mod;
        base_roughness = 0.72;
    }
    let porous_albedo = pow(max(base_albedo, vec3<f32>(0.001)), vec3<f32>(1.38)) * 0.54;
    let albedo = mix(base_albedo, porous_albedo, surface_wetness);
    let roughness = mix(base_roughness, 0.030, surface_wetness * 0.6);
    let f0 = vec3<f32>(0.04);

    // CIE overcast sky hemisphere (coarse bent normal ≈ geometric normal, full sky exposure).
    let cie = 0.5 + 0.5 * n.y;
    let zenith = vec3<f32>(1.52, 1.70, 1.96);
    let ground = vec3<f32>(0.25, 0.21, 0.17);
    let sky_irradiance = mix(ground, zenith, clamp(0.30 + 0.70 * cie, 0.0, 1.0));
    let ao = mix(0.35, 1.0, input.ao);

    // Cloud-break sun: directional overcast lobe without the near ray-marched shadow.
    let sun_dir = normalize(vec3<f32>(0.42, 0.82, 0.38));
    let sun_radiance = vec3<f32>(2.95, 2.76, 2.48) * 0.55;
    let n_dot_l = max(dot(n, sun_dir), 0.0);
    let h = normalize(view_dir + sun_dir);
    let sun_spec = d_ggx(max(dot(n, h), 0.0), roughness)
        * v_smith_ggx_correlated(max(dot(n, view_dir), 1e-4), max(n_dot_l, 1e-4), roughness)
        * f_schlick(max(dot(view_dir, h), 0.0), f0)
        * n_dot_l;
    let sun_direct = (albedo / PI * n_dot_l + sun_spec) * sun_radiance;

    let flashlight_direct = evaluate_flashlight(
        input.world_pos, n, view_dir, albedo, roughness, f0, smoothstep(0.20, 0.80, surface_wetness));

    var hdr_color = albedo * sky_irradiance * ao * 0.85 + sun_direct + flashlight_direct;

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
