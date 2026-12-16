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
    // The Rust composer replaces `const` lines inside this delimited block;
    // keep the block markers and every injectable constant name stable.
    assert!(
        BSDF.contains("// >>> MATERIAL CONSTANTS") && BSDF.contains("// <<< MATERIAL CONSTANTS"),
        "material constant block markers missing"
    );
    for name in [
        "HAIR_CUTICLE_TILT",
        "HAIR_LONG_ROUGHNESS",
        "HAIR_AZ_ROUGHNESS",
        "HAIR_ASPECT_RATIO",
        "HAIR_CUTICLE_PATH_MM",
        "HAIR_GLINT_STRENGTH",
        "HAIR_AO_STRENGTH",
        "HAIR_R_GAIN",
        "HAIR_TT_GAIN",
        "HAIR_TRT_GAIN",
        "HAIR_DIFFUSE_GAIN",
        "HAIR_AMBIENT_GAIN",
        "HAIR_MS_GAIN",
        "HAIR_KEY_RADIANCE",
        "HAIR_DUAL_FORWARD",
        "HAIR_DUAL_DENSITY",
        "HAIR_DUAL_DEPTH",
        "HAIR_SHOULDER_START",
        "HAIR_SHOULDER_RANGE",
    ] {
        let declarations = BSDF.matches(&format!("const {name}:")).count();
        assert_eq!(
            declarations, 1,
            "{name} must be declared once in the template"
        );
    }
    // Default-material shaders carry the round-28 constants verbatim.
    for source in [format!("{BSDF}\n{BASE}"), format!("{BSDF}\n{TANGENT}")] {
        assert!(source.contains("const HAIR_AO_STRENGTH: f32 = 1.0;"));
        assert!(source.contains("const HAIR_GLINT_STRENGTH: f32 = 1.0;"));
    }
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
