struct SkinIn {
    @location(11) bones: vec4<u32>,
    @location(12) weights: vec4<f32>,
};

// Rows of a joint in the space of the model.
struct Bone {
    x: vec4<f32>,
    y: vec4<f32>,
    z: vec4<f32>,
};

@group(2) @binding(0) var<storage, read> palettes: array<Bone>;

// The vertex where its joints put it.
fn posed(vertex: MeshIn, skin: SkinIn) -> MeshIn {
    let first = u32(vertex.more.w);
    var x = vec4<f32>(0.0);
    var y = vec4<f32>(0.0);
    var z = vec4<f32>(0.0);
    for (var i = 0u; i < 4u; i += 1u) {
        let bone = palettes[first + skin.bones[i]];
        x += bone.x * skin.weights[i];
        y += bone.y * skin.weights[i];
        z += bone.z * skin.weights[i];
    }
    var out = vertex;
    let pos = vec4<f32>(vertex.pos, 1.0);
    out.pos = vec3<f32>(dot(x, pos), dot(y, pos), dot(z, pos));
    // Cofactors, as for the object itself.
    let normal = vec3<f32>(
        dot(cross(y.xyz, z.xyz), vertex.normal),
        dot(cross(z.xyz, x.xyz), vertex.normal),
        dot(cross(x.xyz, y.xyz), vertex.normal),
    );
    out.normal = normal * select(1.0, -1.0, dot(cross(x.xyz, y.xyz), z.xyz) < 0.0);
    return out;
}
