#include "frame_uniform.wgsl"

struct ChunkUniform {
    rel_origin: vec4<f32>,
};

@group(1) @binding(0) var<uniform> chunk_u: ChunkUniform;

@vertex
fn vs_main(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
    let world_rel = pos + chunk_u.rel_origin.xyz;
    return frame.light_view_proj * vec4<f32>(world_rel, 1.0);
}
