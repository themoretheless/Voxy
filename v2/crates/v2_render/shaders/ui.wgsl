struct UiParams {
    screen_size: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> ui_params: UiParams;
@group(1) @binding(0) var ui_tex: texture_2d<f32>;
@group(1) @binding(1) var ui_sampler: sampler;

struct UiOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_ui(
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
) -> UiOut {
    let ndc = vec2<f32>(
        (pos.x / ui_params.screen_size.x) * 2.0 - 1.0,
        1.0 - (pos.y / ui_params.screen_size.y) * 2.0,
    );
    var out: UiOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = uv;
    out.color = color;
    return out;
}

@fragment
fn fs_ui(in: UiOut) -> @location(0) vec4<f32> {
    return textureSample(ui_tex, ui_sampler, in.uv) * in.color;
}

// The texture tells how much of a pixel a glyph covers.
@fragment
fn fs_glyph(in: UiOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(ui_tex, ui_sampler, in.uv).r;
    return vec4<f32>(in.color.rgb, in.color.a * coverage);
}
