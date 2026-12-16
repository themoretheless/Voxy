//! Naga validation of the shared photoreal hair BSDF and both material
//! modules, mirroring how `set_geometry_opaque_shader` composes them.
//!
//! These shaders live in `voxy_demos` (which depends on `voxy_render`), so
//! the test includes them by path; `naga` is already a `voxy_render`
//! dev-dependency, which keeps `Cargo.lock` unchanged.
const BSDF: &str = include_str!("../../voxy_demos/src/hair_bsdf.wgsl");
const BASE: &str = include_str!("../../voxy_demos/src/female_hair_material.wgsl");
const TANGENT: &str = include_str!("../../voxy_demos/src/female_hair_material_tangent.wgsl");

#[test]
fn hair_bsdf_and_both_materials_parse_and_validate() {
    let composed = [
        ("hair_bsdf", BSDF.to_owned()),
        ("female_hair_material", format!("{BSDF}\n{BASE}")),
        ("female_hair_material_tangent", format!("{BSDF}\n{TANGENT}")),
    ];
    for (name, source) in composed {
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{name} parse failed: {error}"));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|error| panic!("{name} validation failed: {error}"));
        // Both material variants expose the vertex/fragment entry points the
        // pipeline ABI expects; the shared module defines neither.
        let entries: Vec<_> = module
            .entry_points
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        if name == "hair_bsdf" {
            assert!(
                entries.is_empty(),
                "shared BSDF must stay binding/entry free"
            );
        } else {
            assert!(entries.contains(&"vs_main"), "{name}: missing vs_main");
            assert!(entries.contains(&"fs_main"), "{name}: missing fs_main");
        }
    }
}
