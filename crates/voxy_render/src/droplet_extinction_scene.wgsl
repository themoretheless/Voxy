@group(0) @binding(1) var scene_color: texture_2d<f32>;
@group(0) @binding(2) var scene_depth: texture_depth_2d;
@compute @workgroup_size(8,8)
fn cs_main(@builtin(global_invocation_id) id:vec3<u32>) {
    let metadata=scene_metadata();
    let width=words[metadata+20u];let height=words[metadata+21u];
    if id.x>=width || id.y>=height {return;}
    let pixel=id.xy;
    if any(textureDimensions(scene_color)!=vec2<u32>(width,height)) || any(textureDimensions(scene_depth)!=vec2<u32>(width,height)) {
        invalid_pixel(pixel);return;
    }
    let depth=textureLoad(scene_depth,vec2<i32>(pixel),0);
    if !(depth>=0.0 && depth<=1.0) {invalid_pixel(pixel);return;}
    let ray=fog_ray(pixel,depth,metadata);
    let start=ray.start;
    let endpoint=ray.endpoint;
    if !(all(abs(start)<=vec3<f32>(3.402823e38)) && all(abs(endpoint)<=vec3<f32>(3.402823e38))) {
        invalid_pixel(pixel);return;
    }
    let delta=endpoint-start;
    if !(dot(delta,delta)<=3.402823e38) {invalid_pixel(pixel);return;}
    let tau=scene_segment_tau(start,endpoint);let transmission=exp(-tau);
    let color=textureLoad(scene_color,vec2<i32>(pixel),0);
    let scattered=directional_scattering(start,endpoint,metadata);
    let composed=medium_apply(MediumTransfer(vec3f(transmission),scattered),color.rgb);
    store_result(pixel,start,endpoint,tau,transmission,vec4f(composed,color.a));
}

fn scene_word(i: u32) -> u32 { return words[i]; }
fn scene_segment_tau(start: vec3f, end: vec3f) -> f32 {
    if words[3] != 1u { return optical_depth_segment(start, end); }
    return single_cell_tau(start, end);
}
