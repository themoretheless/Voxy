//! Projection and screen-space limits for the built-in scene.
use super::*;

/// Preserve the shorter field of view. An orbiting unit cube fits at any
/// rotation even when a phone reports a tall portrait surface.
pub(super) fn cube_camera(aspect: f32) -> SceneCamera {
    let mut camera = perspective_camera(Vec3::new(3.0, 2.0, 4.0), Vec3::ZERO, aspect, 100.0);
    if aspect < 1.0
        && let SceneProjection::Perspective { vertical_fov, .. } = &mut camera.projection
    {
        *vertical_fov = 2.0 * ((*vertical_fov * 0.5).tan() / aspect).atan();
    }
    camera
}

#[cfg(target_os = "android")]
fn inset(window: &Window) -> [f32; 2] {
    use winit::platform::android::WindowExtAndroid;
    let rect = window.content_rect();
    // Edge-to-edge surfaces can include the status bar in the content rect.
    let status = 32.0 * window.scale_factor() as f32;
    [
        rect.left.max(0) as f32,
        (rect.top.max(0) as f32).max(status),
    ]
}

#[cfg(not(target_os = "android"))]
fn inset(_: &Window) -> [f32; 2] {
    [0.0; 2]
}

fn panel_model(width: f32, height: f32, offset: [f32; 2]) -> Mat4 {
    let x = offset[0].min(width * 0.5);
    let y = offset[1].min(height * 0.5);
    let scale = ((width - x) / 220.0).min((height - y) / 120.0).min(1.0);
    Mat4::from_scale_rotation_translation(
        Vec3::new(160.0 * scale, 64.0 * scale, 1.0),
        Quat::IDENTITY,
        Vec3::new(x + 110.0 * scale, height - y - 60.0 * scale, 0.0),
    )
}

pub(super) fn overlay(
    window: &Window,
    size: winit::dpi::PhysicalSize<u32>,
) -> Result<Mat4, Box<dyn std::error::Error>> {
    let (width, height) = (size.width as f32, size.height as f32);
    let vp = SceneCamera {
        eye: Vec3::Z,
        target: Vec3::ZERO,
        up: Vec3::Y,
        projection: SceneProjection::Orthographic {
            left: 0.0,
            right: width,
            bottom: 0.0,
            top: height,
            near: 0.0,
            far: 2.0,
        },
    }
    .view_projection()?;
    Ok(vp * panel_model(width, height, inset(window)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_cube_corners_fit_landscape_portrait_and_narrow_rotations() {
        let desktop = perspective_camera(Vec3::new(3.0, 2.0, 4.0), Vec3::ZERO, 1.5, 100.0);
        assert_eq!(cube_camera(1.5), desktop);
        for aspect in [1080.0 / 2340.0, 1.0, 2340.0 / 1080.0, 0.25] {
            let vp = cube_camera(aspect).view_projection().unwrap();
            for frame in 0..360 {
                let angle = (frame as f32).to_radians();
                let model = Mat4::from_rotation_y(angle) * Mat4::from_rotation_x(0.4 * angle);
                for x in [-1.0, 1.0] {
                    for y in [-1.0, 1.0] {
                        for z in [-1.0, 1.0] {
                            let p = (vp * model).project_point3(Vec3::new(x, y, z));
                            assert!(p.x.abs() < 0.9 && p.y.abs() < 0.9);
                            assert!((0.0..=1.0).contains(&p.z));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn overlay_fits_below_the_status_bar_and_survives_a_small_surface() {
        for (w, h, offset) in [(1080., 2340., [0., 88.]), (95., 55., [10., 14.])] {
            let model = panel_model(w, h, offset);
            let min = model.transform_point3(Vec3::new(-0.5, -0.5, 0.));
            let max = model.transform_point3(Vec3::new(0.5, 0.5, 0.));
            assert!(min.x >= offset[0] && min.y >= 0.);
            assert!(max.x <= w && max.y <= h - offset[1]);
            assert!(min.x < max.x && min.y < max.y);
        }
    }
}
