#include "frame_uniform.wgsl"

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(5) place: vec4<f32>,
) -> @builtin(position) vec4<f32> {
    let world_rel = pos * place.w + place.xyz;
    return frame.light_view_proj * vec4<f32>(world_rel, 1.0);
}
