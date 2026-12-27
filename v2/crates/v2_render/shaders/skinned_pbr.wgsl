#include "mesh_pbr.wgsl"
#include "skin.wgsl"

@vertex
fn vs_skinned(in: MeshIn, skin: SkinIn) -> VsOut {
    return mesh_vertex(posed(in, skin));
}
