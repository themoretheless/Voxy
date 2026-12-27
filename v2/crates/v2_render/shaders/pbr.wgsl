const PI: f32 = 3.14159265359;

fn distribution_ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 1e-5);
}

fn geometry_schlick_ggx(n_dot_v: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return n_dot_v / max(n_dot_v * (1.0 - k) + k, 1e-5);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn sample_shadow(rel_pos: vec3<f32>, n: vec3<f32>) -> f32 {
    let light_dir = normalize(frame.sun_dir.xyz);
    let slope_bias = max(0.0025 * (1.0 - dot(n, light_dir)), 0.0007);
    let biased_pos = rel_pos + n * 0.04;
    let clip = frame.light_view_proj * vec4<f32>(biased_pos, 1.0);
    let ndc = clip.xyz / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let depth = ndc.z - slope_bias;

    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || ndc.z < 0.0 || ndc.z > 1.0) {
        return 1.0;
    }

    let texel = 1.0 / 2048.0;
    var vis = 0.0;
    for (var y: i32 = -1; y <= 1; y = y + 1) {
        for (var x: i32 = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel;
            vis = vis + textureSampleCompareLevel(shadow_map, shadow_sampler, uv + offset, depth);
        }
    }
    return vis / 9.0;
}

fn sample_env_radiance(dir_in: vec3<f32>, roughness: f32) -> vec3<f32> {
    let dir = normalize(dir_in);
    let sun_dir = normalize(frame.sun_dir.xyz);
    let warm_horizon = mix(frame.sky_horizon.rgb, frame.sun_color.rgb * 0.55, 0.35);
    let upper = mix(
        warm_horizon,
        frame.sky_zenith.rgb,
        pow(clamp(dir.y, 0.0, 1.0), 0.55),
    );
    let lower = mix(
        frame.ground_color.rgb * 1.45,
        frame.ground_color.rgb * 0.55,
        clamp(-dir.y * 1.6, 0.0, 1.0),
    );
    let blend_y = smoothstep(-0.08 - roughness * 0.25, 0.08 + roughness * 0.25, dir.y);
    let sharp_env = mix(lower, upper, blend_y);
    let avg_env = (frame.sky_zenith.rgb + warm_horizon + frame.ground_color.rgb * 1.25) / 3.0;
    let base_env = mix(sharp_env, avg_env, roughness * roughness);

    let lobe_pow = mix(128.0, 4.0, roughness);
    let lobe_gain = mix(1.4, 0.25, roughness);
    let sun_lobe = pow(max(dot(dir, sun_dir), 0.0), lobe_pow) * frame.sun_color.rgb * lobe_gain;
    return base_env + sun_lobe;
}

fn eval_pbr(
    rel_pos: vec3<f32>,
    n_in: vec3<f32>,
    albedo: vec3<f32>,
    roughness_in: f32,
    metallic: f32,
    ao: f32,
    emissive: vec3<f32>,
) -> vec3<f32> {
    let n = normalize(n_in);
    let v = normalize(-rel_pos);
    let l = normalize(frame.sun_dir.xyz);
    let h = normalize(v + l);
    let roughness = clamp(roughness_in, 0.04, 1.0);

    let n_dot_l = max(dot(n, l), 0.0);
    let n_dot_v = max(dot(n, v), 0.001);
    let n_dot_h = max(dot(n, h), 0.0);
    let h_dot_v = max(dot(h, v), 0.0);

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let ndf = distribution_ggx(n_dot_h, roughness);
    let g = geometry_schlick_ggx(n_dot_v, roughness) * geometry_schlick_ggx(n_dot_l, roughness);
    let f = fresnel_schlick(h_dot_v, f0);

    let specular = (ndf * g * f) / max(4.0 * n_dot_v * n_dot_l, 0.001);
    let k_d = (vec3<f32>(1.0) - f) * (1.0 - metallic);
    let shadow = sample_shadow(rel_pos, n);
    let direct = (k_d * albedo / PI + specular) * frame.sun_color.rgb * frame.sun_color.w * n_dot_l * shadow;

    // Hemisphere ambient IBL approximation from sky zenith/horizon + ground bounce.
    let hemi = n.y * 0.5 + 0.5;
    let sky_irr = mix(frame.sky_horizon.rgb, frame.sky_zenith.rgb, clamp(n.y * 0.6 + 0.4, 0.0, 1.0));
    let amb_irr = mix(frame.ground_color.rgb, sky_irr, hemi);
    let diffuse_ibl = amb_irr * albedo * (1.0 - metallic) * 0.58 * ao;

    // Split-band procedural IBL reflection with roughness-attenuated Fresnel.
    let r = reflect(-v, n);
    let f_ibl = f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * pow(clamp(1.0 - n_dot_v, 0.0, 1.0), 5.0);
    let spec_ibl = sample_env_radiance(r, roughness) * f_ibl * ao;

    var color = direct + diffuse_ibl + spec_ibl + emissive;

    return mix(color, frame.fog_color.rgb, fog_amount(rel_pos));
}

// Exponential aerial perspective fog.
fn fog_amount(rel_pos: vec3<f32>) -> f32 {
    let fog_factor = 1.0 - exp(-pow(length(rel_pos) * frame.params.x, 1.6));
    return clamp(fog_factor, 0.0, 0.88);
}

// Light that the tonemap pass turns into exactly this colour, apart from the fog before it.
fn show_unlit(color: vec3<f32>, rel_pos: vec3<f32>) -> vec3<f32> {
    let fog = tonemap_agx(frame.fog_color.rgb);
    let y = mix(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)), fog, fog_amount(rel_pos));
    let a = 2.51 - 2.43 * y;
    let b = 0.03 - 0.59 * y;
    return (sqrt(b * b + 4.0 * a * 0.14 * y) - b) / (2.0 * a);
}

// AgX-inspired curve for pleasing highlight roll-off without harsh channel clipping.
fn tonemap_agx(hdr: vec3<f32>) -> vec3<f32> {
    let x = max(hdr, vec3<f32>(0.0));
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}
