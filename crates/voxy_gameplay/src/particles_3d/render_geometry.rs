//! Render-mode-aware particle quad projection shared by the editor, native and
//! browser hosts.
//!
//! The three hosts paint particles as depth-sorted logical-pixel quads with a
//! single rotation about their center (their HUD sprite batch primitive). This
//! module is the single source of that geometry so every host interprets
//! [`ParticleRenderer3D`] identically:
//!
//! * [`ParticleRenderMode3D::Billboard`] is the legacy formula, arithmetic and
//!   all, so absent renderers (or all-default renderers) stay bit-identical.
//! * [`ParticleRenderMode3D::StretchedBillboard`] keeps `size` as the
//!   perpendicular width and stretches the length along the projected
//!   screen-space velocity direction plus `Particle3D::rotation`. Length is
//!   `size * length_scale * velocity_scale * |velocity|` where `|velocity|` is
//!   the world-space speed (world units/second); only the *direction* comes
//!   from projecting `position + velocity`. Zero speed, a zero `velocity_scale`
//!   or a velocity parallel to the view (zero projected direction) falls back
//!   to a regular billboard (with `Particle3D::rotation`).
//! * [`ParticleRenderMode3D::HorizontalBillboard`] and
//!   [`ParticleRenderMode3D::VerticalBillboard`] build a world-space quad
//!   (world XZ plane; world +Y plus the horizontal camera-right axis) whose
//!   world extent is derived from the logical-pixel `size`: the local
//!   projection derivative at the particle origin gives pixels per world unit
//!   along each quad axis, and the extent is picked so the projected edge
//!   length is `size * camera_scale` pixels. All four corners are projected
//!   with the normal clip test; if any corner is behind the camera or outside
//!   the clip volume the whole quad is culled. The screen representation is an
//!   oriented rectangle whose center is the mean of the four projected corners
//!   and whose width/height are the mean projected edge lengths (the longer
//!   edge defines the rotation). This is an approximation of the projected
//!   parallelogram, which cannot be represented exactly by the hosts'
//!   rect-and-rotation quad primitive.
//!
//! World-aligned modes ignore `Particle3D::rotation` (there is no in-plane
//! rotation) and use the projected particle center's `ndc.z` as the depth key.
//! Painting order, the lifetime fade, `size -> end_size` and
//! `color -> end_color` interpolation are unchanged from the billboard path.
//!
//! `min_particle_size` / `max_particle_size` clamp the interpolated logical
//! size after the lifetime `size -> end_size` ramp and the legacy 0.5 px
//! floor, and before the render-mode scaling: billboard width/height, the
//! stretched width and length and the world-aligned `camera_scale` target all
//! use the clamped effective size. A floor of `0` is off and a cap of `0` is
//! uncapped; the floor is applied first and the cap last (a positive cap wins
//! even below the legacy 0.5 px floor). The simulation's `Particle3D::size`
//! and `end_size` are never modified. The effective size stays finite and
//! positive (and at least the degenerate-quad threshold) so extreme authored
//! values cannot yield a NaN or zero-area quad.
//!
//! Mesh-renderer particles do not use the quad geometry: all three hosts build
//! projected triangles from `ParticleMesh3D::transformed_vertices` using
//! [`project_particle_point`] for each corner and [`particle_render_color`]
//! for the flat vertex colour, then order them with the shared
//! [`super::ParticleSortItem`] (see `mesh_renderer.rs`).

use glam::{Mat4, Vec2, Vec3, Vec4};

use super::{Particle3D, ParticleRenderMode3D, ParticleRenderer3D};

/// Largest stretched-billboard length in logical pixels. Keeps a very fast or
/// very long particle from producing an enormous quad.
pub const MAX_STRETCHED_BILLBOARD_LENGTH: f32 = 4096.0;

/// Smallest projected edge length (logical pixels); anything shorter is a
/// degenerate quad and culls the particle.
const MIN_QUAD_EXTENT: f32 = 1.0e-4;

/// Smallest fallback billboard size, matching the legacy host clamp.
const MIN_BILLBOARD_SIZE: f32 = 0.5;

/// World speed (units/second) at or below which the projected velocity
/// direction is considered zero and the stretched mode falls back.
const MIN_STRETCHED_SPEED: f32 = 1.0e-4;

/// A depth-keyed logical-pixel particle quad ready for a host sprite batch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleRenderQuad {
    /// Clip depth (`ndc.z`, larger is farther): the far-to-near sort key.
    pub depth: f32,
    /// Logical pixels `[x, y, width, height]`, top-left origin. The quad is
    /// rotated counter-clockwise about its center by [`Self::rotation`].
    pub rect: [f32; 4],
    /// Interpolated RGBA, already multiplied by the lifetime fade.
    pub color: [f32; 4],
    /// Counter-clockwise rotation in radians (clip-space `y` up convention).
    pub rotation: f32,
}

/// Projects one live particle using `renderer`'s mode, size and scales.
///
/// Returns `None` when the particle (or any corner of a world-aligned quad) is
/// behind the camera, outside the clip volume, non-finite or degenerate.
/// Depth sorting, blending and texture coordinates remain the host's job.
#[must_use]
pub fn particle_render_quad(
    particle: &Particle3D,
    renderer: ParticleRenderer3D,
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<ParticleRenderQuad> {
    let (screen, depth) = project_point(particle.position, view_projection, viewport)?;
    let (size, color) = particle_size_color(particle, &renderer);
    match renderer.render_mode {
        ParticleRenderMode3D::Billboard => Some(billboard_quad(
            screen,
            depth,
            size,
            particle.rotation,
            color,
        )),
        ParticleRenderMode3D::StretchedBillboard => Some(
            stretched_quad(
                particle,
                &renderer,
                screen,
                depth,
                size,
                color,
                view_projection,
                viewport,
            )
            .unwrap_or_else(|| billboard_quad(screen, depth, size, particle.rotation, color)),
        ),
        ParticleRenderMode3D::HorizontalBillboard | ParticleRenderMode3D::VerticalBillboard => {
            world_billboard_quad(
                particle,
                &renderer,
                screen,
                depth,
                size,
                color,
                view_projection,
                viewport,
            )
        }
    }
}

/// Legacy billboard arithmetic: `size x size` centered on the projected
/// particle and rotated by `particle.rotation`.
fn billboard_quad(
    screen: Vec2,
    depth: f32,
    size: f32,
    rotation: f32,
    color: [f32; 4],
) -> ParticleRenderQuad {
    ParticleRenderQuad {
        depth,
        rect: [screen.x - size * 0.5, screen.y - size * 0.5, size, size],
        color,
        rotation,
    }
}

/// `(effective clamped size, interpolated + faded color)`.
///
/// The color formula and the lifetime size interpolation are exactly the
/// legacy formula, in the same operation order, so an all-default renderer is
/// bit-identical. The optional floor (`min_particle_size > 0`) is applied
/// after the legacy 0.5 px minimum and the optional cap
/// (`max_particle_size > 0`) last. The result is always finite and at least
/// [`MIN_QUAD_EXTENT`] pixels so a hostile cap cannot produce a degenerate
/// quad.
fn particle_size_color(particle: &Particle3D, renderer: &ParticleRenderer3D) -> (f32, [f32; 4]) {
    let progress = (particle.age / particle.lifetime).clamp(0.0, 1.0);
    let mut size =
        (particle.size + (particle.end_size - particle.size) * progress).max(MIN_BILLBOARD_SIZE);
    if renderer.min_particle_size > 0.0 {
        size = size.max(renderer.min_particle_size);
    }
    if renderer.max_particle_size > 0.0 {
        size = size.min(renderer.max_particle_size);
    }
    if !size.is_finite() || size <= 0.0 {
        size = MIN_BILLBOARD_SIZE;
    }
    size = size.max(MIN_QUAD_EXTENT);
    let color = particle_render_color(particle);
    (size, color)
}

/// Interpolated, lifetime-faded particle colour shared by every host path.
///
/// The RGB channels interpolate `color -> end_color` by
/// `progress = age / lifetime` (clamped), and alpha applies the legacy
/// `(1 - progress)` fade in exactly that operation order. The editor mesh
/// particle path, the native player and the browser player all write this
/// colour into every vertex of a mesh template; billboard and trail geometry
/// keep using it through `particle_size_color` /
/// `particle_trail_strip_quads` bit-for-bit.
#[must_use]
pub fn particle_render_color(particle: &Particle3D) -> [f32; 4] {
    let progress = (particle.age / particle.lifetime).clamp(0.0, 1.0);
    let mut color = particle.color;
    for channel in 0..3 {
        color[channel] += (particle.end_color[channel] - particle.color[channel]) * progress;
    }
    color[3] = (particle.color[3] + (particle.end_color[3] - particle.color[3]) * progress)
        * (1.0 - progress);
    color
}

/// Stretched billboard; `None` means "fall back to the regular billboard".
#[expect(
    clippy::too_many_arguments,
    reason = "projection inputs and the already interpolated size/color keep the fallback path explicit"
)]
fn stretched_quad(
    particle: &Particle3D,
    renderer: &ParticleRenderer3D,
    screen: Vec2,
    depth: f32,
    size: f32,
    color: [f32; 4],
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<ParticleRenderQuad> {
    let velocity = Vec3::from_array(particle.velocity);
    let speed = velocity.length();
    if !speed.is_finite()
        || speed <= MIN_STRETCHED_SPEED
        || renderer.velocity_scale <= 0.0
        || renderer.length_scale <= 0.0
    {
        return None;
    }
    // Only the direction comes from screen space: project where the particle
    // would be one second later with the same view. Unclipped values keep
    // edge-of-screen particles oriented; a point behind the camera falls back.
    let origin = Vec3::from_array(particle.position);
    let travel = project_point_unclipped(origin + velocity, view_projection, viewport)?;
    let delta = travel - screen;
    let screen_speed = delta.length();
    if !screen_speed.is_finite() || screen_speed <= MIN_QUAD_EXTENT {
        return None;
    }
    let stretch = renderer.length_scale * renderer.velocity_scale * speed;
    if !stretch.is_finite() {
        return None;
    }
    let length = (size * stretch).clamp(MIN_BILLBOARD_SIZE, MAX_STRETCHED_BILLBOARD_LENGTH);
    if !length.is_finite() {
        return None;
    }
    Some(ParticleRenderQuad {
        depth,
        rect: [screen.x - length * 0.5, screen.y - size * 0.5, length, size],
        color,
        // Screen-space (y down) velocity to clip-space (y up) rotation, plus
        // the per-particle billboard rotation.
        rotation: (-delta.y).atan2(delta.x) + particle.rotation,
    })
}

/// World-aligned (horizontal/vertical) billboard from four projected corners.
#[expect(
    clippy::too_many_arguments,
    reason = "projection inputs and the already interpolated size/color keep the front-end branch explicit"
)]
fn world_billboard_quad(
    particle: &Particle3D,
    renderer: &ParticleRenderer3D,
    _screen: Vec2,
    depth: f32,
    size: f32,
    color: [f32; 4],
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<ParticleRenderQuad> {
    let target = size * renderer.camera_scale;
    if !target.is_finite() || target <= 0.0 {
        return None;
    }
    let origin = Vec3::from_array(particle.position);
    let (u_axis, v_axis) = match renderer.render_mode {
        ParticleRenderMode3D::HorizontalBillboard => (Vec3::X, Vec3::Z),
        ParticleRenderMode3D::VerticalBillboard => {
            let view = horizontal_view_direction(origin, view_projection)?;
            let right = Vec3::Y.cross(view);
            if right.length_squared() <= 1.0e-8 {
                return None;
            }
            (right.normalize(), Vec3::Y)
        }
        ParticleRenderMode3D::Billboard | ParticleRenderMode3D::StretchedBillboard => return None,
    };
    let u_scale = pixels_per_world_unit(origin, u_axis, view_projection, viewport)?;
    let v_scale = pixels_per_world_unit(origin, v_axis, view_projection, viewport)?;
    let u_half = target * 0.5 / u_scale;
    let v_half = target * 0.5 / v_scale;
    if !u_half.is_finite() || !v_half.is_finite() {
        return None;
    }
    let corners = [
        origin - u_axis * u_half - v_axis * v_half,
        origin + u_axis * u_half - v_axis * v_half,
        origin - u_axis * u_half + v_axis * v_half,
        origin + u_axis * u_half + v_axis * v_half,
    ];
    let mut projected = [Vec2::ZERO; 4];
    for (slot, corner) in projected.iter_mut().zip(corners) {
        *slot = project_point(corner.to_array(), view_projection, viewport)?.0;
    }
    let [a, b, c, d] = projected;
    let center = (a + b + c + d) * 0.25;
    let u_edge = ((b - a) + (d - c)) * 0.5;
    let v_edge = ((c - a) + (d - b)) * 0.5;
    let u_len = u_edge.length();
    let v_len = v_edge.length();
    if !u_len.is_finite()
        || !v_len.is_finite()
        || u_len <= MIN_QUAD_EXTENT
        || v_len <= MIN_QUAD_EXTENT
    {
        return None;
    }
    // Use the longer projected edge as the rectangle's local x axis; swapping
    // to the shorter one is the same rectangle rotated by a quarter turn and
    // stays stable when one axis is heavily foreshortened.
    let (axis, width, height) = if u_len >= v_len {
        (u_edge, u_len, v_len)
    } else {
        (v_edge, v_len, u_len)
    };
    Some(ParticleRenderQuad {
        depth,
        rect: [
            center.x - width * 0.5,
            center.y - height * 0.5,
            width,
            height,
        ],
        color,
        rotation: (-axis.y).atan2(axis.x),
    })
}

/// Horizontal direction from the particle toward the camera, used to face a
/// vertical billboard. The camera position is recovered by unprojecting the
/// near-plane center; only its horizontal direction is used and a top-down
/// view has no horizontal direction, which culls the edge-on quad.
fn horizontal_view_direction(origin: Vec3, view_projection: Mat4) -> Option<Vec3> {
    let inverse = view_projection.try_inverse()?;
    if !inverse.is_finite() {
        return None;
    }
    let near = inverse * Vec4::new(0.0, 0.0, 0.0, 1.0);
    if !near.is_finite() || near.w.abs() <= 1.0e-9 {
        return None;
    }
    let camera = near.truncate() / near.w;
    let mut direction = camera - origin;
    direction.y = 0.0;
    let length = direction.length();
    if !length.is_finite() || length <= 1.0e-5 {
        return None;
    }
    Some(direction / length)
}

/// Local logical pixels per world unit along `axis` at `origin` (projection
/// derivative, ignoring clip bounds so edge-of-screen quads still get a scale).
fn pixels_per_world_unit(
    origin: Vec3,
    axis: Vec3,
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<f32> {
    let clip = view_projection * origin.extend(1.0);
    let axis_clip = view_projection * axis.extend(0.0);
    if !clip.is_finite() || !axis_clip.is_finite() || clip.w <= 0.0 {
        return None;
    }
    let inv_w2 = 1.0 / (clip.w * clip.w);
    let ndc_dx = (axis_clip.x * clip.w - clip.x * axis_clip.w) * inv_w2;
    let ndc_dy = (axis_clip.y * clip.w - clip.y * axis_clip.w) * inv_w2;
    let screen_dx = ndc_dx * 0.5 * viewport.x;
    let screen_dy = -ndc_dy * 0.5 * viewport.y;
    let pixels = (screen_dx * screen_dx + screen_dy * screen_dy).sqrt();
    (pixels.is_finite() && pixels > 1.0e-6).then_some(pixels)
}

/// Clip-tested world-space projection to logical screen pixels plus `ndc.z`.
/// Points behind the camera, non-finite or outside `[-1, 1]^3` are rejected.
#[must_use]
pub fn project_particle_point(
    point: [f32; 3],
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<(Vec2, f32)> {
    project_point(point, view_projection, viewport)
}

fn project_point(point: [f32; 3], view_projection: Mat4, viewport: Vec2) -> Option<(Vec2, f32)> {
    let clip = view_projection * Vec4::new(point[0], point[1], point[2], 1.0);
    if !clip.is_finite() || clip.w <= 0.0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if !ndc.is_finite()
        || ndc.x < -1.0
        || ndc.x > 1.0
        || ndc.y < -1.0
        || ndc.y > 1.0
        || ndc.z < 0.0
        || ndc.z > 1.0
    {
        return None;
    }
    Some((
        Vec2::new(
            (ndc.x * 0.5 + 0.5) * viewport.x,
            (0.5 - ndc.y * 0.5) * viewport.y,
        ),
        ndc.z,
    ))
}

/// Clip-bounds-free projection used for the stretched billboard's screen-space
/// velocity direction (an off-screen velocity point still has a direction).
fn project_point_unclipped(point: Vec3, view_projection: Mat4, viewport: Vec2) -> Option<Vec2> {
    let clip = view_projection * point.extend(1.0);
    if !clip.is_finite() || clip.w <= 0.0 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if !ndc.is_finite() {
        return None;
    }
    Some(Vec2::new(
        (ndc.x * 0.5 + 0.5) * viewport.x,
        (0.5 - ndc.y * 0.5) * viewport.y,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::{proj::directx, view::look_at_mat4};

    fn particle() -> Particle3D {
        Particle3D {
            position: [0.0, 0.0, 0.5],
            velocity: [0.0; 3],
            age: 0.0,
            lifetime: 1.0,
            color: [1.0; 4],
            end_color: [1.0; 4],
            size: 10.0,
            end_size: 10.0,
            damping: 0.0,
            rotation: 0.0,
            angular_velocity: 0.0,
        }
    }

    fn viewport() -> Vec2 {
        Vec2::new(100.0, 100.0)
    }

    fn perspective() -> Mat4 {
        directx::perspective(55_f32.to_radians(), 1.0, 0.1, 100.0)
    }

    fn top_down_vp() -> Mat4 {
        let view = look_at_mat4(
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::ZERO,
            Vec3::new(0.0, 0.0, -1.0),
        );
        perspective() * view
    }

    fn front_vp() -> Mat4 {
        let view = look_at_mat4(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Vec3::Y);
        perspective() * view
    }

    fn rotated_vp() -> Mat4 {
        let view = look_at_mat4(
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
            Vec3::new(0.6, 0.8, 0.0),
        );
        perspective() * view
    }

    fn assert_close(actual: f32, expected: f32, what: &str) {
        assert!(
            (actual - expected).abs() < 1.0e-3,
            "{what}: {actual} != {expected}"
        );
    }

    #[test]
    fn billboard_matches_the_legacy_quad_formula() {
        let mut particle = particle();
        particle.position = [0.1, 0.2, 0.5];
        particle.age = 0.25;
        particle.size = 8.0;
        particle.end_size = 16.0;
        particle.color = [1.0, 0.5, 0.25, 1.0];
        particle.end_color = [0.0, 0.0, 1.0, 0.0];
        particle.rotation = 0.75;
        let quad = particle_render_quad(
            &particle,
            ParticleRenderer3D::default(),
            Mat4::IDENTITY,
            viewport(),
        )
        .unwrap();
        // Legacy: screen (55, 40), size 8 + (16-8)*0.25 = 10, alpha 0.75.
        assert_eq!(quad.depth, 0.5);
        assert_close(quad.rect[0], 50.0, "x");
        assert_close(quad.rect[1], 35.0, "y");
        assert_close(quad.rect[2], 10.0, "w");
        assert_close(quad.rect[3], 10.0, "h");
        assert_eq!(quad.rotation, 0.75);
        assert_close(quad.color[0], 0.75, "r");
        assert_close(quad.color[2], 0.4375, "b");
        assert_close(quad.color[3], 0.5625, "a");

        // Every scale field is ignored in billboard mode.
        let ignored = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::Billboard,
            length_scale: 20.0,
            velocity_scale: 10.0,
            camera_scale: 0.0,
            ..ParticleRenderer3D::default()
        };
        assert_eq!(
            particle_render_quad(&particle, ignored, Mat4::IDENTITY, viewport()).unwrap(),
            quad
        );
    }

    #[test]
    fn billboard_culls_behind_camera_and_outside_clip() {
        let mut behind = particle();
        behind.position = [0.0, 0.0, -0.5];
        assert!(
            particle_render_quad(
                &behind,
                ParticleRenderer3D::default(),
                Mat4::IDENTITY,
                viewport()
            )
            .is_none()
        );
        let mut edge = particle();
        edge.position = [1.01, 0.0, 0.5];
        assert!(
            particle_render_quad(
                &edge,
                ParticleRenderer3D::default(),
                Mat4::IDENTITY,
                viewport()
            )
            .is_none()
        );
    }

    #[test]
    fn stretched_billboard_follows_screen_velocity_and_keeps_width() {
        let mut particle = particle();
        particle.velocity = [1.0, 0.0, 0.0];
        let renderer = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::StretchedBillboard,
            length_scale: 2.0,
            velocity_scale: 1.0,
            camera_scale: 1.0,
            ..ParticleRenderer3D::default()
        };
        // Identity projection: screen x velocity = +50 px/s, world speed 1.
        let quad = particle_render_quad(&particle, renderer, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rotation, 0.0, "rotation");
        assert_close(quad.rect[2], 20.0, "length");
        assert_close(quad.rect[3], 10.0, "width");
        assert_close(quad.rect[0], 40.0, "x");
        assert_close(quad.rect[1], 45.0, "y");

        // +Y velocity points to screen-up (negative y): quarter turn CCW.
        particle.velocity = [0.0, 1.0, 0.0];
        let quad = particle_render_quad(&particle, renderer, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rotation, std::f32::consts::FRAC_PI_2, "rotation");
        assert_close(quad.rect[2], 20.0, "length");
        assert_close(quad.rect[3], 10.0, "width");

        // Length uses world speed, not the screen-space delta: at another
        // depth the same world speed gives the same length.
        let mut far = particle;
        far.position = [0.0, 0.0, 0.5];
        far.velocity = [0.5, 0.0, 0.0];
        let quad = particle_render_quad(&far, renderer, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rect[2], 10.0, "half speed length");
        // velocity_scale and length_scale multiply the stretch.
        let scaled = ParticleRenderer3D {
            length_scale: 3.0,
            velocity_scale: 2.0,
            ..renderer
        };
        let quad = particle_render_quad(&far, scaled, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rect[2], 30.0, "scaled length");
        // camera_scale does not affect stretched length.
        let camera = ParticleRenderer3D {
            camera_scale: 10.0,
            ..renderer
        };
        let quad = particle_render_quad(&far, camera, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rect[2], 10.0, "camera scale ignored");
    }

    #[test]
    fn stretched_billboard_falls_back_to_billboard_without_velocity() {
        let mut particle = particle();
        particle.rotation = 0.5;
        let renderer = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::StretchedBillboard,
            length_scale: 2.0,
            velocity_scale: 1.0,
            camera_scale: 1.0,
            ..ParticleRenderer3D::default()
        };
        let billboard = particle_render_quad(
            &particle,
            ParticleRenderer3D::default(),
            Mat4::IDENTITY,
            viewport(),
        )
        .unwrap();
        // Zero velocity falls back to the exact legacy billboard (rotation included).
        assert_eq!(
            particle_render_quad(&particle, renderer, Mat4::IDENTITY, viewport()).unwrap(),
            billboard
        );
        // velocity_scale == 0 disables stretching as well.
        particle.velocity = [1.0, 0.0, 0.0];
        let disabled = ParticleRenderer3D {
            velocity_scale: 0.0,
            ..renderer
        };
        assert_eq!(
            particle_render_quad(&particle, disabled, Mat4::IDENTITY, viewport()).unwrap(),
            billboard
        );
        // A velocity parallel to the view has no screen-space direction.
        particle.velocity = [0.0, 0.0, 1.0];
        assert_eq!(
            particle_render_quad(&particle, renderer, Mat4::IDENTITY, viewport()).unwrap(),
            billboard
        );
    }

    #[test]
    fn stretched_billboard_clamps_extreme_lengths() {
        let mut particle = particle();
        particle.velocity = [5000.0, 0.0, 0.0];
        let renderer = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::StretchedBillboard,
            length_scale: 20.0,
            velocity_scale: 10.0,
            camera_scale: 1.0,
            ..ParticleRenderer3D::default()
        };
        let quad = particle_render_quad(&particle, renderer, Mat4::IDENTITY, viewport()).unwrap();
        assert_eq!(quad.rect[2], MAX_STRETCHED_BILLBOARD_LENGTH);
        assert_close(quad.rotation, 0.0, "rotation");
    }

    #[test]
    fn horizontal_billboard_projects_xz_quad_and_derives_extent_from_size() {
        let renderer = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::HorizontalBillboard,
            length_scale: 2.0,
            velocity_scale: 1.0,
            camera_scale: 1.0,
            ..ParticleRenderer3D::default()
        };
        let mut centered = particle();
        centered.position = [0.0, 0.0, 0.0];
        let quad = particle_render_quad(&centered, renderer, top_down_vp(), viewport()).unwrap();
        // Top-down camera: XZ is screen-aligned and a 10 px size maps to a
        // 10x10 logical-pixel rectangle centered on the particle.
        assert_close(quad.rect[2], 10.0, "width");
        assert_close(quad.rect[3], 10.0, "height");
        assert_close(quad.rect[0], 45.0, "x");
        assert_close(quad.rect[1], 45.0, "y");
        assert_close(quad.rotation, 0.0, "rotation");
        assert!(quad.depth > 0.0 && quad.depth < 1.0);

        // camera_scale multiplies the projected extent.
        let scaled = ParticleRenderer3D {
            camera_scale: 2.0,
            ..renderer
        };
        let quad = particle_render_quad(&centered, scaled, top_down_vp(), viewport()).unwrap();
        assert_close(quad.rect[2], 20.0, "scaled width");
        assert_close(quad.rect[3], 20.0, "scaled height");
        assert_close(quad.rect[0], 40.0, "scaled x");
        assert_close(quad.rect[1], 40.0, "scaled y");

        // A zero camera scale collapses (culls) the world quad.
        let collapsed = ParticleRenderer3D {
            camera_scale: 0.0,
            ..renderer
        };
        assert!(particle_render_quad(&centered, collapsed, top_down_vp(), viewport()).is_none());

        // A front camera sees the XZ plane edge-on: degenerate, culled.
        assert!(particle_render_quad(&centered, renderer, front_vp(), viewport()).is_none());

        // World position moves the quad; size includes the end-size ramp.
        let mut moved = particle();
        moved.position = [1.0, 0.0, -1.0];
        moved.age = 0.5;
        moved.size = 4.0;
        moved.end_size = 8.0;
        let quad = particle_render_quad(&moved, renderer, top_down_vp(), viewport()).unwrap();
        let expected = project_point(moved.position, top_down_vp(), viewport())
            .unwrap()
            .0;
        assert_close(quad.rect[2], 6.0, "interpolated width");
        assert_close(quad.rect[3], 6.0, "interpolated height");
        assert_close(quad.rect[0] + 3.0, expected.x, "center x");
        assert_close(quad.rect[1] + 3.0, expected.y, "center y");
    }

    #[test]
    fn vertical_billboard_stays_upright_and_faces_the_camera_horizontally() {
        let renderer = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::VerticalBillboard,
            length_scale: 2.0,
            velocity_scale: 1.0,
            camera_scale: 1.0,
            ..ParticleRenderer3D::default()
        };
        let quad = particle_render_quad(&particle(), renderer, front_vp(), viewport()).unwrap();
        assert_close(quad.rect[2], 10.0, "width");
        assert_close(quad.rect[3], 10.0, "height");
        assert_close(quad.rect[0], 45.0, "x");
        assert_close(quad.rect[1], 45.0, "y");
        assert_close(quad.rotation, 0.0, "upright rotation");

        // A rolled camera rotates the projected world-Y axis: with up=(0.6,0.8,0)
        // the world X axis projects at atan2(0.6, 0.8) counter-clockwise.
        let quad = particle_render_quad(&particle(), renderer, rotated_vp(), viewport()).unwrap();
        assert_close(quad.rotation, 0.6_f32.atan2(0.8), "rolled rotation");
        assert_close(quad.rect[2], 10.0, "rolled width");
        assert_close(quad.rect[3], 10.0, "rolled height");

        // Off-axis particle: the quad plane yaws toward the camera while staying
        // vertical, so its projected square remains a screen-space square.
        let mut off_axis = particle();
        off_axis.position = [2.0, 0.0, 0.0];
        let quad = particle_render_quad(&off_axis, renderer, front_vp(), viewport()).unwrap();
        assert!(quad.rect[2] > 0.0 && quad.rect[3] > 0.0);
        assert_close(quad.rect[2], quad.rect[3], "square screen quad");
        assert!(quad.depth.is_finite());

        // Viewed straight down at the optical axis, a vertical plane is
        // edge-on: culled.
        let mut centered = particle();
        centered.position = [0.0, 0.0, 0.0];
        assert!(particle_render_quad(&centered, renderer, top_down_vp(), viewport()).is_none());
    }

    #[test]
    fn world_billboards_cull_when_a_projected_corner_leaves_the_clip() {
        let renderer = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::HorizontalBillboard,
            length_scale: 2.0,
            velocity_scale: 1.0,
            camera_scale: 1.0,
            ..ParticleRenderer3D::default()
        };
        // Near the right edge of the frustum: a 20 px quad has a corner outside.
        let mut edge = particle();
        edge.position = [2.3, 0.0, 0.0];
        edge.size = 20.0;
        edge.end_size = 20.0;
        assert!(particle_render_quad(&edge, renderer, top_down_vp(), viewport()).is_none());
        edge.size = 5.0;
        edge.end_size = 5.0;
        assert!(particle_render_quad(&edge, renderer, top_down_vp(), viewport()).is_some());

        // Camera close to the particle with a tiny viewport: the quad's corners
        // pass behind the camera even though the center is visible.
        let viewport_20 = Vec2::new(20.0, 20.0);
        let mut close = particle();
        close.position = [0.0, 0.0, 0.0];
        close.size = 64.0;
        close.end_size = 64.0;
        assert!(particle_render_quad(&close, renderer, top_down_vp(), viewport_20).is_none());

        let vertical = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::VerticalBillboard,
            ..renderer
        };
        let mut edge = particle();
        edge.position = [2.3, 0.0, 0.0];
        edge.size = 20.0;
        edge.end_size = 20.0;
        assert!(particle_render_quad(&edge, vertical, front_vp(), viewport()).is_none());
    }

    #[test]
    fn world_billboards_ignore_particle_rotation() {
        let renderer = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::VerticalBillboard,
            length_scale: 2.0,
            velocity_scale: 1.0,
            camera_scale: 1.0,
            ..ParticleRenderer3D::default()
        };
        let mut rotated = particle();
        rotated.rotation = 0.9;
        let plain = particle();
        assert_eq!(
            particle_render_quad(&rotated, renderer, front_vp(), viewport()).unwrap(),
            particle_render_quad(&plain, renderer, front_vp(), viewport()).unwrap()
        );
    }

    fn clamped_renderer(
        render_mode: ParticleRenderMode3D,
        min_particle_size: f32,
        max_particle_size: f32,
    ) -> ParticleRenderer3D {
        ParticleRenderer3D {
            render_mode,
            min_particle_size,
            max_particle_size,
            ..ParticleRenderer3D::default()
        }
    }

    #[test]
    fn size_clamps_apply_to_the_rendered_quad_in_every_render_mode() {
        // identity-projected billboard: a 10 px square centered at (50, 50).
        let billboard_particle = particle();
        let billboard = |min, max| {
            particle_render_quad(
                &billboard_particle,
                clamped_renderer(ParticleRenderMode3D::Billboard, min, max),
                Mat4::IDENTITY,
                viewport(),
            )
            .unwrap()
        };
        let base = billboard(0.0, 0.0);
        assert_close(base.rect[2], 10.0, "legacy width");
        assert_close(base.rect[3], 10.0, "legacy height");
        let floored = billboard(20.0, 0.0);
        assert_close(floored.rect[2], 20.0, "billboard floor width");
        assert_close(floored.rect[3], 20.0, "billboard floor height");
        assert_close(floored.rect[0], 40.0, "billboard floor x");
        let capped = billboard(0.0, 6.0);
        assert_close(capped.rect[2], 6.0, "billboard cap width");
        assert_close(capped.rect[3], 6.0, "billboard cap height");
        let banded = billboard(20.0, 30.0);
        assert_close(banded.rect[2], 20.0, "billboard floor inside band");
        let mut large = billboard_particle;
        large.size = 40.0;
        large.end_size = 40.0;
        let band_cap = particle_render_quad(
            &large,
            clamped_renderer(ParticleRenderMode3D::Billboard, 20.0, 30.0),
            Mat4::IDENTITY,
            viewport(),
        )
        .unwrap();
        assert_close(band_cap.rect[2], 30.0, "billboard cap inside band");

        // stretched billboard: width = size (height), length = size * 2 (speed 1).
        let mut moving = particle();
        moving.position = [0.0, 0.0, 0.0];
        moving.velocity = [1.0, 0.0, 0.0];
        let stretched = |min, max| {
            particle_render_quad(
                &moving,
                clamped_renderer(ParticleRenderMode3D::StretchedBillboard, min, max),
                Mat4::IDENTITY,
                viewport(),
            )
            .unwrap()
        };
        let base = stretched(0.0, 0.0);
        assert_close(base.rect[2], 20.0, "stretched legacy length");
        assert_close(base.rect[3], 10.0, "stretched legacy width");
        let floored = stretched(20.0, 0.0);
        assert_close(floored.rect[2], 40.0, "stretched floor length");
        assert_close(floored.rect[3], 20.0, "stretched floor width");
        let capped = stretched(0.0, 6.0);
        assert_close(capped.rect[2], 12.0, "stretched cap length");
        assert_close(capped.rect[3], 6.0, "stretched cap width");

        // horizontal billboard: top-down square of the effective size.
        let mut centered = particle();
        centered.position = [0.0, 0.0, 0.0];
        let horizontal = |min, max| {
            particle_render_quad(
                &centered,
                clamped_renderer(ParticleRenderMode3D::HorizontalBillboard, min, max),
                top_down_vp(),
                viewport(),
            )
            .unwrap()
        };
        assert_close(horizontal(0.0, 0.0).rect[2], 10.0, "horizontal legacy");
        let floored = horizontal(20.0, 0.0);
        assert_close(floored.rect[2], 20.0, "horizontal floor width");
        assert_close(floored.rect[3], 20.0, "horizontal floor height");
        let capped = horizontal(0.0, 6.0);
        assert_close(capped.rect[2], 6.0, "horizontal cap width");
        assert_close(capped.rect[3], 6.0, "horizontal cap height");

        // vertical billboard: front-view square of the effective size.
        let vertical = |min, max| {
            particle_render_quad(
                &particle(),
                clamped_renderer(ParticleRenderMode3D::VerticalBillboard, min, max),
                front_vp(),
                viewport(),
            )
            .unwrap()
        };
        assert_close(vertical(0.0, 0.0).rect[2], 10.0, "vertical legacy");
        let floored = vertical(20.0, 0.0);
        assert_close(floored.rect[2], 20.0, "vertical floor width");
        assert_close(floored.rect[3], 20.0, "vertical floor height");
        let capped = vertical(0.0, 6.0);
        assert_close(capped.rect[2], 6.0, "vertical cap width");
        assert_close(capped.rect[3], 6.0, "vertical cap height");
    }

    #[test]
    fn size_clamps_follow_lifetime_interpolation_without_touching_the_particle() {
        let mut fading = particle();
        fading.age = 0.5;
        fading.size = 4.0;
        fading.end_size = 16.0;
        // Lifetime interpolation gives 4 + (16 - 4) * 0.5 = 10 px.
        let banded = ParticleRenderer3D {
            min_particle_size: 12.0,
            max_particle_size: 20.0,
            ..ParticleRenderer3D::default()
        };
        let quad = particle_render_quad(&fading, banded, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rect[2], 12.0, "interpolated size lifted to floor");
        assert_close(quad.rect[3], 12.0, "interpolated height lifted to floor");
        let capped = ParticleRenderer3D {
            max_particle_size: 8.0,
            ..ParticleRenderer3D::default()
        };
        let quad = particle_render_quad(&fading, capped, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rect[2], 8.0, "interpolated size capped");
        assert_close(quad.rect[3], 8.0, "interpolated height capped");
        // The simulation particle is untouched: only the rendered size changes.
        assert_eq!(fading.size, 4.0);
        assert_eq!(fading.end_size, 16.0);
        assert_eq!(fading.age, 0.5);

        // A stretched quad uses the clamped interpolated size for both axes.
        fading.velocity = [1.0, 0.0, 0.0];
        let stretched = ParticleRenderer3D {
            render_mode: ParticleRenderMode3D::StretchedBillboard,
            max_particle_size: 8.0,
            ..ParticleRenderer3D::default()
        };
        let quad = particle_render_quad(&fading, stretched, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rect[2], 16.0, "clamped stretched length");
        assert_close(quad.rect[3], 8.0, "clamped stretched width");
        assert_eq!(fading.size, 4.0);
        assert_eq!(fading.end_size, 16.0);
    }

    #[test]
    fn zero_size_clamps_are_off_and_extreme_values_stay_finite_and_positive() {
        let p = particle();
        let legacy = particle_render_quad(
            &p,
            ParticleRenderer3D::default(),
            Mat4::IDENTITY,
            viewport(),
        )
        .unwrap();
        let explicit_zero = ParticleRenderer3D {
            min_particle_size: 0.0,
            max_particle_size: 0.0,
            ..ParticleRenderer3D::default()
        };
        assert_eq!(
            particle_render_quad(&p, explicit_zero, Mat4::IDENTITY, viewport()).unwrap(),
            legacy
        );

        // A floor below the legacy 0.5 px minimum cannot lower it; a cap can
        // go below it because the cap is applied last.
        let mut tiny = particle();
        tiny.size = 0.01;
        tiny.end_size = 0.01;
        let floor_below_legacy = ParticleRenderer3D {
            min_particle_size: 0.1,
            ..ParticleRenderer3D::default()
        };
        let quad =
            particle_render_quad(&tiny, floor_below_legacy, Mat4::IDENTITY, viewport()).unwrap();
        assert_eq!(quad.rect[2], MIN_BILLBOARD_SIZE);
        let cap_below_legacy = ParticleRenderer3D {
            max_particle_size: 0.25,
            ..ParticleRenderer3D::default()
        };
        let quad = particle_render_quad(&p, cap_below_legacy, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rect[2], 0.25, "cap below legacy floor");
        assert_close(quad.rect[3], 0.25, "cap below legacy floor height");

        // A hostile tiny cap is still floored at the shared degenerate
        // threshold, and an invalid inverted band lets the cap win last.
        let tiny_cap = ParticleRenderer3D {
            max_particle_size: 1.0e-9,
            ..ParticleRenderer3D::default()
        };
        let quad = particle_render_quad(&p, tiny_cap, Mat4::IDENTITY, viewport()).unwrap();
        assert_eq!(quad.rect[2], MIN_QUAD_EXTENT);
        assert_eq!(quad.rect[3], MIN_QUAD_EXTENT);
        let inverted = ParticleRenderer3D {
            min_particle_size: 20.0,
            max_particle_size: 6.0,
            ..ParticleRenderer3D::default()
        };
        assert!(!inverted.valid());
        let quad = particle_render_quad(&p, inverted, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rect[2], 6.0, "cap applied after the floor");

        // NaN particle sizes fall back to the legacy floor and the clamps
        // still apply; non-finite clamp values are ignored by the geometry.
        let mut nan = particle();
        nan.size = f32::NAN;
        nan.end_size = f32::NAN;
        let floor = ParticleRenderer3D {
            min_particle_size: 2.0,
            ..ParticleRenderer3D::default()
        };
        let quad = particle_render_quad(&nan, floor, Mat4::IDENTITY, viewport()).unwrap();
        assert_eq!(quad.rect[2], 2.0);
        assert!(quad.rect.iter().all(|value| value.is_finite()));
        let nan_limits = ParticleRenderer3D {
            min_particle_size: f32::NAN,
            max_particle_size: f32::NAN,
            ..ParticleRenderer3D::default()
        };
        assert!(!nan_limits.valid());
        let quad = particle_render_quad(&p, nan_limits, Mat4::IDENTITY, viewport()).unwrap();
        assert_close(quad.rect[2], 10.0, "non-finite limits ignored");
    }
}
