// Entries are 15 tightly packed f32 words. Copy the original bits, including
// signed zero. Every work item owns exactly two output vertices.
@group(0) @binding(0) var<storage,read> input: array<u32>;
@group(0) @binding(1) var<storage,read_write> vertices: array<u32>;
@group(0) @binding(2) var<storage,read_write> normals: array<u32>;
@group(0) @binding(3) var<storage,read_write> coordinates: array<u32>;

@compute @workgroup_size(64)
fn expand(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= input[0] { return; }
    let src = 1u + 15u * id.x;
    let v = 18u * id.x;
    let t = 6u * id.x;
    for (var k = 0u; k < 9u; k++) {
        let p = input[src + k];
        vertices[v+k] = p;
        vertices[v+k+9u] = p;
    }
    for (var k = 0u; k < 3u; k++) {
        let tangent = input[src + k + 9u];
        let profile = input[src + k + 12u];
        normals[t+k] = tangent;
        normals[t+k+3u] = tangent;
        coordinates[t+k] = profile ^ select(0u, 0x80000000u, k < 2u);
        coordinates[t+k+3u] = profile;
    }
}
