//! Screen-space particle overlay geometry for the editor viewport.
use crate::*;
use glam::{Mat4, Vec2, Vec4};
use std::collections::BTreeSet;
use voxy_gameplay::{ParticleSystem, ParticleTrailStrip3D};
use voxy_render::{SceneMesh, Sprite, SpriteBatch};

/// One depth-keyed logical-pixel quad: `(ndc_z, [x, y, width, height], rgba, rotation)`.
type KeyedQuad = (f32, [f32; 4], [f32; 4], f32);

/// Projects a world-space point to logical screen pixels (top-left origin) plus
/// its clip depth. Points behind the camera or outside the clip volume are culled.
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

/// Projects one particle billboard to its depth-keyed logical-pixel quad.
///
/// This is the shared geometry path of the legacy untextured [`build_mesh`]
/// and the textured [`build_textured_batches`] so both paint identical billboard
/// rectangles, interpolation and rotation.
fn particle_quad(
    particle: &voxy_gameplay::Particle3D,
    view_projection: Mat4,
    viewport: Vec2,
) -> Option<KeyedQuad> {
    let (screen, depth) = project_point(particle.position, view_projection, viewport)?;
    let progress = (particle.age / particle.lifetime).clamp(0.0, 1.0);
    let size = (particle.size + (particle.end_size - particle.size) * progress).max(0.5);
    let mut color = particle.color;
    for channel in 0..3 {
        color[channel] += (particle.end_color[channel] - particle.color[channel]) * progress;
    }
    color[3] = (particle.color[3] + (particle.end_color[3] - particle.color[3]) * progress)
        * (1.0 - progress);
    Some((
        depth,
        [screen.x - size * 0.5, screen.y - size * 0.5, size, size],
        color,
        particle.rotation,
    ))
}

/// Converts exposed trail strips into depth-sorted oriented screen quads.
///
/// Each pair of consecutive vertices becomes one tapered ribbon segment: its
/// rectangle is rotated about its centre so the width axis spans the average of
/// the two vertex widths and its colour is the average of the two vertex
/// colours. Segments with an off-screen or behind-camera endpoint are culled.
fn trail_quads(
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Vec<KeyedQuad> {
    let mut quads = Vec::new();
    for strip in trails {
        if strip.points.len() < 2 {
            continue;
        }
        let projected: Vec<Option<(Vec2, f32)>> = strip
            .points
            .iter()
            .map(|point| project_point(point.position, view_projection, viewport))
            .collect();
        for (index, pair) in strip.points.windows(2).enumerate() {
            let (Some(tail), Some(head)) = (projected[index], projected[index + 1]) else {
                continue;
            };
            let delta = head.0 - tail.0;
            let length = delta.length();
            if !length.is_finite() || length <= 1.0e-4 {
                continue;
            }
            let width = (pair[0].width + pair[1].width) * 0.5;
            if !width.is_finite() || width <= 0.0 {
                continue;
            }
            let center = (tail.0 + head.0) * 0.5;
            let mut color = [0.0; 4];
            for (channel, value) in color.iter_mut().enumerate() {
                *value = (pair[0].color[channel] + pair[1].color[channel]) * 0.5;
            }
            quads.push((
                (tail.1 + head.1) * 0.5,
                [
                    center.x - length * 0.5,
                    center.y - width * 0.5,
                    length,
                    width,
                ],
                color,
                // Sprite rotation is counter-clockwise with clip-space y up, so a
                // screen-space (y down) delta needs its vertical sign flipped.
                (-delta.y).atan2(delta.x),
            ));
        }
    }
    quads.sort_by(|left, right| right.0.total_cmp(&left.0));
    quads
}

pub(crate) fn build_mesh(
    particles: &[voxy_gameplay::Particle3D],
    trails: &[ParticleTrailStrip3D],
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Option<SceneMesh>, EditorError> {
    let mut keyed = Vec::with_capacity(particles.len());
    for particle in particles {
        if let Some(quad) = particle_quad(particle, view_projection, viewport) {
            keyed.push(quad);
        }
    }
    let trail_keyed = trail_quads(trails, view_projection, viewport);
    if keyed.is_empty() && trail_keyed.is_empty() {
        return Ok(None);
    }
    keyed.sort_by(|left, right| right.0.total_cmp(&left.0));
    let mut batch = SpriteBatch::new(keyed.len() + trail_keyed.len());
    // Trails are drawn behind every sprite (painter order), depth-sorted among
    // themselves. With no trail strips this loop is empty and the legacy sprite
    // mesh is produced bit-for-bit as before.
    for (_, rect, color, rotation) in trail_keyed {
        let mut sprite = Sprite::from_logical_rect(
            Vec2::new(rect[0], rect[1]),
            Vec2::new(rect[2], rect[3]),
            viewport,
            color,
        )?;
        sprite.rotation = rotation;
        batch.push(sprite)?;
    }
    for (_, rect, color, rotation) in keyed {
        let mut sprite = Sprite::from_logical_rect(
            Vec2::new(rect[0], rect[1]),
            Vec2::new(rect[2], rect[3]),
            viewport,
            color,
        )?;
        // Sprites rotate around their center. Zero keeps the legacy quad
        // bit-for-bit because `from_logical_rect` produces the same geometry.
        sprite.rotation = rotation;
        batch.push(sprite)?;
    }
    Ok(Some(batch.mesh()?))
}

/// One depth-sorted, texture-coalesced particle billboard batch for the editor
/// overlay.
///
/// `texture` is the logical asset key returned by `ParticleSystem`; `None`
/// batches cover billboards of untextured emitters that share the same depth
/// sort and must draw through the editor's white fallback texture. Geometry is
/// in the same logical-pixel, top-left-origin overlay space as [`build_mesh`]
/// and carries the per-quad UV atlas rectangle, billboard rotation and tint.
///
/// The editor viewport does not yet hold a particle texture cache, so this is
/// the tested pure-geometry half of editor support: wiring it into
/// `app/viewport.rs` needs a texture cache refreshed from
/// [`particle_texture_keys`] plus one textured `SceneDraw` per returned batch.
#[allow(dead_code)] // viewport draw-list wiring is the remaining integration step
pub(crate) struct ParticleSpriteBatch {
    #[allow(dead_code)]
    pub(crate) texture: Option<String>,
    #[allow(dead_code)]
    pub(crate) mesh: SceneMesh,
}

struct TexturedBillboard {
    depth: f32,
    texture: Option<String>,
    uv: [f32; 4],
    rect: [f32; 4],
    color: [f32; 4],
    rotation: f32,
}

/// Builds depth-sorted, texture-coalesced textured particle batches for the
/// editor viewport (the editor twin of the native player's batch builder).
///
/// Returns an empty list when no live particle is textured, so callers keep
/// the legacy untextured [`build_mesh`] path unchanged. Otherwise every
/// visible billboard — including untextured ones mixed into the same depth
/// order, as `texture: None` with full `[0, 0, 1, 1]` UVs — is emitted far to
/// near and split into contiguous runs sharing one texture key. Each quad
/// carries its `ParticleSystem::sprite_frame` UV rectangle, billboard rotation
/// and interpolated tint. Trails are not included here: the legacy path stays
/// their source, and the viewport should paint trail geometry before these
/// batches.
#[allow(dead_code)] // viewport draw-list wiring is the remaining integration step
pub(crate) fn build_textured_batches(
    system: &ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Vec<ParticleSpriteBatch>, EditorError> {
    if !system.has_textured_particles() {
        return Ok(Vec::new());
    }
    let mut keyed = Vec::with_capacity(system.particles().len());
    for (index, particle) in system.particles().iter().enumerate() {
        let Some((depth, rect, color, rotation)) =
            particle_quad(particle, view_projection, viewport)
        else {
            continue;
        };
        let (texture, uv) = match system.sprite_frame(index) {
            Some(uv) => (system.particle_texture(index).map(str::to_owned), uv),
            None => (None, [0.0, 0.0, 1.0, 1.0]),
        };
        keyed.push(TexturedBillboard {
            depth,
            texture,
            uv,
            rect,
            color,
            rotation,
        });
    }
    keyed.sort_by(|left, right| right.depth.total_cmp(&left.depth));
    let mut batches = Vec::new();
    let mut start = 0;
    while start < keyed.len() {
        let mut end = start + 1;
        while end < keyed.len() && keyed[end].texture == keyed[start].texture {
            end += 1;
        }
        let mut batch = SpriteBatch::new(end - start);
        for item in &keyed[start..end] {
            let mut sprite = Sprite::from_logical_rect(
                Vec2::new(item.rect[0], item.rect[1]),
                Vec2::new(item.rect[2], item.rect[3]),
                viewport,
                item.color,
            )?;
            sprite.rotation = item.rotation;
            sprite.uv_min = Vec2::new(item.uv[0], item.uv[1]);
            sprite.uv_max = Vec2::new(item.uv[2], item.uv[3]);
            batch.push(sprite)?;
        }
        batches.push(ParticleSpriteBatch {
            texture: keyed[start].texture.clone(),
            mesh: batch.mesh()?,
        });
        start = end;
    }
    Ok(batches)
}

/// Texture keys the editor should load for the live particle system: active
/// emitters plus retired emitters that still own particles, before the first
/// texture is drawn.
#[allow(dead_code)] // viewport texture-cache wiring is the remaining integration step
pub(crate) fn particle_texture_keys(system: &ParticleSystem) -> BTreeSet<String> {
    system
        .particle_texture_keys()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::ParticleTrailVertex3D;

    fn particle() -> voxy_gameplay::Particle3D {
        voxy_gameplay::Particle3D {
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

    fn vertex(position: [f32; 3], color: [f32; 4], width: f32) -> ParticleTrailVertex3D {
        ParticleTrailVertex3D {
            position,
            color,
            width,
        }
    }

    fn logical(vertex: &voxy_render::SceneVertex, viewport: Vec2) -> Vec2 {
        Vec2::new(
            (vertex.position[0] * 0.5 + 0.5) * viewport.x,
            (0.5 - vertex.position[1] * 0.5) * viewport.y,
        )
    }

    #[test]
    fn particle_mesh_projects_screen_quads() {
        let particle = particle();
        let mesh = build_mesh(&[particle], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        assert_eq!(mesh.indices().len(), 6);
        let offscreen = voxy_gameplay::Particle3D {
            position: [2.0, 0.0, 0.5],
            ..particle
        };
        assert!(
            build_mesh(&[offscreen], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn particle_mesh_rotates_billboards_around_their_center() {
        let particle = voxy_gameplay::Particle3D {
            rotation: std::f32::consts::FRAC_PI_2,
            ..particle()
        };
        let mesh = build_mesh(&[particle], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        let first = mesh.vertices()[0].position;
        assert!((first[0] - 0.1).abs() < 1e-6);
        assert!((first[1] + 0.1).abs() < 1e-6);
        let center: Vec2 = mesh.vertices().iter().fold(Vec2::ZERO, |sum, vertex| {
            sum + Vec2::new(vertex.position[0], vertex.position[1])
        }) / 4.0;
        assert!(center.length() < 1e-6);
        let unrotated = voxy_gameplay::Particle3D {
            rotation: 0.0,
            ..particle
        };
        let legacy = build_mesh(&[unrotated], &[], Mat4::IDENTITY, Vec2::new(100.0, 100.0))
            .unwrap()
            .unwrap();
        assert!((legacy.vertices()[0].position[0] + 0.1).abs() < 1e-6);
        assert!((legacy.vertices()[0].position[1] + 0.1).abs() < 1e-6);
    }

    #[test]
    fn particle_trails_project_tapered_quads_behind_sprites() {
        let viewport = Vec2::new(100.0, 100.0);
        let strip = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.5, 0.0, 0.5], [1.0, 0.0, 0.0, 0.0], 0.0),
                vertex([0.5, 0.0, 0.5], [0.0, 0.0, 1.0, 1.0], 4.0),
            ],
        };
        let particle = voxy_gameplay::Particle3D {
            size: 2.0,
            end_size: 2.0,
            ..particle()
        };
        let mesh = build_mesh(&[particle], &[strip], Mat4::IDENTITY, viewport)
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 8, "trail quad plus sprite quad");
        assert_eq!(mesh.indices().len(), 12);
        assert!(
            mesh.indices()[..6].iter().all(|index| *index < 4),
            "trail quad is drawn before the sprite"
        );
        // The trail spans x -0.5..0.5 with a mean width of 2 logical pixels and
        // the average of the two endpoint colors.
        for vertex in &mesh.vertices()[..4] {
            let point = logical(vertex, viewport);
            assert!((point.x - 50.0).abs() <= 25.0 + 1e-3);
            assert!((point.y - 50.0).abs() <= 1.0 + 1e-3);
            assert_eq!(vertex.color, [0.5, 0.0, 0.5, 0.5]);
        }
        let center: Vec2 = mesh.vertices()[..4]
            .iter()
            .fold(Vec2::ZERO, |sum, vertex| sum + logical(vertex, viewport))
            / 4.0;
        assert!(center.distance(Vec2::new(50.0, 50.0)) < 1e-4);
        // The sprite still covers its own 2x2 logical-pixel quad on top.
        for vertex in &mesh.vertices()[4..] {
            assert!((logical(vertex, viewport) - center).length() <= 2.0);
        }
    }

    #[test]
    fn particle_trail_quads_follow_diagonal_direction_and_cull_offscreen() {
        let viewport = Vec2::new(100.0, 100.0);
        // Screen points: tail (40, 50) -> head (50, 40), i.e. up-and-right.
        let strip = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.2, 0.0, 0.5], [1.0; 4], 2.0),
                vertex([0.0, 0.2, 0.5], [1.0; 4], 2.0),
            ],
        };
        let mesh = build_mesh(&[], std::slice::from_ref(&strip), Mat4::IDENTITY, viewport)
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 4);
        let center: Vec2 = mesh
            .vertices()
            .iter()
            .fold(Vec2::ZERO, |sum, vertex| sum + logical(vertex, viewport))
            / 4.0;
        assert!(center.distance(Vec2::new(45.0, 45.0)) < 1e-3);
        let direction = Vec2::new(1.0, -1.0).normalize();
        let farthest = mesh
            .vertices()
            .iter()
            .map(|vertex| (logical(vertex, viewport) - center).dot(direction))
            .fold(0.0_f32, f32::max);
        // Half the diagonal span; the rotated width axis is perpendicular.
        let expected = (200.0_f32).sqrt() * 0.5;
        assert!((farthest - expected).abs() < 1e-2);

        let offscreen = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([2.0, 0.0, 0.5], [1.0; 4], 2.0),
                vertex([3.0, 0.0, 0.5], [1.0; 4], 2.0),
            ],
        };
        assert!(
            build_mesh(&[], &[offscreen], Mat4::IDENTITY, viewport)
                .unwrap()
                .is_none()
        );
        let behind = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([0.0, 0.0, -1.0], [1.0; 4], 2.0),
                vertex([0.0, 0.0, -2.0], [1.0; 4], 2.0),
            ],
        };
        assert!(
            build_mesh(&[], &[behind], Mat4::IDENTITY, viewport)
                .unwrap()
                .is_none()
        );
        // Degenerate zero-width and single-point strips produce no geometry.
        let zero = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                vertex([-0.5, 0.0, 0.5], [1.0; 4], 0.0),
                vertex([0.5, 0.0, 0.5], [1.0; 4], 0.0),
            ],
        };
        let single = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![vertex([0.0, 0.0, 0.5], [1.0; 4], 2.0)],
        };
        assert!(
            build_mesh(&[], &[zero, single], Mat4::IDENTITY, viewport)
                .unwrap()
                .is_none()
        );
    }

    fn textured_system(emitters: &[(f32, &str)]) -> ParticleSystem {
        let mut scene = voxy_scene::SceneGraph::new(8);
        for (z, json) in emitters {
            let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(json).unwrap();
            let owner = scene
                .spawn(
                    None,
                    voxy_scene::Transform {
                        translation: glam::Vec3::new(0.0, 0.0, *z),
                        ..Default::default()
                    },
                )
                .unwrap();
            scene.insert_component(owner, emitter).unwrap();
        }
        ParticleSystem::build(&scene, 64).unwrap()
    }

    fn uv_range(vertices: &[voxy_render::SceneVertex]) -> [f32; 4] {
        let mut range = [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ];
        for vertex in vertices {
            range[0] = range[0].min(vertex.uv[0]);
            range[1] = range[1].min(vertex.uv[1]);
            range[2] = range[2].max(vertex.uv[0]);
            range[3] = range[3].max(vertex.uv[1]);
        }
        range
    }

    const EDITOR_SPARK: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
        "color":[1.0,0.5,0.25,1.0],"size":10.0,"initial_burst":1,
        "texture":"fx/spark","texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4}}"#;
    const EDITOR_SMOKE: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
        "color":[0.25,0.5,1.0,0.8],"size":10.0,"initial_burst":1,"texture":"fx/smoke"}"#;
    const EDITOR_DUST: &str = r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,
        "color":[1.0,1.0,1.0,1.0],"size":10.0,"initial_burst":1}"#;

    #[test]
    fn editor_textured_batches_map_uv_rotation_tint_and_depth_order() {
        let system = textured_system(&[(0.2, EDITOR_SPARK), (0.8, EDITOR_SMOKE)]);
        assert_eq!(system.len(), 2);
        assert!(system.has_textured_particles());
        let batches =
            build_textured_batches(&system, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
        assert_eq!(batches.len(), 2);
        // Far smoke first, near spark second (same painter order as native).
        assert_eq!(batches[0].texture.as_deref(), Some("fx/smoke"));
        assert_eq!(batches[1].texture.as_deref(), Some("fx/spark"));
        assert_eq!(batches[0].mesh.vertices().len(), 4);
        assert_eq!(batches[1].mesh.vertices().len(), 4);
        for (vertex, expected_uv) in
            batches[1]
                .mesh
                .vertices()
                .iter()
                .zip([[0.0, 0.5], [0.5, 0.5], [0.5, 0.0], [0.0, 0.0]])
        {
            for (actual, expected) in vertex.uv.iter().zip(expected_uv) {
                assert!((actual - expected).abs() < 1e-6, "{:?}", vertex.uv);
            }
        }
        for vertex in batches[1].mesh.vertices() {
            assert_eq!(vertex.color, [1.0, 0.5, 0.25, 1.0]);
            assert!((vertex.position[0].abs() - 0.1).abs() < 1e-6);
            assert!((vertex.position[1].abs() - 0.1).abs() < 1e-6);
        }
        assert_eq!(
            uv_range(batches[0].mesh.vertices()),
            [0.0, 0.0, 1.0, 1.0],
            "a textured billboard without a sheet samples the whole texture"
        );

        // Rotated textured billboard: the top-left corner rotates by 1.25 rad.
        let system = textured_system(&[(
            0.5,
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,"size":10.0,
                "initial_burst":1,"rotation_min":1.25,"rotation_max":1.25,
                "texture":"fx/spark"}"#,
        )]);
        let batches =
            build_textured_batches(&system, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
        assert_eq!(batches.len(), 1);
        let first = Vec2::from_array([
            batches[0].mesh.vertices()[0].position[0],
            batches[0].mesh.vertices()[0].position[1],
        ]);
        let expected = Vec2::new(
            -0.1 * 1.25f32.cos() + 0.1 * 1.25f32.sin(),
            -0.1 * 1.25f32.sin() - 0.1 * 1.25f32.cos(),
        );
        assert!(first.distance(expected) < 1e-5, "{first:?} != {expected:?}");
    }

    #[test]
    fn editor_textured_batches_keep_the_legacy_path_and_coalesce_texture_runs() {
        // Untextured systems keep the legacy build_mesh path: no texture
        // batches, bit-for-bit old geometry.
        let plain = textured_system(&[(0.5, EDITOR_DUST)]);
        assert!(!plain.has_textured_particles());
        assert!(
            build_textured_batches(&plain, Mat4::IDENTITY, Vec2::new(100.0, 100.0))
                .unwrap()
                .is_empty()
        );
        let legacy = build_mesh(
            plain.particles(),
            &[],
            Mat4::IDENTITY,
            Vec2::new(100.0, 100.0),
        )
        .unwrap()
        .unwrap();
        assert_eq!(legacy.vertices().len(), 4);

        // Mixed depths: far untextured (None texture, full UV) then near spark.
        let mixed = textured_system(&[(0.2, EDITOR_SPARK), (0.8, EDITOR_DUST)]);
        let batches =
            build_textured_batches(&mixed, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].texture, None);
        assert_eq!(batches[1].texture.as_deref(), Some("fx/spark"));
        assert_eq!(uv_range(batches[0].mesh.vertices()), [0.0, 0.0, 1.0, 1.0]);

        // Two particles on one textured emitter share a run and each carries
        // the sprite frame selected for its own random-start key.
        let shared = textured_system(&[(
            0.5,
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"gravity":0.0,"size":10.0,
                "initial_burst":8,"texture":"fx/spark",
                "texture_sheet":{"tiles_x":2,"tiles_y":2,"frame_count":4,
                                 "random_start":true}}"#,
        )]);
        let batches =
            build_textured_batches(&shared, Mat4::IDENTITY, Vec2::new(100.0, 100.0)).unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].mesh.vertices().len(), 8 * 4);
        let mut distinct_cells = std::collections::BTreeSet::new();
        for index in 0..shared.len() {
            let frame = shared.sprite_frame(index).unwrap();
            let range = uv_range(&batches[0].mesh.vertices()[index * 4..index * 4 + 4]);
            for (actual, expected) in range.into_iter().zip(frame) {
                assert!((actual - expected).abs() < 1e-6);
            }
            distinct_cells.insert([frame[0].to_bits(), frame[1].to_bits()]);
        }
        assert!(distinct_cells.len() > 1);
        assert_eq!(
            particle_texture_keys(&shared)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["fx/spark".to_owned()]
        );
    }

    #[test]
    fn editor_particle_texture_keys_preload_before_the_first_spawn() {
        let emitter: voxy_gameplay::ParticleEmitter3D = serde_json::from_str(
            r#"{"rate":0.0,"lifetime":1.0,"speed":0.0,"texture":"fx/preload"}"#,
        )
        .unwrap();
        let mut scene = voxy_scene::SceneGraph::new(1);
        let owner = scene.spawn(None, voxy_scene::Transform::default()).unwrap();
        scene.insert_component(owner, emitter).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.is_empty());
        assert_eq!(
            particle_texture_keys(&system)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["fx/preload".to_owned()]
        );
    }
}
