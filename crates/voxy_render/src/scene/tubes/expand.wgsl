struct Link {
    first: u32,
    last: u32,
    slot: u32,
    segments: u32,
}
struct Topology {
    followers: u32,
    links: array<Link>,
}
@group(0) @binding(0) var<storage, read> source: Topology;
@group(0) @binding(1) var<storage, read_write> indices: array<u32>;

@compute @workgroup_size(64)
fn expand(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) fibre: u32) {
    if fibre >= source.followers { return; }
    let link = source.links[group.x];
    let start = (link.slot + fibre * link.segments) * 24u;
    let a = link.first + fibre * 4u;
    let b = link.last + fibre * 4u;
    for (var side = 0u; side < 4u; side++) {
        let next = (side + 1u) % 4u;
        let i = start + side * 6u;
        indices[i] = a + side;
        indices[i+1u] = a + next;
        indices[i+2u] = b + next;
        indices[i+3u] = a + side;
        indices[i+4u] = b + next;
        indices[i+5u] = b + side;
    }
}
