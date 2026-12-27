#include "common.wgsl"

struct FullscreenOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) idx: u32) -> FullscreenOut {
    let x = f32((idx << 1u) & 2u);
    let y = f32(idx & 2u);
    var out: FullscreenOut;
    out.clip_pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.9999, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

@fragment
fn fs_sky(in: FullscreenOut) -> @location(0) vec4<f32> {
    let ndc = vec2<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
    let far_p = frame.inv_view_proj * vec4<f32>(ndc, 1.0, 1.0);
    // Without perspective the ray does not start at the camera.
    let near_p = frame.inv_view_proj * vec4<f32>(ndc, 0.0, 1.0);
    let dir = normalize(far_p.xyz / far_p.w - near_p.xyz / near_p.w);
    let h = clamp(dir.y, -1.0, 1.0);
    var sky = mix(frame.sky_horizon.rgb, frame.sky_zenith.rgb, pow(clamp(h, 0.0, 1.0), 0.55));
    if (h < 0.0) {
        sky = mix(frame.sky_horizon.rgb, frame.ground_color.rgb, clamp(-h * 2.5, 0.0, 1.0));
    }
    let sun_dir = normalize(frame.sun_dir.xyz);
    let s = max(dot(dir, sun_dir), 0.0);
    let halo = pow(s, 18.0) * 0.45 + pow(s, 512.0) * 4.0;
    sky = sky + frame.sun_color.rgb * halo;
    return vec4<f32>(sky, 1.0);
}
