// Presentation never reads segments or colors back to the CPU.
@group(0) @binding(3) var hdr: texture_storage_2d<rgba16float, write>;
fn scene_metadata() -> u32 { return 12u+words[3]; }
fn invalid_pixel(pixel: vec2u) {
    textureStore(hdr,pixel,vec4f(bitcast<f32>(0x7fc00000u),0.0,0.0,0.0));
}
fn store_result(pixel: vec2u, start: vec3f, endpoint: vec3f, tau: f32, transmission: f32, color: vec4f) {
    textureStore(hdr,pixel,color);
}
