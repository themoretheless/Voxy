//! Mesh-particle overlay geometry for the editor viewport.
//!
//! Emitters carrying a `game.particle-mesh-renderer-3d.v1` component no longer
//! produce billboards. Instead this module builds flat, unlit screen-space
//! triangles from each live particle's template: the template vertices are
//! instantiated with [`voxy_gameplay::ParticleMesh3D::transformed_vertices`]
//! (template units × `particle.size`, counter-clockwise rotation around world
//! `+Z`, translation to `particle.position`) and projected through the same
//! [`voxy_gameplay::project_particle_point`] clip test the shared billboard
//! geometry uses.
//!
//! * Clipping is all-or-nothing per triangle: a vertex behind the camera, a
//!   non-finite coordinate or a vertex outside the clip volume culls its whole
//!   triangle (there is no polygon clipping). A particle whose projected
//!   centre is clipped has no depth key and is dropped as a whole. Triangles
//!   whose projected area is at most [`MIN_SCREEN_TRIANGLE_AREA`] logical px²
//!   are skipped too (for example a template viewed exactly edge-on).
//! * Each corner becomes a [`SceneVertex`] with screen-space logical-pixel
//!   position (top-left origin), the particle's interpolated + lifetime-faded
//!   colour from [`voxy_gameplay::particle_render_color`] and a UV: a textured
//!   mesh particle (template `uvs` plus an emitter `texture` key) carries its
//!   per-vertex template UV unchanged by the particle transform, while the
//!   legacy untextured path writes `uv = [0, 0]`. All three corners share the
//!   colour and the overlay is flat and unlit (no normals or lighting).
//!   `texture_sheet` frames are billboard-only: template UVs take precedence.
//! * Batches: mesh particles are sorted once with
//!   [`voxy_gameplay::ParticleSortItem`] (default `by_distance`: descending
//!   projected-centre `ndc.z`, far to near, ties by live index; a same-owner
//!   `ParticleRenderer3D::sort_mode` / `sorting_fudge` still selects the
//!   order) and then split into contiguous runs sharing the same texture key
//!   ([`voxy_gameplay::ParticleSystem::particle_mesh_texture`]); untextured
//!   runs carry `texture: None`. The viewport resolves each `Some(key)`
//!   through its texture cache and falls back to the white texture (retaining
//!   the template UVs and tint) when the key is missing or undecodable.
//!   [`super::particles::build_overlay_batches`] appends all mesh batches
//!   last, after every trail and billboard batch, so mesh particles paint on
//!   top of the sprite overlay.
//! * Legacy exactness: no template `uvs` or no emitter `texture` keeps
//!   `uv = [0, 0]` and `texture: None` for the particle; a template without
//!   `uvs` ignores an emitter texture. Emitters without a template never reach
//!   this module, so the pre-texture output stays bit-for-bit identical.

use crate::EditorError;
use glam::{Mat4, Vec2};
use voxy_gameplay::{ParticleSortItem, ParticleSystem};
use voxy_render::{SceneMesh, SceneVertex};

use super::particles::ParticleSpriteBatch;

/// Smallest projected triangle area (logical px²) kept in the overlay mesh.
const MIN_SCREEN_TRIANGLE_AREA: f32 = 1.0e-4;

/// Builds the depth-sorted mesh-particle triangle batches for one viewport.
///
/// Returns an empty list when the system has no mesh-renderer particles or
/// every mesh particle/triangle was culled (behind the camera, outside the
/// clip volume, non-finite or degenerate after projection). Otherwise the
/// sorted mesh particles are split into contiguous same-texture runs: each
/// batch has its texture key (`None` on the legacy untextured path) and the
/// projected triangle `SceneMesh` of that run. Callers append the returned
/// batches, in order, after their trail/billboard batches.
///
/// # Errors
/// Rejects geometry the renderer's [`SceneMesh`] validation refuses (never
/// expected for validated templates and clip-tested, finite screen vertices).
pub(crate) fn build_mesh_particles(
    system: &ParticleSystem,
    view_projection: Mat4,
    viewport: Vec2,
) -> Result<Vec<ParticleSpriteBatch>, EditorError> {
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
                let base = u32::try_from(vertices.len())?;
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
            batches.push(ParticleSpriteBatch {
                texture: texture.map(str::to_owned),
                mesh: SceneMesh::new(vertices, indices)?,
            });
        }
        start = end;
    }
    Ok(batches)
}

#[cfg(test)]
mod tests {
    use super::super::particles::{
        build_mesh_for_system, build_overlay_batches, build_textured_batches, particle_texture_keys,
    };
    use super::*;
    use voxy_gameplay::{
        ParticleEmitter3D, ParticleMeshRenderer3D, ParticleSystem, ParticleTrailStrip3D,
        ParticleTrailVertex3D,
    };
    use voxy_scene::{NodeId, SceneGraph, Transform};

    const VIEWPORT: Vec2 = Vec2::new(100.0, 100.0);

    fn template() -> ParticleMeshRenderer3D {
        ParticleMeshRenderer3D {
            vertices: vec![[0.0, 0.0, 0.0], [0.2, 0.0, 0.0], [0.0, 0.2, 0.0]],
            triangles: vec![[0, 1, 2]],
            uvs: None,
        }
    }

    /// The same triangle with non-trivial per-vertex template UVs.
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

    fn close(actual: f32, expected: f32) -> bool {
        (actual - expected).abs() <= 1.0e-4
    }

    /// Unwraps the single mesh batch emitted for an untextured mesh system.
    fn single_mesh(batches: Vec<ParticleSpriteBatch>) -> SceneMesh {
        assert_eq!(batches.len(), 1, "expected one mesh batch");
        batches.into_iter().next().unwrap().mesh
    }

    #[test]
    fn editor_mesh_geometry_projects_transformed_triangles_to_logical_pixels() {
        let mut scene = SceneGraph::new(4);
        let owner = add_emitter(&mut scene, [0.0, 0.0, 0.5], emitter(1.0, 0.0));
        let mut authored = template();
        authored.uvs = Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
        scene.insert_component(owner, authored).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();

        let mesh = single_mesh(build_mesh_particles(&system, Mat4::IDENTITY, VIEWPORT).unwrap());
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

        let batches = build_overlay_batches(&system, &[], Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(batches.len(), 1);
        assert!(batches[0].texture.is_none());
        assert_eq!(
            mesh_bits(&batches[0].mesh),
            mesh_bits(&mesh),
            "the mesh batch is the only particle overlay geometry"
        );
    }

    #[test]
    fn editor_mesh_geometry_applies_rotation_size_and_lifetime_colour() {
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

        let mesh = single_mesh(build_mesh_particles(&system, Mat4::IDENTITY, VIEWPORT).unwrap());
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
    fn editor_mesh_geometry_culls_behind_camera_clipped_and_degenerate_triangles() {
        // A particle whose centre is behind the camera / outside the clip
        // volume has no depth key and is dropped whole.
        let mut behind_scene = SceneGraph::new(4);
        let behind = add_emitter(&mut behind_scene, [0.0, 0.0, -0.5], emitter(1.0, 0.0));
        behind_scene.insert_component(behind, template()).unwrap();
        let behind_system = ParticleSystem::build(&behind_scene, 8).unwrap();
        assert!(
            build_mesh_particles(&behind_system, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_empty()
        );
        assert!(
            build_overlay_batches(&behind_system, &[], Mat4::IDENTITY, VIEWPORT)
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
        let mesh = single_mesh(build_mesh_particles(&system, Mat4::IDENTITY, VIEWPORT).unwrap());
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
            build_mesh_particles(&clipped_system, Mat4::IDENTITY, VIEWPORT)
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
            build_mesh_particles(&edge_system, Mat4::IDENTITY, VIEWPORT)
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
            build_mesh_particles(&shifted_system, shifted_vp, VIEWPORT)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn editor_mesh_geometry_depth_sorts_by_projected_centre() {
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

        let mesh = single_mesh(build_mesh_particles(&system, Mat4::IDENTITY, VIEWPORT).unwrap());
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
        let tied_mesh = single_mesh(build_mesh_particles(&tied, Mat4::IDENTITY, VIEWPORT).unwrap());
        let first_width = tied_mesh.vertices()[1].position[0] - tied_mesh.vertices()[0].position[0];
        let second_width =
            tied_mesh.vertices()[4].position[0] - tied_mesh.vertices()[3].position[0];
        assert!(close(first_width, 10.0), "{first_width}");
        assert!(close(second_width, 20.0), "{second_width}");
    }

    #[test]
    fn editor_overlay_appends_mesh_batch_after_billboards_and_skips_mesh_billboards() {
        // The legacy single-billboard system (no mesh component) is unchanged:
        // one untextured batch bit-identical to `build_mesh_for_system`.
        let mut legacy_scene = SceneGraph::new(4);
        add_emitter(&mut legacy_scene, [-0.5, 0.0, 0.5], emitter(2.0, 0.0));
        let legacy = ParticleSystem::build(&legacy_scene, 8).unwrap();
        assert!(!legacy.has_mesh_particles());
        assert!(
            build_mesh_particles(&legacy, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_empty()
        );
        let legacy_batches = build_overlay_batches(&legacy, &[], Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(legacy_batches.len(), 1);
        assert!(legacy_batches[0].texture.is_none());
        let legacy_expected = build_mesh_for_system(&legacy, &[], Mat4::IDENTITY, VIEWPORT)
            .unwrap()
            .unwrap();
        assert_eq!(
            mesh_bits(&legacy_batches[0].mesh),
            mesh_bits(&legacy_expected)
        );

        // Mixed system: billboard emitter (index 0) then mesh emitter (index 1).
        let mut scene = SceneGraph::new(8);
        add_emitter(&mut scene, [-0.5, 0.0, 0.5], emitter(2.0, 0.0));
        let mesh_owner = add_emitter(&mut scene, [0.5, 0.0, 0.5], emitter(1.0, 0.0));
        scene.insert_component(mesh_owner, template()).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.has_mesh_particles());
        assert!(!system.particle_is_mesh(0));
        assert!(system.particle_is_mesh(1));

        let batches = build_overlay_batches(&system, &[], Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(batches.len(), 2);
        assert!(batches[0].texture.is_none() && batches[1].texture.is_none());
        // Billboard batch first (6 vertices/indices), mesh triangle batch last.
        assert_eq!(batches[0].mesh.vertices().len(), 4);
        assert_eq!(batches[0].mesh.indices().len(), 6);
        assert_eq!(batches[1].mesh.vertices().len(), 3);
        assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);
        // The billboard batch stays bit-identical to the mesh-free legacy batch.
        assert_eq!(
            mesh_bits(&batches[0].mesh),
            mesh_bits(&legacy_batches[0].mesh)
        );
        // The billboard path skips the mesh particle: one quad only.
        let billboard_only = build_mesh_for_system(&system, &[], Mat4::IDENTITY, VIEWPORT)
            .unwrap()
            .unwrap();
        assert_eq!(billboard_only.vertices().len(), 4);
        assert_eq!(billboard_only.indices().len(), 6);
        assert_eq!(
            mesh_bits(&billboard_only),
            mesh_bits(&batches[0].mesh),
            "the mesh particle contributes no billboard quad"
        );
        // The mesh batch triangles are the particle's projected template.
        let mesh_vertices = batches[1].mesh.vertices();
        assert!(close(mesh_vertices[0].position[0], 75.0));
        assert!(close(mesh_vertices[0].position[1], 50.0));
        assert!(close(mesh_vertices[1].position[0], 85.0));
        assert!(close(mesh_vertices[2].position[1], 40.0));
    }

    #[test]
    fn editor_textured_batches_skip_mesh_particles_and_keep_the_mesh_batch_last() {
        let mut scene = SceneGraph::new(8);
        let mut billboard_emitter = emitter(1.0, 0.0);
        billboard_emitter.texture = Some("fx/billboard".into());
        add_emitter(&mut scene, [-0.5, 0.0, 0.5], billboard_emitter);
        let mut mesh_emitter = emitter(1.0, 0.0);
        mesh_emitter.texture = Some("fx/mesh".into());
        let mesh_owner = add_emitter(&mut scene, [0.5, 0.0, 0.5], mesh_emitter);
        scene.insert_component(mesh_owner, template()).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.has_textured_particles());

        let textured = build_textured_batches(&system, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(textured.len(), 1);
        assert_eq!(textured[0].texture.as_deref(), Some("fx/billboard"));
        assert_eq!(textured[0].mesh.vertices().len(), 4);
        assert_eq!(textured[0].mesh.indices().len(), 6);

        let batches = build_overlay_batches(&system, &[], Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].texture.as_deref(), Some("fx/billboard"));
        assert!(batches[1].texture.is_none());
        assert_eq!(batches[1].mesh.vertices().len(), 3);
        assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);

        // A texture on a mesh-only emitter does not switch the host to the
        // textured billboard path (no billboard is ever produced for it).
        let mut mesh_only_scene = SceneGraph::new(4);
        let mut textured_mesh = emitter(1.0, 0.0);
        textured_mesh.texture = Some("fx/mesh-only".into());
        let owner = add_emitter(&mut mesh_only_scene, [0.0, 0.0, 0.5], textured_mesh);
        mesh_only_scene.insert_component(owner, template()).unwrap();
        let mesh_only = ParticleSystem::build(&mesh_only_scene, 8).unwrap();
        assert!(mesh_only.has_mesh_particles());
        assert!(!mesh_only.has_textured_particles());
        assert!(
            build_textured_batches(&mesh_only, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_empty()
        );
        let mesh_only_batches =
            build_overlay_batches(&mesh_only, &[], Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(mesh_only_batches.len(), 1);
        assert!(mesh_only_batches[0].texture.is_none());
        assert_eq!(mesh_only_batches[0].mesh.vertices().len(), 3);
    }

    #[test]
    fn editor_mesh_batch_paints_after_trail_and_billboard_batches() {
        // One legacy trail ribbon (4-vertex quad) plus the mesh triangle: the
        // trail batch stays first and the mesh batch remains last/topmost.
        let mut scene = SceneGraph::new(4);
        let owner = add_emitter(&mut scene, [0.0, 0.0, 0.5], emitter(1.0, 0.0));
        scene.insert_component(owner, template()).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();
        let trail = ParticleTrailStrip3D {
            particle_index: 0,
            points: vec![
                ParticleTrailVertex3D {
                    position: [-0.5, 0.0, 0.5],
                    color: [1.0, 0.0, 0.0, 1.0],
                    width: 4.0,
                },
                ParticleTrailVertex3D {
                    position: [0.5, 0.0, 0.5],
                    color: [0.0, 0.0, 1.0, 1.0],
                    width: 4.0,
                },
            ],
        };
        let batches = build_overlay_batches(&system, &[trail], Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(batches.len(), 2);
        assert!(batches[0].texture.is_none() && batches[1].texture.is_none());
        assert_eq!(batches[0].mesh.vertices().len(), 4);
        assert_eq!(batches[0].mesh.indices().len(), 6);
        assert_eq!(batches[1].mesh.vertices().len(), 3);
        assert_eq!(batches[1].mesh.indices(), &[0, 1, 2]);
    }

    #[test]
    fn editor_textured_mesh_maps_template_uvs_per_vertex_and_keys_the_batch() {
        let mut scene = SceneGraph::new(4);
        let mut mesh_emitter = emitter(1.0, std::f32::consts::FRAC_PI_2);
        mesh_emitter.texture = Some("fx/mesh".into());
        let owner = add_emitter(&mut scene, [0.0, 0.0, 0.5], mesh_emitter);
        scene.insert_component(owner, uv_template()).unwrap();
        let system = ParticleSystem::build(&scene, 8).unwrap();
        assert!(system.has_mesh_particles());
        assert!(
            !system.has_textured_particles(),
            "a mesh texture is not a billboard path switch"
        );

        let batches = build_mesh_particles(&system, Mat4::IDENTITY, VIEWPORT).unwrap();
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

        // The overlay emits the same keyed batch; the textured billboard
        // builder emits nothing because mesh particles never become quads.
        let overlay = build_overlay_batches(&system, &[], Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(overlay.len(), 1);
        assert_eq!(overlay[0].texture.as_deref(), Some("fx/mesh"));
        assert_eq!(mesh_bits(&overlay[0].mesh), mesh_bits(mesh));
        assert!(
            build_textured_batches(&system, Mat4::IDENTITY, VIEWPORT)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            particle_texture_keys(&system)
                .into_iter()
                .collect::<Vec<_>>(),
            vec!["fx/mesh".to_owned()]
        );
    }

    #[test]
    fn editor_textured_mesh_coalesces_contiguous_runs_and_follows_sort_order() {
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
        let batches = build_mesh_particles(&system, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(
            batches
                .iter()
                .map(|batch| batch.texture.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("fx/a"), Some("fx/b"), Some("fx/a")]
        );
        // First vertex x identifies the particle: x = 0.5 -> 75 px, 0 -> 50 px,
        // -0.5 -> 25 px.
        let first_x = |batch: &ParticleSpriteBatch| batch.mesh.vertices()[0].position[0];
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
        let batches = build_mesh_particles(&shared, Mat4::IDENTITY, VIEWPORT).unwrap();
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
            build_mesh_particles(system, Mat4::IDENTITY, VIEWPORT)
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
    fn editor_textured_mesh_keeps_legacy_uvs_without_uvs_or_texture_and_ignores_sheet() {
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
        let plain_batches = build_mesh_particles(&plain, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(plain_batches.len(), 1);
        assert_eq!(plain_batches[0].texture, None);
        assert!(
            plain_batches[0]
                .mesh
                .vertices()
                .iter()
                .all(|vertex| vertex.uv == [0.0, 0.0])
        );

        // Emitter texture without template uvs: the texture is ignored and
        // the output is bit-identical to the legacy untextured mesh.
        let texture_only = build(Some("fx/ignored"), false, false);
        let texture_only_batches =
            build_mesh_particles(&texture_only, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(texture_only_batches.len(), 1);
        assert_eq!(texture_only_batches[0].texture, None);
        assert_eq!(
            mesh_bits(&texture_only_batches[0].mesh),
            mesh_bits(&plain_batches[0].mesh)
        );

        // Template uvs without an emitter texture: still legacy exact.
        let uvs_only = build(None, true, false);
        let uvs_only_batches = build_mesh_particles(&uvs_only, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(uvs_only_batches.len(), 1);
        assert_eq!(uvs_only_batches[0].texture, None);
        assert_eq!(
            mesh_bits(&uvs_only_batches[0].mesh),
            mesh_bits(&plain_batches[0].mesh)
        );

        // Texture + texture_sheet + template uvs: template UVs are final (no
        // sprite-sheet frame rectangle is applied), and the key is the mesh
        // texture. The billboard sprite frame is active and differs.
        let sheeted = build(Some("fx/sheet"), true, true);
        assert_ne!(sheeted.sprite_frame(0).unwrap(), [0.0, 0.0, 1.0, 1.0]);
        let sheeted_batches = build_mesh_particles(&sheeted, Mat4::IDENTITY, VIEWPORT).unwrap();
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

        // A missing texture key stays on the batch so the viewport resolves it
        // through the shared white-fallback path; the template UVs and tint
        // were already written to the vertices and are retained.
        let missing = build(Some("fx/missing"), true, false);
        assert!(particle_texture_keys(&missing).contains("fx/missing"));
        let missing_batches = build_mesh_particles(&missing, Mat4::IDENTITY, VIEWPORT).unwrap();
        assert_eq!(missing_batches.len(), 1);
        assert_eq!(missing_batches[0].texture.as_deref(), Some("fx/missing"));
        assert_eq!(missing_batches[0].mesh.vertices()[0].uv, [0.25, 0.5]);
        assert_eq!(
            missing_batches[0].mesh.vertices()[0].color,
            ParticleEmitter3D::default().color
        );
    }
}
