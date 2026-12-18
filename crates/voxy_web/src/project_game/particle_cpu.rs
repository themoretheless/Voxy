//! Host-testable screen-space particle billboards for the browser player.
//!
//! The browser UI/overlay pipeline paints logical-pixel quads with a screen
//! transform and no depth test. This module mirrors the native player and
//! editor billboard path: project live world-space [`Particle3D`]s through the
//! active scene camera into top-left logical pixels, cull anything behind the
//! camera or outside the clip volume, interpolate size and colour, apply the
//! lifetime fade, then sort far-to-near for painter's order.
//!
//! Depth simplification: billboards are screen-space overlay quads in the same
//! layer as HUD panels. They are depth-ordered relative to each other only and
//! are never occluded by world geometry, exactly like the native/editor
//! screen-space billboard overlays. Textured sprites, trails and mesh
//! renderers are not part of this first step; every live particle draws as its
//! tinted untextured quad.
use glam::{Mat4, Vec2, Vec4};
use voxy_gameplay::Particle3D;
use voxy_render::UiQuad;

/// Projects one particle billboard to its logical-pixel quad and clip depth.
///
/// The returned depth key is `ndc.z` (farther is larger). `None` means the
/// particle is behind the camera, non-finite, or outside the clip volume.
pub(crate) fn billboard(
    particle: &Particle3D,
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<(f32, UiQuad)> {
    let clip = view_projection
        * Vec4::new(
            particle.position[0],
            particle.position[1],
            particle.position[2],
            1.0,
        );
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
    let progress = (particle.age / particle.lifetime).clamp(0.0, 1.0);
    let size = (particle.size + (particle.end_size - particle.size) * progress).max(0.5);
    let mut color = particle.color;
    for channel in 0..3 {
        color[channel] += (particle.end_color[channel] - particle.color[channel]) * progress;
    }
    color[3] = (particle.color[3] + (particle.end_color[3] - particle.color[3]) * progress)
        * (1.0 - progress);
    Some((
        ndc.z,
        UiQuad {
            rect: [
                (ndc.x * 0.5 + 0.5) * viewport.x - size * 0.5,
                (0.5 - ndc.y * 0.5) * viewport.y - size * 0.5,
                size,
                size,
            ],
            color,
            rotation: particle.rotation,
        },
    ))
}

/// Projects live particles into the far-to-near painter order used by the
/// native and editor billboard overlays.
///
/// The quads use the same logical-pixel space as the browser HUD and
/// [`voxy_render::upload_ui_quads`]. An empty slice returns an empty vector so
/// the caller can skip uploading an overlay batch entirely.
pub(crate) fn billboards(
    particles: &[Particle3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Vec<UiQuad> {
    let mut keyed = Vec::with_capacity(particles.len());
    for particle in particles {
        if let Some(billboard) = billboard(particle, view_projection, viewport) {
            keyed.push(billboard);
        }
    }
    keyed.sort_by(|left, right| right.0.total_cmp(&left.0));
    keyed.into_iter().map(|(_, quad)| quad).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use voxy_gameplay::{ParticleEmitter3D, ParticleSystem};
    use voxy_render::{SceneCamera, SceneProjection};
    use voxy_scene::{SceneGraph, Transform};

    fn particle(position: [f32; 3], age: f32) -> Particle3D {
        Particle3D {
            position,
            velocity: [0.0; 3],
            age,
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

    fn perspective_camera() -> SceneCamera {
        SceneCamera {
            eye: Vec3::new(0.0, 0.0, 5.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            projection: SceneProjection::Perspective {
                vertical_fov: std::f32::consts::FRAC_PI_3,
                aspect: 2.0,
                near: 0.1,
                far: 100.0,
            },
        }
    }

    #[test]
    fn billboards_project_fade_and_sort_far_to_near() {
        let quads = billboards(
            &[
                particle([0.0, 0.0, 0.2], 0.5),
                particle([2.0, 0.0, 0.5], 0.0),
                particle([0.0, 0.0, 0.8], 0.0),
            ],
            Mat4::IDENTITY,
            Vec2::new(100.0, 100.0),
        );
        assert_eq!(quads.len(), 2);
        assert_eq!(quads[0].rect, [45.0, 45.0, 10.0, 10.0]);
        assert_eq!(quads[0].color[3], 1.0);
        assert_eq!(quads[1].rect, [45.0, 45.0, 10.0, 10.0]);
        assert!((quads[1].color[3] - 0.5).abs() < 1e-6);
        assert_eq!(quads[0].rotation, 0.0);
    }

    #[test]
    fn billboards_interpolate_size_and_color_and_clamp_minimum_size() {
        let mut fading = particle([0.0, 0.0, 0.5], 0.5);
        fading.color = [1.0, 0.0, 0.0, 1.0];
        fading.end_color = [0.0, 0.0, 1.0, 1.0];
        fading.end_size = 20.0;
        let quads = billboards(&[fading], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(quads.len(), 1);
        assert_eq!(quads[0].rect, [42.5, 42.5, 15.0, 15.0]);
        assert!((quads[0].color[0] - 0.5).abs() < 1e-6);
        assert!((quads[0].color[2] - 0.5).abs() < 1e-6);
        assert!((quads[0].color[3] - 0.5).abs() < 1e-6);

        let mut tiny = particle([0.0, 0.0, 0.5], 0.0);
        tiny.size = 0.1;
        tiny.end_size = 0.1;
        let quads = billboards(&[tiny], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(quads.len(), 1);
        assert_eq!(quads[0].rect, [49.75, 49.75, 0.5, 0.5]);
    }

    #[test]
    fn billboards_preserve_billboard_rotation() {
        let mut rotated = particle([0.0, 0.0, 0.5], 0.0);
        rotated.rotation = 1.25;
        rotated.angular_velocity = 2.5;
        let quads = billboards(&[rotated], Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(quads.len(), 1);
        assert_eq!(quads[0].rect, [45.0, 45.0, 10.0, 10.0]);
        assert_eq!(quads[0].rotation, 1.25);
    }

    #[test]
    fn cameras_project_center_and_cull_behind_near_far_and_sides() {
        let camera = perspective_camera();
        let vp = camera.view_projection().unwrap();
        let viewport = Vec2::new(200.0, 100.0);
        let center = billboards(&[particle([0.0, 0.0, 0.0], 0.0)], vp, viewport);
        assert_eq!(center.len(), 1);
        assert_eq!(center[0].rect, [95.0, 45.0, 10.0, 10.0]);

        let right = billboards(&[particle([2.0, 0.0, 0.0], 0.0)], vp, viewport);
        assert_eq!(right.len(), 1);
        assert!(right[0].rect[0] > 100.0, "world +x moves right on screen");

        let culled = [
            particle([0.0, 0.0, 10.0], 0.0),   // behind the camera
            particle([0.0, 0.0, 4.95], 0.0),   // in front of the near plane
            particle([0.0, 0.0, -200.0], 0.0), // beyond the far plane
            particle([100.0, 0.0, 0.0], 0.0),  // far outside the frustum
        ];
        assert!(billboards(&culled, vp, viewport).is_empty());
        assert!(billboards(&[particle([0.0, 0.0, 5.0], 0.0)], vp, viewport).is_empty());
    }

    #[test]
    fn empty_particle_slice_projects_no_quads() {
        assert!(billboards(&[], Mat4::IDENTITY, Vec2::new(100.0, 100.0)).is_empty());
    }

    #[test]
    fn scene_emitter_builds_steps_and_projects_until_particles_expire() {
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                ParticleEmitter3D {
                    initial_burst: 2,
                    lifetime: 1.0,
                    gravity: 0.0,
                    size: 2.0,
                    ..ParticleEmitter3D::default()
                },
            )
            .unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        assert_eq!(system.emitter_count(), 1);
        assert_eq!(system.len(), 2, "initial burst is live after build");
        system.step(&scene, 1.0 / 60.0).unwrap();
        assert_eq!(system.len(), 2);
        let quads = billboards(system.particles(), Mat4::IDENTITY, Vec2::new(100.0, 100.0));
        assert_eq!(quads.len(), 2);
        assert_genuine_quads(&quads);

        // Advancing past the authored lifetime expires every particle and the
        // next overlay build produces nothing for the caller to upload.
        for _ in 0..60 {
            system.step(&scene, 1.0 / 60.0).unwrap();
        }
        assert!(system.is_empty());
        assert!(billboards(system.particles(), Mat4::IDENTITY, Vec2::new(100.0, 100.0)).is_empty());
    }

    fn assert_genuine_quads(quads: &[UiQuad]) {
        for quad in quads {
            assert!(quad.rect[2] >= 0.5 && quad.rect[3] >= 0.5);
            assert!(quad.rect[0].is_finite() && quad.rect[1].is_finite());
            assert!(quad.color.iter().all(|channel| channel.is_finite()));
        }
    }

    #[test]
    fn scenes_without_emitters_build_empty_systems_and_no_overlay() {
        let scene = SceneGraph::new(1);
        let system = ParticleSystem::build(&scene, 8).unwrap();
        assert_eq!(system.emitter_count(), 0);
        assert!(system.is_empty());
        assert!(billboards(system.particles(), Mat4::IDENTITY, Vec2::new(100.0, 100.0)).is_empty());
    }

    #[test]
    fn rebuild_after_reload_matches_a_fresh_scene_build() {
        // The browser has no checkpoint/portable particle state: opening a
        // scene (including a reload) constructs a fresh `Dynamics` and a fresh
        // `ParticleSystem`, matching the native checkpoint restore. Rebuilding
        // from the authored graph therefore restarts deterministically from the
        // same initial burst instead of carrying old live particles over.
        let mut scene = SceneGraph::new(2);
        let owner = scene.spawn(None, Transform::default()).unwrap();
        scene
            .insert_component(
                owner,
                ParticleEmitter3D {
                    initial_burst: 1,
                    lifetime: 1.0,
                    speed: 2.0,
                    ..ParticleEmitter3D::default()
                },
            )
            .unwrap();
        let mut advanced = ParticleSystem::build(&scene, 8).unwrap();
        advanced.step(&scene, 0.5).unwrap();
        assert_eq!(advanced.len(), 1);

        let rebuilt = ParticleSystem::build(&scene, 8).unwrap();
        let fresh = ParticleSystem::build(&scene, 8).unwrap();
        assert_eq!(rebuilt.particles(), fresh.particles());
        assert_ne!(rebuilt.particles(), advanced.particles());
        assert_eq!(rebuilt.len(), 1, "authored initial burst is restored");
    }
}
