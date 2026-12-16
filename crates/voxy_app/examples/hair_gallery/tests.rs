//! Unit tests for the gallery driver (union cameras across rest/settled states
//! and determinism of the auto-framing result).
//!
//! Split out of `hair_gallery.rs` to keep that file within the 1500-line Rust
//! source budget; they test the same private `fit_cameras` path.

use super::*;

fn guides(length: f32, width: f32) -> Vec<Vec3> {
    (0..42)
        .map(|index| {
            let t = index as f32 / 41.0;
            let angle = t * std::f32::consts::TAU;
            Vec3::new(
                width * angle.cos() * (0.4 + 0.6 * t),
                0.78 - length * t,
                0.03 + width * angle.sin(),
            )
        })
        .collect()
}

fn projected(camera: &SceneCamera, point: Vec3) -> (f32, f32) {
    let clip = camera.view_projection().unwrap() * point.extend(1.0);
    (clip.x / clip.w, clip.y / clip.w)
}

#[test]
fn union_cameras_cover_rest_and_settled_and_are_reproducible() {
    let rest = guides(0.30, 0.10);
    let settled = guides(0.55, 0.16)
        .into_iter()
        .map(|point| point + Vec3::new(0.02, -0.03, 0.0))
        .collect::<Vec<_>>();
    let views = [View::Front, View::Side, View::Back, View::CloseUp];
    let first = fit_cameras(
        &views,
        1920,
        1080,
        framing::FramingMode::Auto,
        &[&rest, &settled],
    );
    let second = fit_cameras(
        &views,
        1920,
        1080,
        framing::FramingMode::Auto,
        &[&rest, &settled],
    );
    assert_eq!(first.len(), views.len());
    let limit = 1.0 / framing::FRAMING_MARGIN + 1e-4;
    for view in views {
        let name = view.name().to_owned();
        let (camera, info) = &first[&name];
        assert_eq!(info, &second[&name].1, "union camera must be deterministic");
        for point in rest.iter().chain(&settled) {
            if view == View::CloseUp && point.y < 0.56 {
                continue;
            }
            let (x, y) = projected(camera, *point);
            assert!(
                x.abs() <= limit && y.abs() <= limit,
                "{name}: union point outside margin: ({x}, {y}) camera={info:?}"
            );
        }
    }
    // Fitting only rest would be closer; the shared union camera must not
    // shrink below the bounds needed for the settled groom.
    let rest_only = fit_cameras(&views, 1920, 1080, framing::FramingMode::Auto, &[&rest]);
    assert!(
        first["front"].1.distance_m > rest_only["front"].1.distance_m,
        "union camera must cover settled bounds beyond the rest-only fit"
    );
}
