#include "common.wgsl"
#include "pbr.wgsl"
#include "mesh_instance.wgsl"

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) rel_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) @interpolate(flat) emissive: vec4<f32>,
    @location(5) @interpolate(flat) more: vec4<f32>,
    @location(6) @interpolate(flat) lights: vec2<u32>,
};

fn mesh_vertex(in: MeshIn) -> VsOut {
    // Cofactors turn normals right also when the object is squeezed or mirrored.
    let x = vec3<f32>(in.row_x.x, in.row_y.x, in.row_z.x);
    let y = vec3<f32>(in.row_x.y, in.row_y.y, in.row_z.y);
    let z = vec3<f32>(in.row_x.z, in.row_y.z, in.row_z.z);
    let normal = cross(y, z) * in.normal.x + cross(z, x) * in.normal.y + cross(x, y) * in.normal.z;
    let size = length(normal);
    let side = select(1.0, -1.0, dot(cross(x, y), z) < 0.0);
    var out: VsOut;
    out.rel_pos = mesh_position(in);
    out.clip_pos = frame.view_proj * vec4<f32>(out.rel_pos, 1.0);
    out.normal = select(vec3<f32>(0.0), normal * side / size, size > 0.0);
    out.uv = in.uv;
    out.color = in.color * in.base_color;
    out.emissive = in.emissive;
    out.more = in.more;
    out.lights = in.lights;
    return out;
}

@vertex
fn vs_main(in: MeshIn) -> VsOut {
    return mesh_vertex(in);
}

fn shade(in: VsOut, color: vec4<f32>, face: vec3<f32>) -> vec4<f32> {
    if (in.more.z == 0.0) {
        return vec4<f32>(show_unlit(color.rgb, in.rel_pos), 1.0);
    }
    // The normal of the triangle, towards the viewer.
    let flat_normal = select(face, -face, dot(face, in.rel_pos) > 0.0);
    var normal = in.normal;
    if (dot(normal, normal) < 1e-6) {
        normal = flat_normal;
    } else if (dot(normal, flat_normal) < 0.0) {
        // Seen from behind.
        normal = -normal;
    }
    let lit = eval_pbr(
        in.rel_pos,
        normal,
        color.rgb,
        in.emissive.w,
        in.more.x,
        1.0,
        in.emissive.rgb,
        in.lights,
    );
    return vec4<f32>(lit, 1.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let color = textureSample(color_map, color_sampler, in.uv) * in.color;
    return shade(in, color, cross(dpdx(in.rel_pos), dpdy(in.rel_pos)));
}

@fragment
fn fs_cutout(in: VsOut) -> @location(0) vec4<f32> {
    let color = textureSample(color_map, color_sampler, in.uv) * in.color;
    let face = cross(dpdx(in.rel_pos), dpdy(in.rel_pos));
    if (is_hidden(color.a, in.more.y)) {
        discard;
    }
    return shade(in, color, face);
}
