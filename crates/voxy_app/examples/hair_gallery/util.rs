//! Small formatting and hashing helpers shared by the gallery driver and its
//! submodules (kept in a separate file for the 1500-line Rust source budget).

use super::PresetEntry;
use std::path::{Path, PathBuf};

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

/// Evidence directory for one motion profile: `<out>/motion/<profile>/`.
pub(super) fn motion_profile_dir(
    out_dir: &Path,
    profile: crate::dynamics::MotionProfile,
) -> PathBuf {
    out_dir.join("motion").join(profile.name())
}

/// Motion contact sheet for an image profile: `motion/<profile>/contact-sheet.png`.
pub(super) fn motion_contact_sheet_path(
    out_dir: &Path,
    profile: crate::dynamics::MotionProfile,
) -> PathBuf {
    motion_profile_dir(out_dir, profile).join("contact-sheet.png")
}

/// Per-preset motion strips directory for an image profile with strips.
pub(super) fn motion_strips_dir_path(
    out_dir: &Path,
    profile: crate::dynamics::MotionProfile,
) -> PathBuf {
    motion_profile_dir(out_dir, profile).join("strips")
}
