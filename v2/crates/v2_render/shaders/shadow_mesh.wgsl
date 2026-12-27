#include "frame_uniform.wgsl"
#include "mesh_instance.wgsl"

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // x = alpha, y = alpha from which on it is seen
    @location(1) alpha: vec2<f32>,
};

fn mesh_vertex(in: MeshIn) -> VsOut {
    var out: VsOut;
    out.clip_pos = frame.light_view_proj * vec4<f32>(mesh_position(in), 1.0);
    out.uv = in.uv;
    out.alpha = vec2<f32>(in.color.a * in.base_color.a, in.more.y);
    return out;
}

@vertex
fn vs_main(in: MeshIn) -> VsOut {
    return mesh_vertex(in);
}

@fragment
fn fs_cutout(in: VsOut) {
    if (is_hidden(textureSample(color_map, color_sampler, in.uv).a * in.alpha.x, in.alpha.y)) {
        discard;
    }
}
