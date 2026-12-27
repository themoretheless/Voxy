#include "frame_uniform.wgsl"

@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;

struct LocalLight {
    // Relative to the camera, w = range
    position: vec4<f32>,
    // w = cosine of the angle up to which it is at its brightest
    color: vec4<f32>,
    // w = cosine of the angle at which it ends. A point light has no direction and ends nowhere.
    direction: vec4<f32>,
};

@group(0) @binding(3) var<uniform> local_lights: array<LocalLight, 64>;
