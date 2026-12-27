#include "common.wgsl"

struct FogBox {
    // Relative to the camera, w = extinction per metre
    center: vec4<f32>,
    // w = share of the light that is scattered
    half: vec4<f32>,
    // Turns the world into the space of the box.
    turn: vec4<f32>,
    // x = asymmetry, y = samples
    more: vec4<f32>,
};

@group(1) @binding(0) var<uniform> boxes: array<FogBox, 8>;
@group(1) @binding(1) var depth_map: texture_depth_2d;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) @interpolate(flat) box_index: u32,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32, @builtin(instance_index) box_index: u32) -> VsOut {
    var out: VsOut;
    let corner = vec2<f32>(f32((idx << 1u) & 2u), f32(idx & 2u));
    out.clip_pos = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    out.box_index = box_index;
    return out;
}

fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

// Metres from a point in the box to where it ends in a direction.
fn way_out(origin: vec3<f32>, dir: vec3<f32>, half: vec3<f32>) -> f32 {
    let far = select((sign(dir) * half - origin) / dir, vec3<f32>(1e9), abs(dir) < vec3<f32>(1e-7));
    return max(min(far.x, min(far.y, far.z)), 0.0);
}

fn sun_reaches(rel_pos: vec3<f32>) -> f32 {
    let at = (frame.light_view_proj * vec4<f32>(rel_pos, 1.0)).xyz;
    if (any(abs(at.xy) > vec2<f32>(1.0)) || at.z < 0.0 || at.z > 1.0) {
        return 1.0;
    }
    let uv = vec2<f32>(at.x * 0.5 + 0.5, 0.5 - at.y * 0.5);
    return textureSampleCompareLevel(shadow_map, shadow_sampler, uv, at.z - 0.0007);
}

// How much light goes on along the view ray in all directions, per light that falls in.
fn phase(g: f32, cosine: f32) -> f32 {
    let d = 1.0 + g * g - 2.0 * g * cosine;
    return (1.0 - g * g) / (12.566370614 * d * sqrt(d));
}

// rgb = light that the fog sends here, a = share of the light behind it that comes through
@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let fog = boxes[in.box_index];
    let pixel = in.clip_pos.xy;
    let depth = textureLoad(depth_map, vec2<i32>(pixel), 0);
    let ndc = vec2<f32>(pixel.x / frame.params.z * 2.0 - 1.0, 1.0 - pixel.y / frame.params.w * 2.0);
    let far = frame.inv_view_proj * vec4<f32>(ndc, depth, 1.0);
    let end = far.xyz / far.w;
    // Without perspective the ray does not start at the camera.
    let near = frame.inv_view_proj * vec4<f32>(ndc, 0.0, 1.0);
    let start = near.xyz / near.w * frame.ground_color.w;
    let reach = length(end - start);
    let dir = (end - start) / reach;

    let origin = turned(fog.turn, start - fog.center.xyz);
    let ray = turned(fog.turn, dir);
    let half = fog.half.xyz;
    let is_along = abs(ray) < vec3<f32>(1e-7);
    if (any(is_along & (abs(origin) >= half))) {
        discard;
    }
    let a = select((-half - origin) / ray, vec3<f32>(-1e9), is_along);
    let b = select((half - origin) / ray, vec3<f32>(1e9), is_along);
    let near_side = min(a, b);
    let far_side = max(a, b);
    let first = max(max(near_side.x, max(near_side.y, near_side.z)), 0.0);
    let last = min(min(far_side.x, min(far_side.y, far_side.z)), reach);
    if (last <= first) {
        discard;
    }

    let extinction = fog.center.w;
    let through = exp(-extinction * (last - first));
    let sun = normalize(frame.sun_dir.xyz);
    let sun_in_box = turned(fog.turn, sun);
    let count = fog.more.y;
    let piece = (last - first) / count;
    let tau = extinction * piece;
    var before = 0.0;
    var to_sun = extinction * way_out(origin + ray * first, sun_in_box, half);
    var light = 0.0;
    for (var i = 0.0; i < count; i += 1.0) {
        // Between its ends the light on the way changes evenly, so a piece is summed exactly.
        let at_end = first + piece * (i + 1.0);
        let next_to_sun = extinction * way_out(origin + ray * at_end, sun_in_box, half);
        let change = tau + next_to_sun - to_sun;
        let size = abs(change);
        let share = select((1.0 - exp(-size)) / size, 1.0 - 0.5 * size, size < 1e-3);
        let least = before + to_sun + min(change, 0.0);
        light += sun_reaches(start + dir * (at_end - 0.5 * piece)) * tau * share * exp(-least);
        before += tau;
        to_sun = next_to_sun;
    }
    let scattered = frame.params.y * fog.half.w * phase(fog.more.x, dot(dir, sun)) * light;
    return vec4<f32>(frame.sun_color.rgb * frame.sun_color.w * scattered, through);
}
