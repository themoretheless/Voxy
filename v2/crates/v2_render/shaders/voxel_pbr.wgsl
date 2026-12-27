#include "common.wgsl"
#include "pbr.wgsl"

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) pbr_ao: vec4<f32>,
    @location(4) emissive: vec3<f32>,
    // xyz = place relative to the camera, w = size of a cell
    @location(5) place: vec4<f32>,
    // Local lights that reach the chunk, one bit each.
    @location(6) lights: vec2<u32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) rel_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) pbr_ao: vec3<f32>,
    @location(4) emissive: vec3<f32>,
    // Light of the sky and of blocks in front of the face, 0 to 1.
    @location(5) @interpolate(flat) light: vec2<f32>,
    @location(6) @interpolate(flat) lights: vec2<u32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let rel_pos = in.pos * in.place.w + in.place.xyz;
    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(rel_pos, 1.0);
    out.rel_pos = rel_pos;
    out.normal = in.normal;
    out.color = in.color;
    out.pbr_ao = in.pbr_ao.xyz;
    let sky = floor(in.pbr_ao.w / 16.0);
    out.light = vec2<f32>(sky, in.pbr_ao.w - sky * 16.0) / 15.0;
    out.emissive = in.emissive;
    out.lights = in.lights;
    return out;
}

// Colour and strength of the light that blocks give off.
const GLOW: vec3<f32> = vec3<f32>(1.0, 0.72, 0.42);

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // The shadow map knows better where the sun gets to, but it ends not far from the viewer.
    beyond_shadows = step(1.0, in.light.x);
    let col = eval_pbr(
        in.rel_pos,
        in.normal,
        in.color,
        in.pbr_ao.x,
        in.pbr_ao.y,
        in.pbr_ao.z * max(in.light.x, 0.08),
        in.emissive + in.color * GLOW * in.light.y,
        in.lights,
    );
    return vec4<f32>(col, 1.0);
}
