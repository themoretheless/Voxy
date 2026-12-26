#include "frame_uniform.wgsl"

struct MeshUniform {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    emissive_pad: vec4<f32>,
    pbr: vec4<f32>,
};

@group(1) @binding(0) var<uniform> obj: MeshUniform;

@vertex
fn vs_main(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
    let world_rel = obj.model * vec4<f32>(pos, 1.0);
    return frame.light_view_proj * world_rel;
}
