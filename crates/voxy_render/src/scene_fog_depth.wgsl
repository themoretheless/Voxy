@group(0) @binding(0) var source: texture_depth_multisampled_2d;

@vertex fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let x = f32((index << 1u) & 2u);
    let y = f32(index & 2u);
    return vec4f(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}

// The fog renderer uses forward Z. A partially covered silhouette must end
// the ray at the nearest hit; clear samples (1.0) cannot push it backwards.
@fragment fn fs(@builtin(position) pixel: vec4f) -> @builtin(frag_depth) f32 {
    let p = vec2i(pixel.xy);
    return min(min(textureLoad(source, p, 0), textureLoad(source, p, 1)),
               min(textureLoad(source, p, 2), textureLoad(source, p, 3)));
}
