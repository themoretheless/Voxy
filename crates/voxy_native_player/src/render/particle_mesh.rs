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
//!   origin), the shared [`voxy_gameplay::particle_render_color`] interpolated
//!   and lifetime-faded particle colour and a UV: a textured mesh particle
//!   (template `uvs` plus an emitter `texture` key) carries its per-vertex
//!   template UV unchanged by the particle transform, while the legacy
//!   untextured path writes `uv = [0, 0]`. All three corners share that
//!   colour: the batch is flat and unlit (no normals or lighting).
//!   `texture_sheet` frames are billboard-only; template UVs take precedence.
//! * Batches: particles are ordered once with the shared
//!   [`voxy_gameplay::ParticleSortItem`] (default far-to-near projected-centre
//!   `ndc.z`, index tie-break; the emitter's `ParticleRenderer3D::sort_mode` /
//!   `sorting_fudge` still choose the painter order) and then split into
//!   contiguous runs sharing the same
//!   [`voxy_gameplay::ParticleSystem::particle_mesh_texture`] key. Each run
//!   carries its logical texture key (`None` on the legacy untextured path);
//!   the host resolves a key through its texture cache and falls back to the
//!   white texture (retaining the template UVs and tint) when it is missing or
//!   undecodable. [`super::ui_cache::particle_quad_batches`] appends all mesh
//!   batches last, after every trail and billboard batch (matching the editor
//!   overlay).
//! * Legacy exactness: no template `uvs` or no emitter `texture` keeps
//!   `uv = [0, 0]` and `texture: None`; a template without `uvs` ignores an
//!   emitter texture. Emitters without a template never reach this module, so
//!   their pre-texture overlay geometry stays bit-for-bit identical.

use glam::{Mat4, Vec2};
use voxy_gameplay::{ParticleSortItem, ParticleSystem};
use voxy_render::{SceneMesh, SceneVertex};

/// Smallest projected triangle area (logical px²) kept in the overlay mesh.
const MIN_SCREEN_TRIANGLE_AREA: f32 = 1.0e-4;

/// One painter-ready mesh-particle batch: its logical texture key plus the
/// depth-sorted projected triangle geometry of one contiguous texture run.
pub(super) struct ParticleMeshBatch {
    pub(super) texture: Option<String>,
    pub(super) mesh: SceneMesh,
}

/// Builds the depth-sorted mesh-particle triangle batches for one viewport.
///
/// Returns an empty list when the system has no mesh-renderer particles or
/// every mesh particle/triangle was culled (behind the camera, outside the
/// clip volume, non-finite or degenerate after projection). Otherwise the
/// sorted mesh particles are split into contiguous same-texture runs: each
/// batch has its texture key (`None` on the legacy untextured path) and the
/// projected triangle mesh of that run. Callers append the returned batches,
/// in order, after their trail/billboard batches.
///
/// # Errors
/// Rejects geometry the renderer's [`SceneMesh`] validation refuses (never
/// expected for validated templates and clip-tested, finite screen vertices).
pub(super) fn particle_mesh_batches(
    system: &ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Vec<ParticleMeshBatch>, String> {
    if !system.has_mesh_particles() {
        return Ok(Vec::new());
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

    // Coalesce the sorted mesh particles into contiguous same-texture runs.
    // Untextured runs keep `texture: None` and the legacy `[0, 0]` UVs.
    let mut batches = Vec::new();
    let mut start = 0;
    while start < keyed.len() {
        let texture = system.particle_mesh_texture(keyed[start].1);
        let mut end = start + 1;
        while end < keyed.len() && system.particle_mesh_texture(keyed[end].1) == texture {
            end += 1;
        }
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for &(_, index) in &keyed[start..end] {
            let Some((mesh, particle)) = system.particle_mesh_for_particle(index) else {
                continue;
            };
            // Template UVs are the final UVs for a textured mesh particle; the
            // legacy untextured path writes `[0, 0]` (texture sheets never
            // apply to mesh particles).
            let uvs = system.particle_mesh_uvs(index);
            let world = mesh.transformed_vertices(particle);
            let projected: Vec<Option<Vec2>> = world
                .iter()
                .map(|point| {
                    voxy_gameplay::project_particle_point(*point, view_projection, viewport)
                        .map(|(screen, _)| screen)
                })
                .collect();
            let color = voxy_gameplay::particle_render_color(particle);
            for &[ia, ib, ic] in mesh.triangles() {
                let (Some(a), Some(b), Some(c)) = (
                    projected[ia as usize],
                    projected[ib as usize],
                    projected[ic as usize],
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
                for (corner, vertex_index) in [(a, ia), (b, ib), (c, ic)] {
                    let uv = match uvs {
                        Some(uvs) => uvs[vertex_index as usize],
                        None => [0.0, 0.0],
                    };
                    vertices.push(SceneVertex {
                        position: [corner.x, corner.y, 0.0],
                        uv,
                        color,
                    });
                }
                indices.extend_from_slice(&[base, base + 1, base + 2]);
            }
        }
        if !vertices.is_empty() {
            batches.push(ParticleMeshBatch {
                texture: texture.map(str::to_owned),
                mesh: SceneMesh::new(vertices, indices).map_err(|error| error.to_string())?,
            });
        }
        start = end;
    }
    Ok(batches)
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

    /// The standard 10 px triangle with non-trivial per-vertex template UVs.
    fn uv_template() -> ParticleMeshRenderer3D {
        ParticleMeshRenderer3D {
            vertices: vec![[0.0, 0.0, 0.0], [0.2, 0.0, 0.0], [0.0, 0.2, 0.0]],
            triangles: vec![[0, 1, 2]],
            uvs: Some(vec![[0.25, 0.5], [0.75, 0.5], [0.25, 0.75]]),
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

    /// Unwraps the single mesh batch emitted for an untextured mesh system.
    fn single_mesh(batches: Vec<ParticleMeshBatch>) -> SceneMesh {
        assert_eq!(batches.len(), 1, "expected one mesh batch");
        batches.into_iter().next().unwrap().mesh
    }

    /// Exact float bits plus indices, so legacy parity is bit-for-bit.
    fn mesh_bits(mesh: &SceneMesh) -> (Vec<[u32; 9]>, Vec<u32>) {
        let vertices = mesh
            .vertices()
            .iter()
            .map(|vertex| {
                [
                    vertex.position[0].to_bits(),
                    vertex.position[1].to_bits(),
                    vertex.position[2].to_bits(),
                    vertex.uv[0].to_bits(),
                    vertex.uv[1].to_bits(),
                    vertex.color[0].to_bits(),
                    vertex.color[1].to_bits(),
                    vertex.color[2].to_bits(),
                    vertex.color[3].to_bits(),
                ]
            })
            .collect();
        (vertices, mesh.indices().to_vec())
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

        let mesh = single_mesh(particle_mesh_batches(&system, Mat4::IDENTITY, VIEWPORT).unwrap());
        assert_eq!(mesh.indices(), &[0, 1, 2]);
        assert_eq!(mesh.vertices().len(), 3);
        // Identity projection: x = ndc.x * 50 + 50, y = 50 - ndc.y * 50.
        let expected = [[50.0, 50.0], [60.0, 50.0], [50.0, 40.0]];
        for (vertex, [x, y]) in mesh.vertices().iter().zip(expected) {
            assert!(close(vertex.position[0], x), "{vertex:?}");
            assert!(close(vertex.position[1], y), "{vertex:?}");
            assert_eq!(vertex.position[2], 0.0);
            // Template UVs without an emitter texture keep the legacy [0, 0].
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

        let mesh = single_mesh(particle_mesh_batches(&system, Mat4::IDENTITY, VIEWPORT).unwrap());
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
            particle_mesh_batches(&behind_system, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_empty()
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
        let mesh = single_mesh(particle_mesh_batches(&system, Mat4::IDENTITY, VIEWPORT).unwrap());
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
            particle_mesh_batches(&clipped_system, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_empty()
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
            particle_mesh_batches(&edge_system, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_empty()
        );

        // A view-projection that pushes the particle out of the depth range
        // also culls it.
        let mut shifted_scene = SceneGraph::new(4);
        let shifted = add_emitter(&mut shifted_scene, [0.0, 0.0, 0.5], emitter(1.0, 0.0));
        shifted_scene.insert_component(shifted, template()).unwrap();
        let shifted_system = ParticleSystem::build(&shifted_scene, 8).unwrap();
        let shifted_vp = Mat4::from_translation(glam::Vec3::new(0.0, 0.0, -2.0));
        assert!(
            particle_mesh_batches(&shifted_system, shifted_vp, VIEWPORT)
                .unwrap()
                .is_empty()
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

        let mesh = single_mesh(particle_mesh_batches(&system, Mat4::IDENTITY, VIEWPORT).unwrap());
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
        let tied_mesh =
            single_mesh(particle_mesh_batches(&tied, Mat4::IDENTITY, VIEWPORT).unwrap());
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
        let mesh = single_mesh(particle_mesh_batches(system, Mat4::IDENTITY, VIEWPORT).unwrap());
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
            particle_mesh_batches(&plain, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_empty()
        );

        // An emitter with a mesh template but no live particle draws nothing.
        let empty = ParticleSystem::build(&SceneGraph::new(1), 8).unwrap();
        assert!(
            particle_mesh_batches(&empty, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn native_textured_mesh_maps_template_uvs_per_vertex_and_keys_the_batch() {
        let mut scene = SceneGraph::new(4);
        let mut mesh_emitter = emitter(1.0, std::f32::consts::FRAC_PI_2);
        mesh_emitter.texture = Some("fx/mesh".into());
        let owner = add_emitter(&mut scene, [0.0, 0.0, 0.5], mesh_emitter);
        scene.insert_component(owner, uv_template()).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();

        let batches = particle_mesh_batches(&system, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].texture.as_deref(), Some("fx/mesh"));
        let mesh = &batches[0].mesh;
        // The +90° rotation moves the corners, but template UVs stay in
        // vertex order (the particle transform never edits UVs).
        let expected_positions = [[50.0, 50.0], [50.0, 40.0], [40.0, 50.0]];
        let expected_uvs = [[0.25, 0.5], [0.75, 0.5], [0.25, 0.75]];
        for ((vertex, [x, y]), uv) in mesh
            .vertices()
            .iter()
            .zip(expected_positions)
            .zip(expected_uvs)
        {
            assert!(close(vertex.position[0], x), "{vertex:?}");
            assert!(close(vertex.position[1], y), "{vertex:?}");
            assert_eq!(vertex.uv, uv);
            assert_eq!(vertex.color, ParticleEmitter3D::default().color);
        }
        assert_eq!(mesh.indices(), &[0, 1, 2]);
    }

    #[test]
    fn native_textured_mesh_coalesces_contiguous_runs_and_follows_sort_order() {
        // Far -> near order is index 2 (fx/a, x = 0.5), index 1 (fx/b, x = 0),
        // index 0 (fx/a, x = -0.5): the fx/a runs are not adjacent, so three
        // batches are emitted in first-occurrence order.
        let build = |renderers: [Option<&str>; 3]| {
            let mut scene = SceneGraph::new(8);
            for (index, (texture, x, z)) in
                [("fx/a", -0.5, 0.2), ("fx/b", 0.0, 0.5), ("fx/a", 0.5, 0.8)]
                    .into_iter()
                    .enumerate()
            {
                let mut mesh_emitter = emitter(1.0, 0.0);
                mesh_emitter.texture = Some(texture.into());
                let owner = add_emitter(&mut scene, [x, 0.0, z], mesh_emitter);
                scene.insert_component(owner, uv_template()).unwrap();
                if let Some(json) = renderers[index] {
                    let renderer: voxy_gameplay::ParticleRenderer3D =
                        serde_json::from_str(json).unwrap();
                    scene.insert_component(owner, renderer).unwrap();
                }
            }
            ParticleSystem::build(&scene, 8).unwrap()
        };

        let system = build([None, None, None]);
        let batches = particle_mesh_batches(&system, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(
            batches
                .iter()
                .map(|batch| batch.texture.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("fx/a"), Some("fx/b"), Some("fx/a")]
        );
        let first_x = |batch: &ParticleMeshBatch| batch.mesh.vertices()[0].position[0];
        assert!(close(first_x(&batches[0]), 75.0));
        assert!(close(first_x(&batches[1]), 50.0));
        assert!(close(first_x(&batches[2]), 25.0));
        for batch in &batches {
            assert_eq!(batch.mesh.vertices().len(), 3);
            assert_eq!(batch.mesh.indices(), &[0, 1, 2]);
        }

        // Two adjacent same-texture particles coalesce into one run, sorted far
        // to near inside the batch.
        let mut scene = SceneGraph::new(4);
        for (x, z) in [(0.5, 0.8), (-0.5, 0.2)] {
            let mut mesh_emitter = emitter(1.0, 0.0);
            mesh_emitter.texture = Some("fx/shared".into());
            let owner = add_emitter(&mut scene, [x, 0.0, z], mesh_emitter);
            scene.insert_component(owner, uv_template()).unwrap();
        }
        let shared = ParticleSystem::build(&scene, 8).unwrap();
        let batches = particle_mesh_batches(&shared, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].texture.as_deref(), Some("fx/shared"));
        assert_eq!(batches[0].mesh.vertices().len(), 6);
        assert!(close(batches[0].mesh.vertices()[0].position[0], 75.0));
        assert!(close(batches[0].mesh.vertices()[3].position[0], 25.0));

        // The mesh sort is shared with billboards: `sort_mode: none` keeps
        // emission order and therefore reorders the texture runs.
        let sort_case = |renderer: Option<&str>| {
            let mut scene = SceneGraph::new(4);
            for (texture, x, z) in [("fx/near-b", -0.5, 0.2), ("fx/far-a", 0.5, 0.8)] {
                let mut mesh_emitter = emitter(1.0, 0.0);
                mesh_emitter.texture = Some(texture.into());
                let owner = add_emitter(&mut scene, [x, 0.0, z], mesh_emitter);
                scene.insert_component(owner, uv_template()).unwrap();
                if let Some(json) = renderer {
                    let renderer: voxy_gameplay::ParticleRenderer3D =
                        serde_json::from_str(json).unwrap();
                    scene.insert_component(owner, renderer).unwrap();
                }
            }
            ParticleSystem::build(&scene, 8).unwrap()
        };
        let textures = |system: &ParticleSystem| {
            particle_mesh_batches(system, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .into_iter()
                .map(|batch| batch.texture.unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            textures(&sort_case(None)),
            vec!["fx/far-a", "fx/near-b"],
            "default by_distance paints the far emitter first"
        );
        assert_eq!(
            textures(&sort_case(Some(r#"{"sort_mode":"none"}"#))),
            vec!["fx/near-b", "fx/far-a"],
            "sort_mode: none keeps index order for textured mesh runs"
        );
    }

    #[test]
    fn native_textured_mesh_keeps_legacy_uvs_without_uvs_or_texture_and_ignores_sheet() {
        let build = |texture: Option<&str>, uvs: bool, sheet: bool| {
            let mut scene = SceneGraph::new(4);
            let mut mesh_emitter = emitter(1.0, 0.0);
            mesh_emitter.texture = texture.map(str::to_owned);
            if sheet {
                mesh_emitter.texture_sheet = Some(
                    serde_json::from_str(r#"{"tiles_x":2,"tiles_y":2,"frame_count":4}"#).unwrap(),
                );
            }
            let owner = add_emitter(&mut scene, [0.0, 0.0, 0.5], mesh_emitter);
            let authored = if uvs { uv_template() } else { template() };
            scene.insert_component(owner, authored).unwrap();
            ParticleSystem::build(&scene, 8).unwrap()
        };

        let plain = build(None, false, false);
        let plain_batches = particle_mesh_batches(&plain, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(plain_batches.len(), 1);
        assert_eq!(plain_batches[0].texture, None);
        let plain_bits = mesh_bits(&plain_batches[0].mesh);
        assert!(
            plain_batches[0]
                .mesh
                .vertices()
                .iter()
                .all(|vertex| vertex.uv == [0.0, 0.0])
        );

        // Emitter texture without template uvs: texture ignored, legacy exact.
        let texture_only = build(Some("fx/ignored"), false, false);
        let texture_only_batches =
            particle_mesh_batches(&texture_only, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(texture_only_batches.len(), 1);
        assert_eq!(texture_only_batches[0].texture, None);
        assert_eq!(mesh_bits(&texture_only_batches[0].mesh), plain_bits);

        // Template uvs without an emitter texture: still legacy exact.
        let uvs_only = build(None, true, false);
        let uvs_only_batches = particle_mesh_batches(&uvs_only, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(uvs_only_batches.len(), 1);
        assert_eq!(uvs_only_batches[0].texture, None);
        assert_eq!(mesh_bits(&uvs_only_batches[0].mesh), plain_bits);

        // Texture + texture_sheet + template uvs: template UVs are final (no
        // sprite-sheet frame rectangle is applied); the billboard sprite frame
        // is active and differs.
        let sheeted = build(Some("fx/sheet"), true, true);
        assert_ne!(sheeted.sprite_frame(0).unwrap(), [0.0, 0.0, 1.0, 1.0]);
        let sheeted_batches = particle_mesh_batches(&sheeted, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(sheeted_batches.len(), 1);
        assert_eq!(sheeted_batches[0].texture.as_deref(), Some("fx/sheet"));
        for (vertex, uv) in
            sheeted_batches[0]
                .mesh
                .vertices()
                .iter()
                .zip([[0.25, 0.5], [0.75, 0.5], [0.25, 0.75]])
        {
            assert_eq!(vertex.uv, uv, "template UVs take precedence over the sheet");
        }

        // A missing texture key stays on the batch so the host resolves it
        // through the shared white fallback; the template UVs and tint are
        // already written to the vertices and retained.
        let missing = build(Some("fx/missing"), true, false);
        let missing_batches = particle_mesh_batches(&missing, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(missing_batches.len(), 1);
        assert_eq!(missing_batches[0].texture.as_deref(), Some("fx/missing"));
        assert_eq!(missing_batches[0].mesh.vertices()[0].uv, [0.25, 0.5]);
        assert_eq!(
            missing_batches[0].mesh.vertices()[0].color,
            ParticleEmitter3D::default().color
        );
    }
}
