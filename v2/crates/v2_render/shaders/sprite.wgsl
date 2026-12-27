#include "frame_uniform.wgsl"

@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

struct SpriteIn {
    // Position on the quad, or in tiles on a map.
    @location(0) at: vec2<f32>,
    // Corner of the cut below, from 0 at its upper left to 1.
    @location(1) corner: vec2<f32>,
    // Upper left and lower right corner of a tile in the picture.
    @location(2) tile: vec4<f32>,
    // Where the quad starts from the camera, and its sides.
    @location(3) origin: vec3<f32>,
    @location(4) right: vec3<f32>,
    @location(5) up: vec3<f32>,
    // What the sprite shows of the picture.
    @location(6) cut: vec4<f32>,
    @location(7) color: vec4<f32>,
};

struct SpriteOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) cut: vec4<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
};

@vertex
fn vs_main(in: SpriteIn) -> SpriteOut {
    let place = in.origin + in.right * in.at.x + in.up * in.at.y;
    let size = in.cut.zw - in.cut.xy;
    let cut = vec4<f32>(in.cut.xy + in.tile.xy * size, in.cut.xy + in.tile.zw * size);
    var out: SpriteOut;
    out.clip_pos = frame.view_proj * vec4<f32>(place, 1.0);
    out.uv = mix(cut.xy, cut.zw, in.corner);
    // A mirrored one has them the other way round.
    out.cut = vec4<f32>(min(cut.xy, cut.zw), max(cut.xy, cut.zw));
    out.color = in.color;
    return out;
}

@fragment
fn fs_main(in: SpriteOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let dx = dpdx(in.uv) * size;
    let dy = dpdy(in.uv) * size;
    // Of the smaller pictures only those in which the cut still has a texel of its own.
    let cut = (in.cut.zw - in.cut.xy) * size;
    let last = floor(log2(max(min(cut.x, cut.y), 1.0) + 1e-3));
    let level = clamp(0.5 * log2(max(max(dot(dx, dx), dot(dy, dy)), 1e-12)), 0.0, last);
    // Half a texel of the smaller picture in use, so that nothing of the neighbours gets in.
    let edge = min(0.5 * exp2(ceil(level)) / size, (in.cut.zw - in.cut.xy) * 0.5);
    let uv = clamp(in.uv, in.cut.xy + edge, in.cut.zw - edge);
    return textureSampleLevel(picture, picture_sampler, uv, level) * in.color;
}
