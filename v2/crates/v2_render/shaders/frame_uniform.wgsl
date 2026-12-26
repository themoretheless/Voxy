struct FrameGlobals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    sun_dir: vec4<f32>,
    sun_color: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
    ground_color: vec4<f32>,
    fog_color: vec4<f32>,
    // x = fog_density, y = exposure, z = viewport_w, w = viewport_h
    params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: FrameGlobals;
