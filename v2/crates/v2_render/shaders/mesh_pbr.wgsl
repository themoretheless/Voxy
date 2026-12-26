#include "common.wgsl"
#include "pbr.wgsl"

struct MeshUniform {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    emissive_pad: vec4<f32>,
    // x = roughness, y = metallic
    pbr: vec4<f32>,
};

@group(1) @binding(0) var<uniform> obj: MeshUniform;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) rel_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>) -> VsOut {
    let world_rel = obj.model * vec4<f32>(pos, 1.0);
    let m3 = mat3x3<f32>(obj.model[0].xyz, obj.model[1].xyz, obj.model[2].xyz);
    var out: VsOut;
    out.clip_pos = frame.view_proj * world_rel;
    out.rel_pos = world_rel.xyz;
    out.normal = normalize(m3 * normal);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let col = eval_pbr(
        in.rel_pos,
        in.normal,
        obj.base_color.rgb,
        obj.pbr.x,
        obj.pbr.y,
        1.0,
        obj.emissive_pad.rgb,
    );
    return vec4<f32>(col, 1.0);
}
