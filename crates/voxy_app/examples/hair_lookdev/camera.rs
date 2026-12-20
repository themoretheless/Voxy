//! Hair-focused studio camera framing for the look-dev closeups.
//!
//! Five views: `back`, `side` and `detail` are hair-only studio frames (the
//! mannequin body/head is hidden so the frame is about the hair itself);
//! `crown` and `closeup` are tight head/hair views (crown/hairline from above;
//! 3/4 front close-up) that include the face/hairline so the hairline, skin and
//! eye limitations are visible honestly. No view frames the full body.
use glam::Vec3;
use voxy_render::{SceneCamera, SceneProjection};

pub const VIEWS: [&str; 5] = ["back", "side", "crown", "detail", "closeup"];

/// Whether the look-dev view renders the mannequin body/head (`side`, `crown`,
/// `closeup`) or is a hair-only studio frame (`back`, `detail`). `side` needs
/// the head because the profile hair arc alone leaves a scalp-shaped gap.
pub fn includes_body(view: &str) -> bool {
    matches!(view, "side" | "crown" | "closeup")
}

#[derive(Clone, Debug)]
pub struct LookCamera {
    pub camera: SceneCamera,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub distance_m: f32,
    pub fov_deg: f32,
}

fn head_box(points: &mut Vec<Vec3>, half_x: f32, y0: f32, y1: f32, z0: f32, z1: f32) {
    for x in [-half_x, half_x] {
        for y in [y0, y1] {
            for z in [z0, z1] {
                points.push(Vec3::new(x, y, 0.03 + z));
            }
        }
    }
}

fn centroid(points: &[Vec3]) -> Vec3 {
    let mut sum = Vec3::ZERO;
    let mut n = 0usize;
    for p in points {
        if p.is_finite() {
            sum += *p;
            n += 1;
        }
    }
    if n == 0 {
        Vec3::new(0.0, 0.72, 0.03)
    } else {
        sum / n as f32
    }
}

/// Fits a perspective camera looking along `-dir` at `target` so every point
/// fits in frame with `margin`, then clamps the distance to `[min_d, max_d]`.
#[expect(clippy::too_many_arguments, reason = "explicit camera fit parameters")]
fn fit(
    target: Vec3,
    dir: Vec3,
    points: &[Vec3],
    aspect: f32,
    fov_deg: f32,
    margin: f32,
    min_d: f32,
    max_d: f32,
) -> (SceneCamera, f32) {
    let dir = dir.normalize();
    let forward = -dir;
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward).normalize();
    let fov = fov_deg.to_radians();
    let tan_v = (fov * 0.5).tan();
    let tan_h = tan_v * aspect;
    let mut need = 0.0_f32;
    for p in points {
        let r = *p - target;
        let x = r.dot(right).abs();
        let y = r.dot(up).abs();
        let z = r.dot(dir);
        let d = (x / tan_h).max(y / tan_v) + z;
        need = need.max(d);
    }
    let distance = (need * margin).clamp(min_d, max_d);
    let eye = target + dir * distance;
    (
        SceneCamera {
            eye,
            target,
            up: Vec3::Y,
            projection: SceneProjection::Perspective {
                vertical_fov: fov,
                aspect,
                near: 0.01,
                far: 10.0,
            },
        },
        distance,
    )
}

/// Builds the look-dev camera for `view` from the groom's guide positions
/// (`demo.gpu_hair_surface_frames()` node positions).
pub fn look_camera(view: &str, aspect: f32, guides: &[Vec3]) -> Result<LookCamera, String> {
    let valid: Vec<Vec3> = guides.iter().copied().filter(|p| p.is_finite()).collect();
    if valid.is_empty() {
        return Err(format!("no hair guides for view {view}"));
    }
    let y_min = valid.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let y_max = valid.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    let mut points: Vec<Vec3> = Vec::new();
    // (target, direction, fov, margin, min distance, max distance)
    let (target, dir, fov_deg, margin, min_d, max_d): (Vec3, Vec3, f32, f32, f32, f32) = match view
    {
        "back" => {
            // Hair-only frame: fit the actual hair guides only (no head box), so
            // short styles fill the frame instead of floating in empty backdrop.
            points.extend(valid.iter().copied());
            (
                centroid(&points),
                Vec3::new(-0.03, 0.08, -1.0),
                30.0,
                1.08,
                0.24,
                1.7,
            )
        }
        "side" => {
            // Tight profile head/hair close-up (head included; torso out of
            // frame). Hair shorter than the crop is fully shown; long lengths
            // are shown by `back`.
            let _ = (y_min, y_max);
            head_box(&mut points, 0.15, 0.62, 0.89, -0.11, 0.17);
            (
                Vec3::new(0.0, 0.74, 0.02),
                Vec3::new(1.0, 0.06, 0.18),
                26.0,
                1.12,
                0.42,
                0.78,
            )
        }
        "crown" => {
            // Tight top-front view of crown/hairline: fixed target on the scalp
            // top, fit to the head box only so the torso never enters frame.
            head_box(&mut points, 0.15, 0.72, 0.89, -0.11, 0.16);
            (
                Vec3::new(0.0, 0.815, 0.035),
                Vec3::new(0.24, 0.82, 0.52),
                26.0,
                1.12,
                0.40,
                0.50,
            )
        }
        "closeup" => {
            head_box(&mut points, 0.14, 0.64, 0.89, -0.09, 0.17);
            (
                Vec3::new(0.0, 0.735, 0.02),
                Vec3::new(0.42, 0.08, 1.0),
                26.0,
                1.12,
                0.42,
                0.72,
            )
        }
        "detail" => {
            // Hair-only lower/braid/ponytail detail: guides below the crown.
            let cut = (y_max - 0.16).min(0.78);
            let mut lower: Vec<Vec3> = valid.iter().copied().filter(|p| p.y <= cut).collect();
            if lower.len() < 12 {
                let cut2 = y_max - 0.08;
                lower = valid.iter().copied().filter(|p| p.y <= cut2).collect();
            }
            if lower.is_empty() {
                lower.clone_from(&valid);
            }
            points.extend(lower.iter().copied());
            (
                centroid(&points),
                Vec3::new(0.34, 0.05, -1.0),
                30.0,
                1.24,
                0.24,
                0.95,
            )
        }
        other => return Err(format!("unknown lookdev view {other}")),
    };
    let (camera, distance) = fit(target, dir, &points, aspect, fov_deg, margin, min_d, max_d);
    Ok(LookCamera {
        eye: camera.eye.to_array(),
        target: camera.target.to_array(),
        distance_m: distance,
        fov_deg,
        camera,
    })
}

/// Pure self-test: every view yields a finite camera aimed at hair/head only
/// (target within the head/hair box, eye outside the head, positive distance).
pub fn self_test() -> Result<(), String> {
    // Synthetic long-hair guide cloud (0.34..0.85 m).
    let mut long = Vec::new();
    for i in 0..120 {
        let y = 0.34 + 0.51 * (i as f32 / 119.0);
        long.push(Vec3::new(
            (i % 5) as f32 * 0.02 - 0.04,
            y,
            0.12 - (i % 3) as f32 * 0.04,
        ));
    }
    for view in VIEWS {
        let cam = look_camera(view, 16.0 / 9.0, &long)?;
        if !cam.distance_m.is_finite() || cam.distance_m < 0.2 || cam.distance_m > 2.5 {
            return Err(format!("{view}: odd distance {}", cam.distance_m));
        }
        for v in cam.eye.iter().chain(cam.target.iter()) {
            if !v.is_finite() {
                return Err(format!("{view}: non-finite camera"));
            }
        }
        if cam.target[1] < 0.25 || cam.target[1] > 0.95 || cam.target[0].abs() > 0.3 {
            return Err(format!(
                "{view}: target not head/hair-focused {:?}",
                cam.target
            ));
        }
        if cam.eye[2].abs() < 0.15 && cam.eye[1] < 0.8 {
            return Err(format!("{view}: eye inside head? {:?}", cam.eye));
        }
        let vp = cam.camera.view_projection().map_err(|e| e.to_string())?;
        let mut probe = vec![Vec3::from_array(cam.target)];
        match view {
            "back" => {
                probe.push(Vec3::new(0.0, 0.34, 0.05));
            }
            "side" => {
                probe.push(Vec3::new(0.0, 0.86, 0.02));
            }
            "closeup" => {
                probe.push(Vec3::new(0.0, 0.86, 0.02));
                probe.push(Vec3::new(0.0, 0.64, 0.18));
            }
            "crown" => {
                probe.push(Vec3::new(0.0, 0.86, 0.10));
            }
            _ => {}
        }
        for p in probe {
            let clip = vp * p.extend(1.0);
            if clip.w <= 0.0 {
                return Err(format!("{view}: point behind camera {p:?}"));
            }
            let x = clip.x / clip.w;
            let y = clip.y / clip.w;
            if x.abs() > 1.02 || y.abs() > 1.02 {
                return Err(format!("{view}: point outside frame {p:?}: ({x},{y})"));
            }
        }
    }
    if look_camera("nope", 1.0, &long).is_ok() {
        return Err("unknown view accepted".into());
    }
    if look_camera("back", 1.0, &[]).is_ok() {
        return Err("empty guides accepted".into());
    }
    Ok(())
}
