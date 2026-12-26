//! Deterministic per-style auto-framing for the hair gallery.
//!
//! Fixed cameras framed head-to-hips and clipped very long styles at the lower
//! frame edge while leaving short styles tiny. Auto-framing derives a camera per
//! preset and view from the rest (and, in dynamics mode, settled) guide positions
//! plus a conservative head/shoulder box, fitting every sampled point into the
//! frame with a fixed margin by solving the perspective fit analytically.

use glam::Vec3;
use serde::Serialize;
use voxy_render::{SceneCamera, SceneProjection};

/// Fraction of the half-frame kept free around the fitted bounds (12% margin).
/// Round-69: raised 1.12→1.17 because the new frizz/fine escaping strands extend
/// beyond the fitted hair-guide + head/shoulder bounds (braided-bun/half-up-bun
/// back margins fell to 7/1 px and half-up-bun clipped); the extra 5% keeps
/// every frizz silhouette point inside the >=16 px auto-framing margin.
pub(super) const FRAMING_MARGIN: f32 = 1.17;
const MIN_DISTANCE: f32 = 0.32;
const MAX_DISTANCE: f32 = 6.0;
const HEAD_CENTER: Vec3 = Vec3::new(0.0, 0.72, 0.04);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FramingMode {
    Auto,
    Fixed,
}

impl FramingMode {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Fixed => "fixed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(super) struct CameraInfo {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub vertical_fov_deg: f32,
    pub distance_m: f32,
    pub framing: &'static str,
}

/// Head/shoulder box corners plus the hair guide positions relevant to the view.
///
/// Front/side/back include every hair guide so long styles are never clipped.
/// The close-up is a detail crop: it includes the head/shoulder box and only
/// hair guide positions near the head (`y >= 0.56`, bounded lateral/depth), so
/// long hanging lengths may still leave the close-up frame by design.
pub(super) fn framing_points(view: super::View, guides: &[Vec3]) -> Vec<Vec3> {
    let (half_x, min_y, max_y, min_z, max_z) = match view {
        super::View::CloseUp => (0.17, 0.58, 0.89, -0.13, 0.17),
        _ => (0.24, 0.46, 0.88, -0.15, 0.16),
    };
    let mut points = Vec::with_capacity(guides.len() + 8);
    for x in [-half_x, half_x] {
        for y in [min_y, max_y] {
            for z in [min_z, max_z] {
                points.push(Vec3::new(x, y, z));
            }
        }
    }
    for &point in guides {
        if !point.is_finite() {
            continue;
        }
        if matches!(view, super::View::CloseUp)
            && (point.y < 0.56 || point.x.abs() > 0.42 || (point.z - 0.03).abs() > 0.42)
        {
            continue;
        }
        points.push(point);
    }
    points
}

/// Returns the fixed (round-28) camera for a view; used with `--framing fixed`.
fn fixed_camera(view: super::View, aspect: f32) -> (SceneCamera, CameraInfo) {
    let (eye, target, fov_degrees) = match view {
        super::View::Front => (
            Vec3::new(0.0, 0.60, 1.32),
            Vec3::new(0.0, 0.57, 0.03),
            34.0_f32,
        ),
        super::View::Side => (
            Vec3::new(1.32, 0.60, 0.03),
            Vec3::new(0.0, 0.57, 0.03),
            34.0_f32,
        ),
        super::View::Back => (
            Vec3::new(0.0, 0.60, -1.32),
            Vec3::new(0.0, 0.57, 0.0),
            34.0_f32,
        ),
        super::View::CloseUp => (
            Vec3::new(0.14, 0.75, 0.66),
            Vec3::new(0.0, 0.71, 0.03),
            32.0_f32,
        ),
    };
    let camera = SceneCamera {
        eye,
        target,
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: fov_degrees.to_radians(),
            aspect,
            near: 0.01,
            far: 10.0,
        },
    };
    let info = CameraInfo {
        eye: eye.to_array(),
        target: target.to_array(),
        vertical_fov_deg: fov_degrees,
        distance_m: (eye - target).length(),
        framing: "fixed",
    };
    (camera, info)
}

/// Analytic perspective fit: every point is inside the margin box.
fn auto_camera(view: super::View, points: &[Vec3], aspect: f32) -> (SceneCamera, CameraInfo) {
    let direction = match view {
        super::View::Front => Vec3::new(0.0, 0.0, 1.0),
        super::View::Side => Vec3::new(1.0, 0.0, 0.0),
        super::View::Back => Vec3::new(0.0, 0.0, -1.0),
        super::View::CloseUp => Vec3::new(0.16, 0.05, 0.62).normalize(),
    };
    // Screen-right and screen-up for a camera at `target + direction * distance`.
    let right = Vec3::Y.cross(direction).normalize();
    let up = direction.cross(right).normalize();
    let mut min_right = f32::INFINITY;
    let mut max_right = f32::NEG_INFINITY;
    let mut min_up = f32::INFINITY;
    let mut max_up = f32::NEG_INFINITY;
    for point in points {
        let right_value = point.dot(right);
        let up_value = point.dot(up);
        min_right = min_right.min(right_value);
        max_right = max_right.max(right_value);
        min_up = min_up.min(up_value);
        max_up = max_up.max(up_value);
    }
    let target = right * (0.5 * (min_right + max_right))
        + up * (0.5 * (min_up + max_up))
        + direction * HEAD_CENTER.dot(direction);
    let fov_degrees = match view {
        super::View::CloseUp => 32.0_f32,
        _ => 34.0_f32,
    };
    let tan_half = (fov_degrees.to_radians() * 0.5).tan();
    let allowed = 1.0 / FRAMING_MARGIN;
    let mut distance = MIN_DISTANCE;
    for point in points {
        let relative = *point - target;
        let x = relative.dot(right).abs();
        let y = relative.dot(up).abs();
        let z = relative.dot(direction);
        let needed_x = z + x / (allowed * tan_half * aspect);
        let needed_y = z + y / (allowed * tan_half);
        distance = distance.max(needed_x).max(needed_y);
    }
    let distance = distance.clamp(MIN_DISTANCE, MAX_DISTANCE);
    let eye = target + direction * distance;
    let camera = SceneCamera {
        eye,
        target,
        up: Vec3::Y,
        projection: SceneProjection::Perspective {
            vertical_fov: fov_degrees.to_radians(),
            aspect,
            near: 0.01,
            far: 10.0,
        },
    };
    let info = CameraInfo {
        eye: eye.to_array(),
        target: target.to_array(),
        vertical_fov_deg: fov_degrees,
        distance_m: distance,
        framing: "auto",
    };
    (camera, info)
}

pub(super) fn camera(
    view: super::View,
    aspect: f32,
    framing: FramingMode,
    points: &[Vec3],
) -> (SceneCamera, CameraInfo) {
    match framing {
        FramingMode::Auto if !points.is_empty() => auto_camera(view, points, aspect),
        _ => fixed_camera(view, aspect),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::View;

    fn projected(camera: &SceneCamera, point: Vec3) -> (f32, f32) {
        let clip = camera.view_projection().unwrap() * point.extend(1.0);
        (clip.x / clip.w, clip.y / clip.w)
    }

    fn hair(length: f32, width: f32, count: usize) -> Vec<Vec3> {
        (0..count)
            .map(|index| {
                let t = index as f32 / (count - 1) as f32;
                let angle = t * std::f32::consts::TAU;
                Vec3::new(
                    width * angle.cos() * (0.3 + 0.7 * t),
                    0.78 - length * t,
                    0.03 + width * angle.sin(),
                )
            })
            .collect()
    }

    #[test]
    fn auto_framing_keeps_every_point_inside_the_margin() {
        let aspect = 16.0 / 9.0;
        for (label, guides) in [
            ("short", hair(0.10, 0.09, 40)),
            ("long", hair(0.70, 0.12, 80)),
            ("afro", hair(0.22, 0.24, 80)),
        ] {
            for view in [View::Front, View::Side, View::Back, View::CloseUp] {
                let points = framing_points(view, &guides);
                let (camera, info) = camera(view, aspect, FramingMode::Auto, &points);
                let limit = 1.0 / FRAMING_MARGIN + 1e-4;
                for point in &points {
                    let (x, y) = projected(&camera, *point);
                    assert!(
                        x.abs() <= limit && y.abs() <= limit,
                        "{label} {view:?}: point {point:?} outside margin: ({x}, {y}) camera={info:?}"
                    );
                }
                assert_eq!(info.framing, "auto");
                assert!(info.distance_m >= MIN_DISTANCE && info.distance_m <= MAX_DISTANCE);
            }
        }
    }

    #[test]
    fn short_styles_are_framed_large_and_long_styles_are_not_clipped() {
        let aspect = 16.0 / 9.0;
        for view in [View::Front, View::Side, View::Back] {
            let short_points = framing_points(view, &hair(0.10, 0.09, 40));
            let (short_camera, short_info) = camera(view, aspect, FramingMode::Auto, &short_points);
            let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
            for point in &short_points {
                let (_, y) = projected(&short_camera, *point);
                low = low.min(y);
                high = high.max(y);
            }
            assert!(
                low <= -0.55 && high >= 0.55,
                "short style should fill the frame in {view:?}: y=[{low}, {high}] {short_info:?}"
            );
            let fixed_short = framing_points(view, &hair(0.10, 0.09, 40));
            let (_, fixed_info) = camera(view, aspect, FramingMode::Fixed, &fixed_short);
            assert!(
                short_info.distance_m < fixed_info.distance_m,
                "auto framing should move closer for short styles in {view:?}"
            );

            let long_points = framing_points(view, &hair(0.70, 0.12, 80));
            let (long_camera, long_info) = camera(view, aspect, FramingMode::Auto, &long_points);
            let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
            for point in &long_points {
                let (_, y) = projected(&long_camera, *point);
                low = low.min(y);
                high = high.max(y);
            }
            assert!(
                low >= -0.95 && high <= 0.95,
                "long style clipped in {view:?}: y=[{low}, {high}] {long_info:?}"
            );
            assert!(long_info.distance_m > short_info.distance_m);
        }
    }

    #[test]
    fn fixed_mode_reproduces_round28_cameras() {
        let (camera, info) = camera(View::Front, 16.0 / 9.0, FramingMode::Fixed, &[]);
        assert_eq!(info.framing, "fixed");
        assert!(
            (info.distance_m - Vec3::new(0.0, 0.60, 1.32).distance(Vec3::new(0.0, 0.57, 0.03)))
                .abs()
                < 1e-6
        );
        assert!(camera.view_projection().is_ok());
    }
}
