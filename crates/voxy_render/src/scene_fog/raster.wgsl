// The compact one-cell display ABI always fits in eleven uniform vectors.
// Word 12 holds extinction. The inverse camera starts at word 13.
@group(0) @binding(0) var<uniform> data: array<vec4u, 11>;
@group(0) @binding(1) var scene_color: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var depth_sampler: sampler;

fn scene_word(i: u32) -> u32 { return data[i / 4u][i % 4u]; }
fn value(i: u32) -> f32 { return bitcast<f32>(scene_word(i)); }
fn scene_segment_tau(start: vec3f, end: vec3f) -> f32 { return single_cell_tau(start, end); }

@fragment
fn fs_main(input: FullscreenVertexOutput) -> @location(0) vec4f {
    let size = textureDimensions(scene_color);
    let pixel = min(vec2u(input.uv * vec2f(size)), size - vec2u(1u));
    let uv = (vec2f(pixel) + 0.5) / vec2f(size);
    let distance = textureSampleLevel(depth, depth_sampler, uv, 0);
    let ray = fog_ray(pixel, distance, 13u);
    let tau = single_cell_tau(ray.start, ray.endpoint);
    let scattered = directional_scattering(ray.start, ray.endpoint, 13u);
    let color = textureLoad(scene_color, vec2i(pixel), 0);
    let linear = medium_apply(MediumTransfer(vec3f(exp(-tau)), scattered), color.rgb);
    return vec4f(linear, color.a);
}
