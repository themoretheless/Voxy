// Full diagnostic ABI with per-ray segments, attenuation and RGBA.
fn scene_metadata() -> u32 { return 12u+words[3]+12u*words[4]; }
fn ray_index(pixel: vec2u) -> u32 { return pixel.y*words[scene_metadata()+20u]+pixel.x; }
fn color_index(ray: u32) -> u32 { return 12u+words[3]+8u*words[4]+4u*ray; }
fn invalid_pixel(pixel: vec2u) { words[color_index(ray_index(pixel))]=0x7fc00000u; }
fn store_result(pixel: vec2u, start: vec3f, endpoint: vec3f, tau: f32, transmission: f32, color: vec4f) {
    let ray=ray_index(pixel);
    let base=12u+words[3]+8u*ray;
    for (var axis=0u;axis<3u;axis+=1u) {
        words[base+axis]=bitcast<u32>(start[axis]);
        words[base+3u+axis]=bitcast<u32>(endpoint[axis]);
    }
    words[base+6u]=bitcast<u32>(tau);
    words[base+7u]=bitcast<u32>(transmission);
    let output=color_index(ray);
    for (var channel=0u;channel<4u;channel+=1u) {words[output+channel]=bitcast<u32>(color[channel]);}
}
