//! Contact-sheet and per-preset output writers for the hair gallery.
//!
//! Split from `hair_gallery.rs` to keep the driver within the 1500-line Rust
//! source budget; the functions print the same CONTACT_SHEET /
//! DYNAMICS_CONTACT_SHEET / MOTION_CONTACT_SHEET lines the orchestrator parses.

use super::Options;
use super::dynamics;
use super::metrics::save_png_rgb;
use super::sheet::{self, ContactRow};
use std::path::Path;

pub(super) fn write_contact_outputs(
    options: &Options,
    rows: &[ContactRow],
    thumbnails: serde_json::Map<String, serde_json::Value>,
) -> Result<(), Box<dyn std::error::Error>> {
    let view_names: Vec<String> = options
        .views
        .iter()
        .map(|view| view.name().to_owned())
        .collect();
    let (sheet, sheet_width, sheet_height) =
        sheet::compose_contact_sheet(rows, &view_names, options.width, options.height);
    save_png_rgb(&options.contact_sheet, &sheet, sheet_width, sheet_height)?;
    let sheet_hash = blake3::hash(&std::fs::read(&options.contact_sheet)?)
        .to_hex()
        .to_string();
    println!(
        "CONTACT_SHEET file={} size={}x{} blake3={}",
        options.contact_sheet.display(),
        sheet_width,
        sheet_height,
        sheet_hash
    );
    let thumbnails_text = serde_json::to_string(&serde_json::Value::Object(thumbnails))?;
    std::fs::write(&options.thumbnails, format!("{thumbnails_text}\n"))?;
    Ok(())
}

pub(super) fn write_dynamics_contact(
    options: &Options,
    rows: &[ContactRow],
) -> Result<(), Box<dyn std::error::Error>> {
    let view_names: Vec<String> = options
        .views
        .iter()
        .map(|view| view.name().to_owned())
        .collect();
    let (sheet, sheet_width, sheet_height) =
        sheet::compose_contact_sheet(rows, &view_names, options.width, options.height);
    save_png_rgb(
        &options.dynamics_contact_sheet,
        &sheet,
        sheet_width,
        sheet_height,
    )?;
    let sheet_hash = blake3::hash(&std::fs::read(&options.dynamics_contact_sheet)?)
        .to_hex()
        .to_string();
    println!(
        "DYNAMICS_CONTACT_SHEET file={} size={}x{} blake3={}",
        options.dynamics_contact_sheet.display(),
        sheet_width,
        sheet_height,
        sheet_hash
    );
    Ok(())
}

pub(super) fn write_motion_contact(
    options: &Options,
    rows: &[ContactRow],
    spec: &dynamics::MotionSpec,
    path: &Path,
    profile: dynamics::MotionProfile,
) -> Result<(), Box<dyn std::error::Error>> {
    let labels = spec.labels();
    let (sheet, sheet_width, sheet_height) =
        sheet::compose_motion_contact_sheet(rows, &labels, options.width, options.height);
    save_png_rgb(path, &sheet, sheet_width, sheet_height)?;
    let sheet_hash = blake3::hash(&std::fs::read(path)?).to_hex().to_string();
    println!(
        "MOTION_CONTACT_SHEET profile={} file={} size={}x{} blake3={}",
        profile.name(),
        path.display(),
        sheet_width,
        sheet_height,
        sheet_hash
    );
    Ok(())
}
