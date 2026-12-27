struct MeshIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    // Rows of the place relative to the camera.
    @location(4) row_x: vec4<f32>,
    @location(5) row_y: vec4<f32>,
    @location(6) row_z: vec4<f32>,
    @location(7) base_color: vec4<f32>,
    // w = roughness
    @location(8) emissive: vec4<f32>,
    // x = metallic, y = alpha from which on it is seen, z = whether light falls on it,
    // w = first joint in `palettes`
    @location(9) more: vec4<f32>,
    // Local lights that reach the object, one bit each.
    @location(10) lights: vec2<u32>,
};

@group(1) @binding(0) var color_map: texture_2d<f32>;
@group(1) @binding(1) var color_sampler: sampler;

fn mesh_position(in: MeshIn) -> vec3<f32> {
    let pos = vec4<f32>(in.pos, 1.0);
    return vec3<f32>(dot(in.row_x, pos), dot(in.row_y, pos), dot(in.row_z, pos));
}

fn is_hidden(alpha: f32, cutoff: f32) -> bool {
    return alpha <= 0.0 || alpha < cutoff;
}
