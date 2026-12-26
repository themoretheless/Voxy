#include "common.wgsl"
#include "pbr.wgsl"

struct ChunkUniform {
    rel_origin: vec4<f32>,
};

@group(1) @binding(0) var<uniform> chunk_u: ChunkUniform;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) pbr_ao: vec3<f32>,
    @location(4) emissive: vec3<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) rel_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) pbr_ao: vec3<f32>,
    @location(4) emissive: vec3<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let rel_pos = in.pos + chunk_u.rel_origin.xyz;
    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(rel_pos, 1.0);
    out.rel_pos = rel_pos;
    out.normal = in.normal;
    out.color = in.color;
    out.pbr_ao = in.pbr_ao;
    out.emissive = in.emissive;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let col = eval_pbr(
        in.rel_pos,
        in.normal,
        in.color,
        in.pbr_ao.x,
        in.pbr_ao.y,
        in.pbr_ao.z,
        in.emissive,
    );
    return vec4<f32>(col, 1.0);
}
