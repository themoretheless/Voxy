struct Transform {
    mvp: mat4x4<f32>, previous_mvp: mat4x4<f32>, view: vec4<f32>,
    world: mat4x4<f32>, tint: vec4<f32>, light: vec4<f32>, flags: vec4<f32>,
    light_color: vec4<f32>,
}
@group(0) @binding(0) var<uniform> transform: Transform;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
struct Output {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>, @location(1) color: vec4<f32>,
    @location(2) world_position: vec3<f32>,
    @location(6) world_normal: vec3<f32>,
    @location(3) tint: vec4<f32>, @location(4) light: vec4<f32>, @location(5) flags: vec4<f32>,
    @location(7) light_color: vec4<f32>,
}
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>, @location(3) normal: vec3<f32>) -> Output {
    var out: Output;
    out.position = transform.mvp * vec4<f32>(position, 1.0);
    out.world_position = (transform.world * vec4<f32>(position, 1.0)).xyz;
    // Cofactors transport normals through the inverse transpose, including reflections.
    let a = transform.world[0].xyz;
    let b = transform.world[1].xyz;
    let c = transform.world[2].xyz;
    let scale = max(max(max(abs(a.x), abs(a.y)), abs(a.z)),
        max(max(max(abs(b.x), abs(b.y)), abs(b.z)), max(max(abs(c.x), abs(c.y)), abs(c.z))));
    // Keep the lower bound normal on backends that flush subnormals.
    let divisor = max(scale, 1.1754944e-38);
    let x = a / divisor; let y = b / divisor; let z = c / divisor;
    let determinant = dot(x, cross(y, z));
    let transported = mat3x3<f32>(cross(y, z), cross(z, x), cross(x, y)) * normal * sign(determinant);
    let magnitude = max(max(abs(transported.x), abs(transported.y)), abs(transported.z));
    out.world_normal = transported / max(magnitude, 1.1754944e-38);
    out.uv = uv; out.color = color; out.tint = transform.tint; out.light = transform.light; out.flags = transform.flags;
    out.light_color = transform.light_color;
    return out;
}
@fragment fn fs_main(in: Output) -> @location(0) vec4<f32> {
    var color = textureSample(image, image_sampler, in.uv) * in.color * in.tint;
    if in.flags.x > 0.0 { color.a = 1.0; }
    if color.a <= 0.0 { discard; }
    let normal_cross = cross(dpdx(in.world_position), dpdy(in.world_position));
    var normal = normal_cross / max(length(normal_cross), 0.000001);
    if dot(in.world_normal, in.world_normal) > 0.0 {
        normal = normalize(in.world_normal);
    }
    let direction = in.light.xyz / max(length(in.light.xyz), 0.000001);
    // Double-sided Lambert lighting with transported vertex normals; no PBR/shadow claims.
    // Authored RGB light color scales illumination only for lit receivers.
    let illumination = (0.2 + abs(dot(normal, direction)) * in.light.w) * in.light_color.rgb;
    color = vec4<f32>(color.rgb * select(vec3<f32>(1.0), illumination, in.light.w > 0.0), color.a);
    return color;
}
