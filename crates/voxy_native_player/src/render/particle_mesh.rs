//! Mesh-particle triangle overlay for the native player.
//!
//! Mirrors the editor viewport's `app/particle_mesh.rs`: emitters carrying
//! `game.particle-mesh-renderer-3d.v1` no longer emit billboards. Every live
//! particle instantiates its owning emitter's template through
//! [`voxy_gameplay::ParticleMesh3D::transformed_vertices`] and each template
//! triangle is projected to flat, unlit, logical-pixel top-left screen
//! geometry, exactly like the editor and browser overlays.
//!
//! * A particle whose projected centre is behind the camera, outside the clip
//!   volume or non-finite has no [`voxy_gameplay::ParticleSortItem`] depth key
//!   and is dropped as a whole.
//! * Clipping is all-or-nothing per triangle: any corner behind the camera,
//!   outside the clip volume or non-finite culls its whole triangle (there is
//!   no polygon clipping). Projected screen area at or below
//!   `MIN_SCREEN_TRIANGLE_AREA` logical px² is skipped too.
//! * Each corner becomes a `SceneVertex` with logical-pixel position (top-left
//!   origin), `uv = [0, 0]` and the shared
//!   [`voxy_gameplay::particle_render_color`] interpolated + lifetime-faded
//!   particle colour. All three corners share that colour: the batch is flat
//!   and unlit (no normals or lighting). Template UVs are validated and
//!   carried by the runtime template but are not sampled in this slice — the
//!   mesh batch is drawn through the host's white fallback texture.
//! * Particles are ordered with the shared [`voxy_gameplay::ParticleSortItem`]
//!   (default far-to-near projected-centre `ndc.z`, index tie-break; the
//!   emitter's `ParticleRenderer3D::sort_mode` / `sorting_fudge` still choose
//!   the painter order). [`super::ui_cache::particle_quad_batches`] appends
//!   this mesh as the last particle batch, after every trail and billboard
//!   batch (matching the editor overlay).
//! * Legacy emitters (no template) never reach this module, so their overlay
//!   geometry stays bit-for-bit identical.

use glam::{Mat4, Vec2};
use voxy_gameplay::{ParticleSortItem, ParticleSystem};
use voxy_render::{SceneMesh, SceneVertex};

/// Smallest projected triangle area (logical px²) kept in the overlay mesh.
const MIN_SCREEN_TRIANGLE_AREA: f32 = 1.0e-4;

/// Builds the depth-sorted mesh-particle triangle batch for one viewport.
///
/// Returns `None` when the system has no mesh-renderer particles, or when
/// every mesh particle/triangle was culled (behind the camera, outside the
/// clip volume, non-finite or degenerate after projection). Callers append the
/// returned mesh after their trail/billboard batches.
///
/// # Errors
/// Rejects geometry the renderer's [`SceneMesh`] validation refuses (never
/// expected for validated templates and clip-tested, finite screen vertices).
pub(super) fn particle_mesh_geometry(
    system: &ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Option<SceneMesh>, String> {
    if !system.has_mesh_particles() {
        return Ok(None);
    }
    // Resolve the per-particle depth key first: the projected particle centre
    // is the sort anchor, and a clipped centre drops the particle as a whole.
    let mut keyed = Vec::with_capacity(system.len());
    for (index, particle) in system.particles().iter().enumerate() {
        if !system.particle_is_mesh(index) {
            continue;
        }
        let Some((_, depth)) =
            voxy_gameplay::project_particle_point(particle.position, view_projection, viewport)
        else {
            continue;
        };
        let renderer = system.particle_renderer(index).unwrap_or_default();
        keyed.push((
            ParticleSortItem::new(index, depth, particle.age, renderer),
            index,
        ));
    }
    voxy_gameplay::sort_particles(&mut keyed, |(sort, _)| *sort);

    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for (_, index) in keyed {
        let Some((mesh, particle)) = system.particle_mesh_for_particle(index) else {
            continue;
        };
        let world = mesh.transformed_vertices(particle);
        let projected: Vec<Option<Vec2>> = world
            .iter()
            .map(|point| {
                voxy_gameplay::project_particle_point(*point, view_projection, viewport)
                    .map(|(screen, _)| screen)
            })
            .collect();
        let color = voxy_gameplay::particle_render_color(particle);
        for &[a, b, c] in mesh.triangles() {
            let (Some(a), Some(b), Some(c)) = (
                projected[a as usize],
                projected[b as usize],
                projected[c as usize],
            ) else {
                continue;
            };
            let twice_area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            let area = twice_area.abs() * 0.5;
            if !area.is_finite() || area <= MIN_SCREEN_TRIANGLE_AREA {
                continue;
            }
            let base = u32::try_from(vertices.len())
                .map_err(|_| "particle mesh vertex count overflow".to_owned())?;
            for corner in [a, b, c] {
                vertices.push(SceneVertex {
                    position: [corner.x, corner.y, 0.0],
                    uv: [0.0, 0.0],
                    color,
                });
            }
            indices.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }
    if vertices.is_empty() {
        return Ok(None);
    }
    SceneMesh::new(vertices, indices)
        .map(Some)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxy_gameplay::{ParticleEmitter3D, ParticleMeshRenderer3D};
    use voxy_scene::{NodeId, SceneGraph, Transform};

    const VIEWPORT: Vec2 = Vec2::new(100.0, 100.0);

    fn template() -> ParticleMeshRenderer3D {
        ParticleMeshRenderer3D {
            vertices: vec![[0.0, 0.0, 0.0], [0.2, 0.0, 0.0], [0.0, 0.2, 0.0]],
            triangles: vec![[0, 1, 2]],
            uvs: None,
        }
    }

    /// A triangle centred on the template origin, so a particle's screen
    /// centre is the mean of its three projected corners.
    fn centered_template() -> ParticleMeshRenderer3D {
        ParticleMeshRenderer3D {
            vertices: vec![[-0.1, -0.1, 0.0], [0.1, -0.1, 0.0], [0.0, 0.1, 0.0]],
            triangles: vec![[0, 1, 2]],
            uvs: None,
        }
    }

    fn emitter(size: f32, rotation: f32) -> ParticleEmitter3D {
        ParticleEmitter3D {
            lifetime: 1.0,
            gravity: 0.0,
            speed: 0.0,
            size,
            initial_burst: 1,
            rotation_min: rotation,
            rotation_max: rotation,
            ..ParticleEmitter3D::default()
        }
    }

    fn add_emitter(
        scene: &mut SceneGraph,
        translation: [f32; 3],
        emitter: ParticleEmitter3D,
    ) -> NodeId {
        let owner = scene
            .spawn(
                None,
                Transform {
                    translation: glam::Vec3::from_array(translation),
                    ..Transform::default()
                },
            )
            .unwrap();
        scene.insert_component(owner, emitter).unwrap();
        owner
    }

    fn close(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() <= 1.0e-4
    }

    fn centers_x(mesh: &SceneMesh) -> Vec<f32> {
        mesh.vertices()
            .chunks_exact(3)
            .map(|triangle| {
                triangle
                    .iter()
                    .map(|vertex| vertex.position[0])
                    .sum::<f32>()
                    / 3.0
            })
            .collect()
    }

    #[test]
    fn native_mesh_geometry_projects_transformed_triangles_to_logical_pixels() {
        let mut scene = SceneGraph::new(4);
        let owner = add_emitter(&mut scene, [0.0, 0.0, 0.5], emitter(1.0, 0.0));
        let mut authored = template();
        authored.uvs = Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
        scene.insert_component(owner, authored).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();

        let mesh = particle_mesh_geometry(&system, Mat4::IDENTITY, VIEWPORT)
            .unwrap()
            .expect("mesh geometry");
        assert_eq!(mesh.indices(), &[0, 1, 2]);
        assert_eq!(mesh.vertices().len(), 3);
        // Identity projection: x = ndc.x * 50 + 50, y = 50 - ndc.y * 50.
        let expected = [[50.0, 50.0], [60.0, 50.0], [50.0, 40.0]];
        for (vertex, [x, y]) in mesh.vertices().iter().zip(expected) {
            assert!(close(vertex.position[0], x), "{vertex:?}");
            assert!(close(vertex.position[1], y), "{vertex:?}");
            assert_eq!(vertex.position[2], 0.0);
            // Template UVs are validated but not sampled in this slice.
            assert_eq!(vertex.uv, [0.0, 0.0]);
            // Flat unlit per-vertex colour: the particle's default tint, no fade.
            assert_eq!(vertex.color, ParticleEmitter3D::default().color);
        }
    }

    #[test]
    fn native_mesh_geometry_applies_rotation_size_and_lifetime_colour() {
        let mut scene = SceneGraph::new(4);
        let mut authored_emitter = emitter(2.0, std::f32::consts::FRAC_PI_2);
        authored_emitter.color = [1.0, 0.0, 0.0, 1.0];
        authored_emitter.color_end = Some([0.0, 0.0, 1.0, 0.0]);
        // The mesh path scales by the live `Particle3D::size` field: the
        // billboard-only `size -> end_size` ramp does not resize the template.
        authored_emitter.size_end = Some(20.0);
        let owner = add_emitter(&mut scene, [0.0, 0.0, 0.5], authored_emitter);
        scene.insert_component(owner, template()).unwrap();
        let mut system = ParticleSystem::build(&scene, 8).unwrap();
        system.step(&scene, 0.5).unwrap();
        assert!((system.particles()[0].age - 0.5).abs() < 1.0e-5);

        let mesh = particle_mesh_geometry(&system, Mat4::IDENTITY, VIEWPORT)
            .unwrap()
            .expect("mesh geometry");
        // size 2 × (0.2, 0) = (0.4, 0); +90° about +Z -> (0, 0.4) -> screen y 30.
        // size 2 × (0, 0.2) = (0, 0.4) -> (-0.4, 0) -> screen x 30.
        let expected = [[50.0, 50.0], [50.0, 30.0], [30.0, 50.0]];
        for (vertex, [x, y]) in mesh.vertices().iter().zip(expected) {
            assert!(close(vertex.position[0], x), "{vertex:?}");
            assert!(close(vertex.position[1], y), "{vertex:?}");
        }
        // `particle_render_color` at progress 0.5: rgb midway to `color_end`
        // and alpha = (1 + (0 - 1) * 0.5) * (1 - 0.5) = 0.25.
        for vertex in mesh.vertices() {
            assert!(close(vertex.color[0], 0.5), "{:?}", vertex.color);
            assert_eq!(vertex.color[1], 0.0);
            assert!(close(vertex.color[2], 0.5), "{:?}", vertex.color);
            assert!(close(vertex.color[3], 0.25), "{:?}", vertex.color);
        }
    }

    #[test]
    fn native_mesh_geometry_culls_behind_camera_clipped_and_degenerate_triangles() {
        // A particle whose centre is behind the camera / outside the clip
        // volume has no depth key and is dropped whole.
        let mut behind_scene = SceneGraph::new(4);
        let behind = add_emitter(&mut behind_scene, [0.0, 0.0, -0.5], emitter(1.0, 0.0));
        behind_scene.insert_component(behind, template()).unwrap();
        let behind_system = ParticleSystem::build(&behind_scene, 8).unwrap();
        assert!(
            particle_mesh_geometry(&behind_system, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_none()
        );

        // A triangle with a vertex outside the clip volume is culled whole;
        // another triangle of the same particle that stays fully inside still
        // renders.
        let mut scene = SceneGraph::new(4);
        let owner = add_emitter(&mut scene, [0.0, 0.0, 0.5], emitter(1.0, 0.0));
        scene
            .insert_component(
                owner,
                ParticleMeshRenderer3D {
                    vertices: vec![
                        [0.0, 0.0, 0.0],
                        [0.2, 0.0, 0.0],
                        [0.0, 0.2, 0.0],
                        [2.0, 0.2, 0.0],
                    ],
                    triangles: vec![[0, 1, 2], [0, 1, 3]],
                    uvs: None,
                },
            )
            .unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();
        let mesh = particle_mesh_geometry(&system, Mat4::IDENTITY, VIEWPORT)
            .unwrap()
            .expect("in-clip triangle");
        assert_eq!(mesh.vertices().len(), 3);
        assert_eq!(mesh.indices(), &[0, 1, 2]);

        // Every triangle outside the clip volume leaves no overlay geometry.
        let mut clipped_scene = SceneGraph::new(4);
        let clipped = add_emitter(&mut clipped_scene, [0.0, 0.0, 0.5], emitter(1.0, 0.0));
        clipped_scene
            .insert_component(
                clipped,
                ParticleMeshRenderer3D {
                    vertices: vec![[1.2, 0.0, 0.0], [1.4, 0.0, 0.0], [1.2, 0.2, 0.0]],
                    triangles: vec![[0, 1, 2]],
                    uvs: None,
                },
            )
            .unwrap();
        let clipped_system = ParticleSystem::build(&clipped_scene, 8).unwrap();
        assert!(
            particle_mesh_geometry(&clipped_system, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_none()
        );

        // A template that is non-degenerate in 3D but collapses to a line on
        // screen is skipped (zero projected area).
        let mut edge_scene = SceneGraph::new(4);
        let edge = add_emitter(&mut edge_scene, [0.0, 0.0, 0.5], emitter(1.0, 0.0));
        edge_scene
            .insert_component(
                edge,
                ParticleMeshRenderer3D {
                    vertices: vec![[0.0, 0.0, 0.0], [0.2, 0.0, 0.0], [0.2, 0.0, 0.2]],
                    triangles: vec![[0, 1, 2]],
                    uvs: None,
                },
            )
            .unwrap();
        let edge_system = ParticleSystem::build(&edge_scene, 8).unwrap();
        assert!(edge_system.has_mesh_particles());
        assert!(
            particle_mesh_geometry(&edge_system, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_none()
        );

        // A view-projection that pushes the particle out of the depth range
        // also culls it.
        let mut shifted_scene = SceneGraph::new(4);
        let shifted = add_emitter(&mut shifted_scene, [0.0, 0.0, 0.5], emitter(1.0, 0.0));
        shifted_scene.insert_component(shifted, template()).unwrap();
        let shifted_system = ParticleSystem::build(&shifted_scene, 8).unwrap();
        let shifted_vp = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, -2.0));
        assert!(
            particle_mesh_geometry(&shifted_system, shifted_vp, VIEWPORT)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn native_mesh_geometry_depth_sorts_by_projected_centre() {
        // Near particle is spawned first (index 0) but the far particle must
        // be painted first (bottom): far is size 3 (30 px wide), near size 1
        // (10 px wide). Both centres project to the same pixel.
        let mut scene = SceneGraph::new(8);
        let near = add_emitter(&mut scene, [0.0, 0.0, 0.3], emitter(1.0, 0.0));
        scene.insert_component(near, template()).unwrap();
        let far = add_emitter(&mut scene, [0.0, 0.0, 0.7], emitter(3.0, 0.0));
        scene.insert_component(far, template()).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.particle_is_mesh(0));
        assert!(system.particle_is_mesh(1));

        let mesh = particle_mesh_geometry(&system, Mat4::IDENTITY, VIEWPORT)
            .unwrap()
            .unwrap();
        assert_eq!(mesh.vertices().len(), 6);
        assert_eq!(mesh.indices(), &[0, 1, 2, 3, 4, 5]);
        let far_width = mesh.vertices()[1].position[0] - mesh.vertices()[0].position[0];
        let near_width = mesh.vertices()[4].position[0] - mesh.vertices()[3].position[0];
        assert!(close(far_width, 30.0), "far first: {far_width}");
        assert!(close(near_width, 10.0), "near second: {near_width}");

        // Equal centre depth keeps the live-particle/index order (ascending
        // index = emission order), still with the shared sort item.
        let mut tied_scene = SceneGraph::new(8);
        let first = add_emitter(&mut tied_scene, [0.0, 0.0, 0.5], emitter(1.0, 0.0));
        tied_scene.insert_component(first, template()).unwrap();
        let second = add_emitter(&mut tied_scene, [0.0, 0.0, 0.5], emitter(2.0, 0.0));
        tied_scene.insert_component(second, template()).unwrap();
        let tied = ParticleSystem::build(&tied_scene, 8).unwrap();
        let tied_mesh = particle_mesh_geometry(&tied, Mat4::IDENTITY, VIEWPORT)
            .unwrap()
            .unwrap();
        let first_width = tied_mesh.vertices()[1].position[0] - tied_mesh.vertices()[0].position[0];
        let second_width =
            tied_mesh.vertices()[4].position[0] - tied_mesh.vertices()[3].position[0];
        assert!(close(first_width, 10.0), "{first_width}");
        assert!(close(second_width, 20.0), "{second_width}");
    }

    /// Two equal-size mesh emitters: index 0 is near (x = -0.5 -> 25 px,
    /// z = 0.2), index 1 is far (x = 0.5 -> 75 px, z = 0.8). The centred
    /// template makes the mean corner x equal the particle's screen centre.
    fn sort_system(renderers: [Option<&str>; 2]) -> ParticleSystem {
        let mut scene = SceneGraph::new(8);
        for (x, z, renderer) in [(-0.5, 0.2, renderers[0]), (0.5, 0.8, renderers[1])] {
            let owner = add_emitter(&mut scene, [x, 0.0, z], emitter(1.0, 0.0));
            scene.insert_component(owner, centered_template()).unwrap();
            if let Some(json) = renderer {
                let renderer: voxy_gameplay::ParticleRenderer3D =
                    serde_json::from_str(json).unwrap();
                scene.insert_component(owner, renderer).unwrap();
            }
        }
        ParticleSystem::build(&scene, 8).unwrap()
    }

    fn sort_centers_x(system: &ParticleSystem) -> Vec<f32> {
        let mesh = particle_mesh_geometry(system, Mat4::IDENTITY, VIEWPORT)
            .unwrap()
            .expect("mesh geometry");
        centers_x(&mesh)
    }

    #[test]
    fn native_mesh_geometry_follows_emitter_sort_mode_fudge_and_mixed_renderers() {
        // Default `by_distance`: far first (bottom), near last.
        assert_eq!(sort_centers_x(&sort_system([None, None])), vec![75.0, 25.0]);

        // A positive sorting fudge pushes the near emitter behind the far one.
        assert_eq!(
            sort_centers_x(&sort_system([Some(r#"{"sorting_fudge":1.0}"#), None])),
            vec![25.0, 75.0]
        );

        // `sort_mode: none` keeps live-particle/index order regardless of depth.
        assert_eq!(
            sort_centers_x(&sort_system([
                Some(r#"{"sort_mode":"none"}"#),
                Some(r#"{"sort_mode":"none"}"#),
            ])),
            vec![25.0, 75.0]
        );

        // Mixed renderers sort globally by mode group: the by_distance emitter
        // paints first even though it is nearer.
        assert_eq!(
            sort_centers_x(&sort_system([None, Some(r#"{"sort_mode":"none"}"#)])),
            vec![25.0, 75.0]
        );
    }

    #[test]
    fn native_mesh_geometry_is_none_without_mesh_particles() {
        let mut scene = SceneGraph::new(4);
        add_emitter(&mut scene, [0.0, 0.0, 0.5], emitter(1.0, 0.0));
        let plain = ParticleSystem::build(&scene, 8).unwrap();
        assert!(!plain.has_mesh_particles());
        assert!(
            particle_mesh_geometry(&plain, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_none()
        );

        // An emitter with a mesh template but no live particle draws nothing.
        let empty = ParticleSystem::build(&SceneGraph::new(1), 8).unwrap();
        assert!(
            particle_mesh_geometry(&empty, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_none()
        );
    }
}
