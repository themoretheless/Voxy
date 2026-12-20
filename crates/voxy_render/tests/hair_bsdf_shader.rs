//! Naga validation of the shared photoreal hair BSDF and both material
//! modules, mirroring how `set_geometry_opaque_shader` composes them.
//!
//! These shaders live in `voxy_demos` (which depends on `voxy_render`), so
//! the test includes them by path; `naga` is already a `voxy_render`
//! dev-dependency, which keeps `Cargo.lock` unchanged.
const BSDF: &str = include_str!("../../voxy_demos/src/hair_bsdf.wgsl");
const BASE: &str = include_str!("../../voxy_demos/src/female_hair_material.wgsl");
const RIBBONS: &str = include_str!("../../voxy_demos/src/hair_ribbons.wgsl");
const TANGENT: &str = include_str!("../../voxy_demos/src/female_hair_material_tangent.wgsl");
const PRELIT: &str = include_str!("../../voxy_demos/src/female_material.wgsl");

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "single table-driven naga validation for BSDF, both materials and the prelit template"
)]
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
        "HAIR_RIM_GAIN",
        "HAIR_RIM_DIR",
        "HAIR_RIM_RADIANCE",
        "HAIR_RIM_GLOW",
        "HAIR_RIM_POWER",
        "HAIR_SKY_HORIZON",
        "HAIR_SKY_ZENITH",
        "HAIR_SKY_GRADIENT",
        "HAIR_SKY_GAIN",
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
    // Default-material shaders carry the default constants verbatim, including
    // the task-192 rim/back-light and sky-gradient calibration.
    for source in [format!("{BSDF}\n{BASE}"), format!("{BSDF}\n{TANGENT}")] {
        assert!(source.contains("const HAIR_AO_STRENGTH: f32 = 1.0;"));
        assert!(source.contains("const HAIR_GLINT_STRENGTH: f32 = 1.0;"));
        assert!(source.contains("const HAIR_RIM_GAIN: f32 = 1.0;"));
        assert!(
            source.contains("const HAIR_RIM_DIR: vec3<f32> = vec3<f32>(0.3495, 0.5493, -0.7590);")
        );
        assert!(source.contains("const HAIR_SKY_GRADIENT: f32 = 1.5;"));
        assert!(source.contains("const HAIR_SKY_GAIN: f32 = 0.80;"));
    }
    // The prelit host material (`female_material.wgsl`) carries the same
    // marked block for the task-188 analytic hair response; its standalone
    // default template and a patched non-default variant must both validate.
    assert!(PRELIT.contains("// >>> MATERIAL CONSTANTS"));
    assert!(PRELIT.contains("// <<< MATERIAL CONSTANTS"));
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
        assert_eq!(
            PRELIT.matches(&format!("const {name}:")).count(),
            1,
            "prelit {name} must be declared once"
        );
    }
    let prelit_patched = PRELIT
        .replace(
            "const HAIR_LONG_ROUGHNESS: f32 = 0.105;",
            "const HAIR_LONG_ROUGHNESS: f32 = 0.240000;",
        )
        .replace(
            "const HAIR_CUTICLE_TILT: f32 = -0.052;",
            "const HAIR_CUTICLE_TILT: f32 = -0.072800;",
        );
    assert_ne!(prelit_patched, PRELIT);
    let composed = [
        ("hair_bsdf", BSDF.to_owned()),
        ("hair_ribbons", format!("{BSDF}\n{RIBBONS}")),
        ("female_hair_material", format!("{BSDF}\n{BASE}")),
        ("female_hair_material_tangent", format!("{BSDF}\n{TANGENT}")),
        ("female_material_prelit", PRELIT.to_owned()),
        ("female_material_prelit_patched", prelit_patched),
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
