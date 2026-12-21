//! Hair-focused studio camera framing for the look-dev closeups.
//!
//! Five base views: `back`, `side` and `detail` are hair-only studio frames (the
//! mannequin body/head is hidden so the frame is about the hair itself);
//! `crown` and `closeup` are tight head/hair views (crown/hairline from above;
//! 3/4 front close-up) that include the face/hairline so the hairline, skin and
//! eye limitations are visible honestly. Round 37 (v4) adds three much closer
//! macro views for five presets: `macro-braid` (plait / strand-body close-up,
//! hair-only), `macro-end` (strand ends/tips, hair-only) and `macro-part`
//! (parting/crown/hairline stubble close-up; head included so the scalp skin
//! under the stubble is visible). No view frames the full body.
use glam::Vec3;
use voxy_render::{SceneCamera, SceneProjection};

pub const VIEWS: [&str; 5] = ["back", "side", "crown", "detail", "closeup"];

/// Round-37 macro views (v4): 3 per macro preset, 5 presets = 15 extra frames.
pub const MACRO_VIEWS: [&str; 3] = ["macro-braid", "macro-end", "macro-part"];

/// Presets that get the three macro views (braid plait, wave/curl strand body
/// and tips, parting/hairline stubble).
pub const MACRO_PRESETS: [&str; 5] = ["braid", "soft-waves", "curly", "chignon", "wolf-cut"];

/// Round-39 crown macro view (v6): one extra head-included top view per crown
/// preset, exposing the crown/whorl patches (2 frames). NOT part of the 5x3
/// macro set: `sleek-long` and `bubble-ponytail` get only `macro-crown`.
pub const CROWN_MACRO_VIEW: &str = "macro-crown";
pub const CROWN_MACRO_PRESETS: [&str; 2] = ["sleek-long", "bubble-ponytail"];

/// Round-41 hairline macro view (v8): head-included front hairline/temple close-up
/// (24 deg, ~0.3-0.45 m) for 2 presets (chignon + high-ponytail; hair pulled back so
/// the front hairline/temple is exposed), exposing baby-hair wisps, the front-hairline
/// pink band and the hairline silhouette. Not part of the 5x3 macro set; wolf-cut was
/// dropped to keep the evidence inside the 38-39.5 MiB target.
pub const HAIRLINE_MACRO_VIEW: &str = "macro-hairline";
pub const HAIRLINE_MACRO_PRESETS: [&str; 2] = ["chignon", "high-ponytail"];

/// True for the 3 macro views plus the crown macro view (camera choice, macro
/// frame quality, DOF selection).
pub fn is_macro_view(view: &str) -> bool {
    MACRO_VIEWS.contains(&view) || view == CROWN_MACRO_VIEW || view == HAIRLINE_MACRO_VIEW
}

/// Whether the look-dev view renders the mannequin body/head (`side`, `crown`,
/// `closeup`, `macro-part`) or is a hair-only studio frame (`back`, `detail`,
/// `macro-braid`, `macro-end`). `side` needs the head because the profile hair
/// arc alone leaves a scalp-shaped gap; `macro-part` needs the scalp skin
/// under the stubble. `macro-braid`/`macro-end` stay hair-only.
pub fn includes_body(view: &str) -> bool {
    matches!(
        view,
        "side" | "crown" | "closeup" | "macro-part" | "macro-crown" | "macro-hairline"
    )
}

/// Base views plus the three macro views for macro presets unless the caller
/// passed an explicit `--views` list (debug/determinism runs).
pub fn views_for_preset(
    base: &[String],
    macro_presets: &[String],
    preset: &str,
    views_explicit: bool,
) -> Vec<String> {
    let mut views = base.to_vec();
    if !views_explicit && macro_presets.iter().any(|p| p == preset) {
        views.extend(MACRO_VIEWS.iter().map(|s| (*s).to_owned()));
    }
    if !views_explicit && CROWN_MACRO_PRESETS.contains(&preset) {
        views.push(CROWN_MACRO_VIEW.to_owned());
    }
    if !views_explicit && HAIRLINE_MACRO_PRESETS.contains(&preset) {
        views.push(HAIRLINE_MACRO_VIEW.to_owned());
    }
    views
}

/// Hair point samples with their strand arc (0 root .. 1 tip) from the GPU
/// surface frames, used by the macro camera fits (tips need the arc).
pub fn hair_samples(frames: &[voxy_render::FiberSurfaceFrame]) -> Vec<(Vec3, f32)> {
    frames
        .iter()
        .filter_map(|f| {
            let p = Vec3::from_array([f.position_arc[0], f.position_arc[1], f.position_arc[2]]);
            let arc = f.position_arc[3];
            (p.is_finite() && arc.is_finite()).then_some((p, arc.clamp(0.0, 1.0)))
        })
        .collect()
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

/// Midpoint of the axis-aligned bounds of `points` (used by the macro fits so
/// the framed subset is centred and fully inside the frame with margin).
fn bounds_center(points: &[Vec3]) -> Vec3 {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for p in points {
        if p.is_finite() {
            lo = lo.min(*p);
            hi = hi.max(*p);
        }
    }
    if lo.x.is_finite() && hi.x.is_finite() {
        (lo + hi) * 0.5
    } else {
        centroid(points)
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

/// Round-37 macro camera fits. `macro-braid` frames a ~0.2 m plait/strand-body
/// region around the mid-strand point cloud; `macro-end` frames the lowest tip
/// cluster (arc >= 0.90); `macro-part` is a fixed tight top-front crop of the
/// crown/parting/hairline (head included for the scalp). All use near-identical
/// 24 deg lens framing so the depth-CoC pass focuses on the hair plane.
#[expect(
    clippy::too_many_lines,
    reason = "three macro framing recipes with arc-subset bounds refit"
)]
pub fn macro_camera(
    view: &str,
    aspect: f32,
    samples: &[(Vec3, f32)],
) -> Result<LookCamera, String> {
    let valid: Vec<(Vec3, f32)> = samples
        .iter()
        .copied()
        .filter(|(p, a)| p.is_finite() && a.is_finite())
        .collect();
    if valid.is_empty() {
        return Err(format!("no hair samples for macro view {view}"));
    }
    let (target, dir, fov_deg, margin, min_d, max_d, points): (
        Vec3,
        Vec3,
        f32,
        f32,
        f32,
        f32,
        Vec<Vec3>,
    ) = match view {
        "macro-braid" => {
            let mid: Vec<(Vec3, f32)> = valid
                .iter()
                .copied()
                .filter(|(_, a)| (0.28..=0.80).contains(a))
                .collect();
            let pool = if mid.len() >= 80 { mid } else { valid.clone() };
            let all: Vec<Vec3> = pool.iter().map(|(p, _)| *p).collect();
            let seed = centroid(&all);
            let mut near: Vec<Vec3> = all
                .iter()
                .copied()
                .filter(|p| p.distance(seed) <= 0.13)
                .collect();
            if near.len() < 40 {
                near = all;
            }
            // Refit from the actual framed subset bounds (bbox centre, full
            // subset inside frame with margin) instead of centroid + tight clamp,
            // which left chignon cut off and clipped the braid top.
            let target = bounds_center(&near);
            (
                target,
                Vec3::new(0.30, 0.08, -1.0),
                24.0,
                1.18,
                0.14,
                1.10,
                near,
            )
        }
        "macro-end" => {
            let tips: Vec<(Vec3, f32)> =
                valid.iter().copied().filter(|(_, a)| *a >= 0.90).collect();
            let pool: Vec<(Vec3, f32)> = if tips.len() >= 40 {
                tips
            } else {
                valid.iter().copied().filter(|(_, a)| *a >= 0.75).collect()
            };
            let y_min = pool.iter().map(|(p, _)| p.y).fold(f32::INFINITY, f32::min);
            let low: Vec<Vec3> = pool
                .iter()
                .filter(|(p, _)| p.y <= y_min + 0.14)
                .map(|(p, _)| *p)
                .collect();
            let seed = centroid(&low);
            let mut near: Vec<Vec3> = low
                .iter()
                .copied()
                .filter(|p| p.distance(seed) <= 0.12)
                .collect();
            if near.len() < 24 {
                near = low;
            }
            let target = bounds_center(&near);
            (
                target,
                Vec3::new(0.36, 0.10, -1.0),
                24.0,
                1.18,
                0.14,
                1.10,
                near,
            )
        }
        "macro-part" => {
            let mut pts = Vec::new();
            head_box(&mut pts, 0.075, 0.775, 0.885, -0.05, 0.09);
            (
                Vec3::new(0.0, 0.82, 0.035),
                Vec3::new(0.22, 0.84, 0.50),
                24.0,
                1.10,
                0.13,
                0.30,
                pts,
            )
        }
        "macro-crown" => {
            // Round-39 crown macro: head-included top view of the crown/whorl so
            // the remaining crown patches are visible. Framed on a wider scalp box
            // than macro-part (whole crown, slightly front-of-top) and centred on
            // the crown point.
            let mut pts = Vec::new();
            head_box(&mut pts, 0.11, 0.775, 0.90, -0.12, 0.12);
            (
                Vec3::new(0.0, 0.833, 0.01),
                Vec3::new(0.0, 1.0, 0.18),
                24.0,
                1.12,
                0.15,
                0.65,
                pts,
            )
        }
        "macro-hairline" => {
            // Round-41 hairline macro: head-included front hairline/temple close-up,
            // 24 deg, ~0.3-0.45 m: framed on the front hairline/upper-forehead/temple
            // box (front-top of the head), camera front and slightly above-right so the
            // hairline silhouette, temple baby hairs and front pink band are visible.
            let mut pts = Vec::new();
            head_box(&mut pts, 0.088, 0.772, 0.860, 0.040, 0.118);
            (
                Vec3::new(0.0, 0.808, 0.078),
                Vec3::new(0.32, 0.22, 1.0),
                24.0,
                1.03,
                0.26,
                0.48,
                pts,
            )
        }
        other => return Err(format!("unknown macro view {other}")),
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
#[expect(
    clippy::too_many_lines,
    reason = "camera framing self-test covers 5 base views + 3 macro views"
)]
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
    // Round-37 macro views: synthetic strand samples with arcs (roots -> tips).
    let mut samples = Vec::new();
    for i in 0..600 {
        let arc = i as f32 / 599.0;
        let y = 0.36 + 0.49 * arc;
        for k in 0..4 {
            let x = 0.02 * (k as f32 - 1.5) + 0.01 * (arc * 9.0).sin();
            let z = 0.10 - 0.05 * (k as f32) + 0.02 * (arc * 7.0).cos();
            samples.push((Vec3::new(x, y, z), arc));
        }
    }
    if macro_camera("macro-nope", 1.0, &samples).is_ok() {
        return Err("unknown macro view accepted".into());
    }
    if macro_camera("macro-braid", 1.0, &[]).is_ok() {
        return Err("empty hair samples accepted".into());
    }
    if !includes_body("macro-part")
        || !includes_body("macro-crown")
        || !includes_body("macro-hairline")
        || includes_body("macro-braid")
        || includes_body("macro-end")
    {
        return Err("macro view body inclusion wrong".into());
    }
    for view in MACRO_VIEWS {
        let cam = macro_camera(view, 16.0 / 9.0, &samples)?;
        if !cam.distance_m.is_finite()
            || cam.distance_m < 0.09
            || cam.distance_m > 1.2
            || cam.fov_deg > 25.0
        {
            return Err(format!(
                "{view}: macro camera not close: d={} fov={}",
                cam.distance_m, cam.fov_deg
            ));
        }
        for v in cam.eye.iter().chain(cam.target.iter()) {
            if !v.is_finite() {
                return Err(format!("{view}: non-finite macro camera"));
            }
        }
        if cam.target[1] < 0.25 || cam.target[1] > 0.95 || cam.target[0].abs() > 0.3 {
            return Err(format!(
                "{view}: macro target not hair/head-focused {:?}",
                cam.target
            ));
        }
        if view == "macro-part" && cam.eye[1] < 0.85 {
            return Err(format!(
                "{view}: macro-part eye not above head {:?}",
                cam.eye
            ));
        }
        let vp = cam.camera.view_projection().map_err(|e| e.to_string())?;
        let clip = vp * Vec3::from_array(cam.target).extend(1.0);
        if clip.w <= 0.0 || (clip.x / clip.w).abs() > 0.03 || (clip.y / clip.w).abs() > 0.03 {
            return Err(format!("{view}: target not centred in macro frame"));
        }
    }
    let crown = macro_camera("macro-crown", 16.0 / 9.0, &samples)?;
    if !crown.distance_m.is_finite()
        || crown.distance_m < 0.09
        || crown.distance_m > 1.2
        || crown.fov_deg > 25.0
    {
        return Err(format!("macro-crown: odd camera d={}", crown.distance_m));
    }
    if crown.eye[1] < 0.9 || crown.target[1] < 0.78 {
        return Err(format!(
            "macro-crown: not a top-down crown view {:?}",
            crown.eye
        ));
    }
    let vp = crown.camera.view_projection().map_err(|e| e.to_string())?;
    let clip = vp * Vec3::from_array(crown.target).extend(1.0);
    if clip.w <= 0.0 || (clip.x / clip.w).abs() > 0.03 || (clip.y / clip.w).abs() > 0.03 {
        return Err("macro-crown: target not centred".into());
    }
    let hairline = macro_camera("macro-hairline", 16.0 / 9.0, &samples)?;
    if !hairline.distance_m.is_finite()
        || hairline.distance_m < 0.24
        || hairline.distance_m > 0.50
        || hairline.fov_deg > 25.0
    {
        return Err(format!(
            "macro-hairline: odd camera d={}",
            hairline.distance_m
        ));
    }
    if hairline.eye[2] < 0.15 || hairline.target[1] < 0.78 || hairline.target[2] < 0.02 {
        return Err(format!(
            "macro-hairline: not a front hairline/temple view {:?} ->
            {:?}",
            hairline.eye, hairline.target
        ));
    }
    let vp = hairline
        .camera
        .view_projection()
        .map_err(|e| e.to_string())?;
    let clip = vp * Vec3::from_array(hairline.target).extend(1.0);
    if clip.w <= 0.0 || (clip.x / clip.w).abs() > 0.03 || (clip.y / clip.w).abs() > 0.03 {
        return Err("macro-hairline: target not centred".into());
    }
    Ok(())
}
