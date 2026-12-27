//! Minimal `#include "file.wgsl"` preprocessor over embedded shader sources.

fn raw_shader(name: &str) -> Option<&'static str> {
    match name {
        "frame_uniform.wgsl" => Some(include_str!("../shaders/frame_uniform.wgsl")),
        "common.wgsl" => Some(include_str!("../shaders/common.wgsl")),
        "pbr.wgsl" => Some(include_str!("../shaders/pbr.wgsl")),
        "mesh_instance.wgsl" => Some(include_str!("../shaders/mesh_instance.wgsl")),
        "shadow_mesh.wgsl" => Some(include_str!("../shaders/shadow_mesh.wgsl")),
        "shadow_voxel.wgsl" => Some(include_str!("../shaders/shadow_voxel.wgsl")),
        "mesh_pbr.wgsl" => Some(include_str!("../shaders/mesh_pbr.wgsl")),
        "skin.wgsl" => Some(include_str!("../shaders/skin.wgsl")),
        "skinned_pbr.wgsl" => Some(include_str!("../shaders/skinned_pbr.wgsl")),
        "shadow_skinned.wgsl" => Some(include_str!("../shaders/shadow_skinned.wgsl")),
        "voxel_pbr.wgsl" => Some(include_str!("../shaders/voxel_pbr.wgsl")),
        "sprite.wgsl" => Some(include_str!("../shaders/sprite.wgsl")),
        "fog.wgsl" => Some(include_str!("../shaders/fog.wgsl")),
        "decal.wgsl" => Some(include_str!("../shaders/decal.wgsl")),
        "sky.wgsl" => Some(include_str!("../shaders/sky.wgsl")),
        "tonemap.wgsl" => Some(include_str!("../shaders/tonemap.wgsl")),
        "ui.wgsl" => Some(include_str!("../shaders/ui.wgsl")),
        _ => None,
    }
}

pub fn load_shader_source(name: &str) -> Result<String, String> {
    let mut included = Vec::new();
    expand(name, &mut included)
}

fn expand(name: &str, included: &mut Vec<String>) -> Result<String, String> {
    let src = raw_shader(name).ok_or_else(|| format!("unknown WGSL shader `{name}`"))?;
    let mut out = String::with_capacity(src.len());
    for line in src.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("#include \"")
            && let Some(inc_name) = rest.strip_suffix('"')
        {
            if !included.iter().any(|x| x == inc_name) {
                included.push(inc_name.to_string());
                let body = expand(inc_name, included)?;
                out.push_str(&body);
                out.push('\n');
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    Ok(out)
}
