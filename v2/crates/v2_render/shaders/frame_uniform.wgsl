struct FrameGlobals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    // w = metres by which shadows are looked up in front of a surface
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    // w = 1 without perspective
    ground_color: vec4<f32>,
    fog_color: vec4<f32>,
    // x = fog_density, y = whether fog scatters the light of the sun, z = viewport_w, w = viewport_h
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: FrameGlobals;
