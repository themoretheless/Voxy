//! Small formatting and hashing helpers shared by the gallery driver and its
//! submodules (kept in a separate file for the 1500-line Rust source budget).

use super::PresetEntry;
use std::path::Path;

/// Label drawn on contact sheets and per-preset strips.
pub(super) fn contact_label(entry: &PresetEntry) -> String {
    let style = entry
        .raw
        .get("style")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?");
    let length = entry
        .raw
        .get("length_m")
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0);
    format!(
        "{}  STYLE={}  LENGTH={:.2}M",
        entry.id.to_uppercase(),
        style.to_uppercase(),
        length
    )
}

/// Full-mesh blake3 digest (positions + indices) used for rest/settled geometry.
pub(super) fn mesh_digest(mesh: &voxy_render::SceneMesh) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(bytemuck::cast_slice(mesh.vertices()));
    hasher.update(bytemuck::cast_slice(mesh.indices()));
    hasher.finalize().to_hex().to_string()
}

/// Path relative to the evidence directory when possible, else the full path.
pub(super) fn relative_to_out(out_dir: &Path, path: &Path) -> String {
    path.strip_prefix(out_dir).map_or_else(
        |_| path.display().to_string(),
        |relative| relative.to_string_lossy().into_owned(),
    )
}
